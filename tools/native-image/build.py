#!/usr/bin/env python3
"""Build a pinned native SDXL-only CPU image and its independent host checkpoint converter."""
from pathlib import Path
import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import tarfile
import urllib.request

ROOT = Path(__file__).resolve().parents[2]
WORK = ROOT / "build/native-image"
OWN = ROOT / "tools/native-image"
LLVM = Path("/opt/homebrew/opt/llvm/bin")
SD_COMMIT = "1d2af5ca3fc30dec9657a6cca8f87c20dfd83f1c"
GGML_COMMIT = "57869ad3b7b1f49ae18e3238b0d69a9467a8f068"
SOURCES = (
    ("stable-diffusion.cpp", "leejet", SD_COMMIT, "937edd3a29b46bdc78d227635864679cf37970cb4508e58d6e9a719abbe406f8"),
    ("ggml", "ggerganov", GGML_COMMIT, "f3d725d5e0259c1a04f4c6915041ab93666518d7f10dead3b8d6b73c3606bee3"),
)
EXPORTS = ("configure", "available", "prepare", "execute", "snapshot", "cancel", "release", "abandon", "poll_queued", "rgb", "diagnostic", "parallel_configure", "team_configure")
BLOCKS = {
    "ggml_extend.hpp": "UnaryBlock:GGMLBlock Linear:UnaryBlock Conv2d:UnaryBlock Conv3dnx1x1:UnaryBlock LayerNorm:UnaryBlock GroupNorm:GGMLBlock GroupNorm32:GroupNorm MultiheadAttention:GGMLBlock",
    "common.hpp": "DownSampleBlock:GGMLBlock UpSampleBlock:GGMLBlock ResBlock:GGMLBlock GEGLU:GGMLBlock FeedForward:GGMLBlock CrossAttention:GGMLBlock BasicTransformerBlock:GGMLBlock SpatialTransformer:GGMLBlock AlphaBlender:GGMLBlock VideoResBlock:ResBlock",
    "clip.hpp": "CLIPMLP:GGMLBlock CLIPLayer:GGMLBlock CLIPEncoder:GGMLBlock CLIPEmbeddings:GGMLBlock CLIPVisionEmbeddings:GGMLBlock CLIPTextModel:GGMLBlock CLIPVisionModel:GGMLBlock CLIPProjection:UnaryBlock CLIPVisionModelProjection:GGMLBlock",
    "unet.hpp": "SpatialVideoTransformer:SpatialTransformer UnetModelBlock:GGMLBlock",
    "vae.hpp": "ResnetBlock:UnaryBlock AttnBlock:UnaryBlock AE3DConv:Conv2d VideoResnetBlock:ResnetBlock Encoder:GGMLBlock Decoder:GGMLBlock AutoencodingEngine:GGMLBlock",
    "control.hpp": "ControlNetBlock:GGMLBlock",
    "tae.hpp": "TAEBlock:UnaryBlock TinyEncoder:UnaryBlock TinyDecoder:UnaryBlock TAESD:GGMLBlock",
    "pmid.hpp": "FuseBlock:GGMLBlock FuseModule:GGMLBlock PhotoMakerIDEncoderBlock:CLIPVisionModelProjection",
    "esrgan.hpp": "ResidualDenseBlock:GGMLBlock RRDB:GGMLBlock RRDBNet:GGMLBlock",
}


# ------------------------=
# FUNC: run
# DESC: Runs dependency-aware child compilation under the already-authorized repository build-kit invocation.
# ------------------=
def run(*command):
    subprocess.run([str(item) for item in command], cwd=ROOT, check=True)


# ------------------------=
# FUNC: digest
# DESC: Hashes bounded chunks of immutable inputs without copying complete checkpoints into host memory.
# ------------------=
def digest(path):
    value = hashlib.sha256()
    with path.open("rb") as source:
        for chunk in iter(lambda: source.read(1024 * 1024), b""):
            value.update(chunk)
    return value.hexdigest()


# ------------------------=
# FUNC: fetch
# DESC: Retrieves exact source archives, verifies pinned hashes and rejects unsafe extraction members.
# ------------------=
def fetch(name, owner, commit, checksum):
    cache = WORK / "source"
    cache.mkdir(parents=True, exist_ok=True)
    archive = cache / ("stable-diffusion.tar.gz" if name == "stable-diffusion.cpp" else "ggml.tar.gz")
    if not archive.exists():
        temporary = archive.with_suffix(".partial")
        urllib.request.urlretrieve(f"https://codeload.github.com/{owner}/{name}/tar.gz/{commit}", temporary)
        temporary.replace(archive)
    if digest(archive) != checksum:
        raise RuntimeError(f"Pinned source checksum mismatch: {archive}")
    destination = cache / f"{name}-{commit}"
    if not destination.exists():
        with tarfile.open(archive) as source:
            members = {member.name: member for member in source.getmembers()}
            for member in members.values():
                target = (cache / member.name).resolve()
                if not target.is_relative_to(destination.resolve()) or ".." in Path(member.name).parts:
                    raise RuntimeError(f"Unsafe pinned archive path: {member.name}")
                if member.issym():
                    # GGML's pinned Swift-package headers alias regular headers
                    # inside this same archive; never admit external or chained links.
                    linked = (target.parent / member.linkname).resolve()
                    linked_member = members.get(str(linked.relative_to(cache.resolve()))) if linked.is_relative_to(destination.resolve()) else None
                    if Path(member.linkname).is_absolute() or linked_member is None or not linked_member.isfile():
                        raise RuntimeError(f"Unsafe pinned archive link: {member.name}")
                elif not (member.isfile() or member.isdir()):
                    raise RuntimeError(f"Unsafe pinned archive type: {member.name}")
            source.extractall(cache, filter="data")
    return destination


# ------------------------=
# FUNC: replace
# DESC: Applies only exact reviewed source seams and refuses upstream drift instead of silently changing unrelated code.
# ------------------=
def replace(path, old, new, count=1):
    value = path.read_text()
    if value.count(old) != count:
        raise RuntimeError(f"Unreviewed native-image seam in {path.name}: expected {count} matches")
    path.write_text(value.replace(old, new))


# ------------------------=
# FUNC: checked_blocks
# DESC: Adds checked native type identities only to the pinned graph hierarchy, preserving every original ancestor and host RTTI path.
# ------------------=
def checked_blocks(destination):
    expected_types = {"GGMLBlock"}
    for definitions in BLOCKS.values():
        expected_types.update(item.split(":")[0] for item in definitions.split())
    replace(destination / "ggml_extend.hpp", "class GGMLBlock {", "class GGMLBlock {\n#ifdef IMAGE_NATIVE\npublic:\n"
        "    // ------------------------=\n    // FUNC: image_is\n    // DESC: Checks the base graph type without shared runtime RTTI.\n    // ------------------=\n"
        "    virtual bool image_is(const void *tag) const { return tag == image_type_tag<GGMLBlock>(); }\nprivate:\n#endif")
    for filename, definitions in BLOCKS.items():
        path = destination / filename
        text = path.read_text()
        actual = {(name, parent) for _, name, parent in re.findall(r"\b(class|struct) (\w+) : public (\w+) \{", text) if parent != "GGMLModule"}
        expected = {tuple(item.split(":")) for item in definitions.split()}
        if actual != expected:
            raise RuntimeError(f"Unreviewed graph hierarchy in {filename}")
        for name, parent in sorted(expected):
            match = re.search(r"\b(class|struct) " + name + " : public " + parent + r" \{", text)
            original = match.group(0)
            access = "private" if match.group(1) == "class" else "public"
            member = "\n#ifdef IMAGE_NATIVE\npublic:\n    // ------------------------=\n    // FUNC: image_is\n"
            member += "    // DESC: Retains concrete and ancestor membership for checked native graph casts.\n    // ------------------=\n"
            member += f"    bool image_is(const void *tag) const override {{ return tag == image_type_tag<{name}>() || {parent}::image_is(tag); }}\n{access}:\n#endif"
            text = text.replace(original, original + member)
        targets = set(re.findall(r"std::dynamic_pointer_cast<(\w+)>", text))
        if not targets <= expected_types:
            raise RuntimeError(f"Unreviewed graph cast target in {filename}: {targets - expected_types}")
        path.write_text(text.replace("std::dynamic_pointer_cast<", "image_block_cast<"))


# ------------------------=
# FUNC: prepare
# DESC: Creates image-owned patched sources; no shared inference, speech dependency or original archive is modified.
# ------------------=
def prepare():
    sd, ggml = [fetch(*item) for item in SOURCES]
    destination = WORK / "prepared"
    signature = digest(Path(__file__)) + SD_COMMIT + GGML_COMMIT
    stamp = destination / ".image-patch-signature"
    if stamp.exists() and stamp.read_text() == signature:
        return destination
    if destination.exists():
        shutil.rmtree(destination)
    shutil.copytree(sd, destination)
    shutil.copytree(ggml, destination / "ggml", dirs_exist_ok=True)
    checked_blocks(destination)
    graph_header = destination / "ggml/include/ggml/ggml.h"
    replace(graph_header, "#define GGML_ASSERT(x) \\", "#ifdef IMAGE_NATIVE\n"
        "#define GGML_ASSERT(x) do { if (!(x)) image_assert(__FILE__, __LINE__); } while (0)\n"
        "#else\n#define GGML_ASSERT(x) \\")
    replace(graph_header, "#ifndef NDEBUG\n#define GGML_UNREACHABLE()", "#endif\n\n#ifndef NDEBUG\n#define GGML_UNREACHABLE()")
    schedule = destination / "denoiser.hpp"
    replace(schedule,
        "float step = static_cast<float>(t_max) / static_cast<float>(n - 1);",
        "// Image backend: Diffusers Euler trailing grid, not endpoint-inclusive discrete spacing.\n"
        "        float step = static_cast<float>(TIMESTEPS) / static_cast<float>(n);")
    # For four steps this is exactly 999, 749, 499, 249 followed by terminal sigma zero.
    engine = destination / "stable-diffusion.cpp"
    replace(destination / "clip.hpp", "                    char b = token_str[i];",
        "                    unsigned char b = static_cast<unsigned char>(token_str[i]);")
    replace(engine, "cfg_scale != 1.0", "cfg_scale > 1.0", count=2)
    replace(engine, "    ggml_tensor* c_vector = cond_pair.second;  // [adm_in_channels, ]",
        "    ggml_tensor* c_vector = cond_pair.second;  // [adm_in_channels, ]\n"
        "#ifdef IMAGE_REFERENCE\n"
        "    extern void image_reference_values(const char *, const float *, size_t);\n"
        "    image_reference_values(\"conditioning\", static_cast<const float *>(c->data), ggml_nelements(c));\n"
        "    if (c_vector) image_reference_values(\"pooled\", static_cast<const float *>(c_vector->data), ggml_nelements(c_vector));\n"
        "#endif")
    replace(engine, "            float* positive_data = (float*)out_cond->data;",
        "            float* positive_data = (float*)out_cond->data;\n"
        "#ifdef IMAGE_REFERENCE\n"
        "            extern void image_reference_values(const char *, const float *, size_t);\n"
        "            image_reference_values(\"unet\", positive_data, ggml_nelements(out_cond));\n"
        "#endif")
    replace(engine,
        "    if (seed < 0) {\n"
        "        // Generally, when using the provided command line, the seed is always >0.\n"
        "        // However, to prevent potential issues if 'stable-diffusion.cpp' is invoked as a library\n"
        "        // by a third party with a seed <0, let's incorporate randomization here.\n"
        "        srand((int)time(NULL));\n        seed = rand();\n    }",
        "    // Image service always supplies an explicit 64-bit Philox seed; never replace it with wall-clock randomness.")
    replace(engine,
        "std::make_shared<FrozenCLIPEmbedderWithCustomWords>(clip_backend, model_data_type, version)",
        "std::make_shared<FrozenCLIPEmbedderWithCustomWords>(clip_backend, GGML_TYPE_F16, version)")
    replace(engine,
        "    params.mem_size += width * height * 3 * sizeof(float);\n    params.mem_size *= batch_count;",
        "    params.mem_size += width * height * 3 * sizeof(float);\n"
        "#ifdef IMAGE_NATIVE\n"
        "    size_t prompt_extra = image_prompt_workspace_extra(std::strlen(prompt_c_str));\n"
        "    if (prompt_extra == SIZE_MAX) image_fail(IMAGE_PROMPT);\n"
        "    params.mem_size += prompt_extra;\n"
        "#endif\n    params.mem_size *= batch_count;")
    replace(engine, "ggml_tensor* compute_first_stage(ggml_context* work_ctx, ggml_tensor* x, bool decode) {",
        "ggml_tensor* compute_first_stage(ggml_context* work_ctx, ggml_tensor* x, bool decode) {\n"
        "        if (decode) image_phase(IMAGE_DECODING, 4);")
    replace(engine, "    // Decode to image\n", "#ifdef IMAGE_REFERENCE\n"
        "    extern bool image_reference_latent(const float *, size_t);\n"
        "    if (!image_reference_latent(static_cast<const float *>(final_latents[0]->data), ggml_nelements(final_latents[0]))) { ggml_free(work_ctx); return nullptr; }\n"
        "#endif\n#ifdef IMAGE_NATIVE\n"
        "    if (final_latents.size() != 1) image_fail(IMAGE_ENGINE);\n"
        "    ggml_tensor *saved_latent = final_latents[0];\n"
        "    if (saved_latent->type != GGML_TYPE_F32 || !ggml_is_contiguous(saved_latent)\n"
        "        || saved_latent->ne[0] != width / 8 || saved_latent->ne[1] != height / 8\n"
        "        || saved_latent->ne[2] != 4 || saved_latent->ne[3] != 1\n"
        "        || !image_capture_latent(static_cast<const float *>(saved_latent->data), ggml_nbytes(saved_latent), width, height))\n"
        "        image_fail(IMAGE_ENGINE);\n"
        "    ggml_free(work_ctx);\n    return nullptr;\n#endif\n\n    // Decode to image\n")
    with engine.open("a") as output:
        output.write('\nextern "C" int image_model_kind(void *opaque) {\n'
                     '    sd_ctx_t *context = static_cast<sd_ctx_t *>(opaque);\n'
                     '    return context && context->sd && context->sd->version == VERSION_XL;\n}\n')
        output.write('\n#ifdef IMAGE_NATIVE\n#include "vae-phase.hpp"\n#endif\n')
        output.write('\n#ifdef IMAGE_REFERENCE\n#include "reference-decode.hpp"\n#endif\n')
    model = destination / "model.cpp"
    replace(model, "if (type != GGML_TYPE_COUNT) {",
        'if (type != GGML_TYPE_COUNT && starts_with(tensor_storage.name, "model.diffusion_model.")\n'
        '            && tensor_storage.n_dims == 2) {', count=2)
    for indentation in (48, 44):
        unsupported = 'throw std::runtime_error(format("type %s unsupported for integer quantization: no dequantization available",\n' + " " * indentation + 'ggml_type_name(src_type)));'
        replace(model, unsupported, '#ifdef IMAGE_NATIVE\n                image_fail(IMAGE_MODEL);\n#else\n'
            + unsupported + '\n#endif')
    graph = destination / "ggml/src/ggml.c"
    # Only forward attention uses unequal unmasked Q/K extents. Backward keeps its original invariant.
    original = graph.read_text()
    for kernel in ("f32", "f16"):
        start = original.index("static void ggml_compute_forward_flash_attn_" + kernel + "(")
        check = original.index("    GGML_ASSERT(P >= 0);", start)
        original = original[:check] + "    GGML_ASSERT(N > 0 && M > 0);\n    GGML_ASSERT(!masked || P >= 0);" + original[check + len("    GGML_ASSERT(P >= 0);"):]
    graph.write_text(original)
    replace(destination / "ggml_extend.hpp", "ggml_flash_attn(ctx, q, k, v, false)", "ggml_flash_attn(ctx, q, k, v, mask)")
    replace(graph, "enum ggml_status ggml_graph_compute(struct ggml_cgraph * cgraph, struct ggml_cplan * cplan) {",
        "enum ggml_status ggml_graph_compute(struct ggml_cgraph * cgraph, struct ggml_cplan * cplan) {\n"
        "    cplan->abort_callback = image_abort_callback;\n    cplan->abort_callback_data = NULL;")
    for name, count in (("ggml_extend.hpp", 1), ("model.cpp", 4)):
        replace(destination / name, "std::ifstream", "ImageInputStream", count=count)
    utility = destination / "util.cpp"
    replace(utility, "#include <sys/ioctl.h>", "#ifndef IMAGE_NATIVE\n#include <sys/ioctl.h>\n#endif")
    replace(utility, "int32_t get_num_physical_cores() {", "int32_t get_num_physical_cores() {\n#ifdef IMAGE_NATIVE\n    return 1;\n#else")
    replace(utility, "    return n_threads > 0 ? (n_threads <= 4 ? n_threads : n_threads / 2) : 4;\n}",
        "    return n_threads > 0 ? (n_threads <= 4 ? n_threads : n_threads / 2) : 4;\n#endif\n}")
    graph=destination / "ggml/src/ggml.c"
    replace(graph, "inline static void ggml_vec_mad_f32(", '#include "matmul-tiles.h"\n\ninline static void ggml_vec_mad_f32(')
    replace(graph,
        "                for (int64_t ir0 = iir0; ir0 < iir0 + blck_0 && ir0 < ir011; ir0 += nrc) {\n"
        "                    vec_dot(ne00, &tmp[ir0 - iir0], (nrc>1 ? 16 : 0), src0_row + ir0*nb01, (nrc>1 ? nb01 : 0), src1_col, (nrc>1 ? src1_col_stride : 0), nrc);\n"
        "                }",
        "                int64_t first_row = iir0;\n"
        "#if (defined(IMAGE_NATIVE) || defined(IMAGE_MATMUL_TEST)) && !defined(IMAGE_MATMUL_BASELINE)\n"
        "                bool image_tiles = nrc == 1 && (type == GGML_TYPE_F16 || type == GGML_TYPE_F32);\n"
        "#ifdef IMAGE_MATMUL_TEST\n"
        "                image_tiles = image_tiles && image_matmul_tiles_enabled;\n"
        "#endif\n"
        "                if (image_tiles) {\n"
        "                    for (; first_row + 4 <= MIN(iir0 + blck_0, ir011); first_row += 4) {\n"
        "                        if (type == GGML_TYPE_F16)\n"
        "                            image_vec_dot_f16_four(ne00, nb01, &tmp[first_row - iir0], src0_row + first_row*nb01, (const ggml_fp16_t *)src1_col);\n"
        "                        else\n"
        "                            image_vec_dot_f32_four(ne00, nb01, &tmp[first_row - iir0], src0_row + first_row*nb01, (const float *)src1_col);\n"
        "                    }\n"
        "                }\n"
        "#endif\n"
        "                for (int64_t ir0 = first_row; ir0 < iir0 + blck_0 && ir0 < ir011; ir0 += nrc) {\n"
        "                    vec_dot(ne00, &tmp[ir0 - iir0], (nrc>1 ? 16 : 0), src0_row + ir0*nb01, (nrc>1 ? nb01 : 0), src1_col, (nrc>1 ? src1_col_stride : 0), nrc);\n"
        "                }")
    replace(graph,"enum ggml_status ggml_graph_compute(struct ggml_cgraph * cgraph, struct ggml_cplan * cplan) {",
        '#ifdef IMAGE_NATIVE\n#include "graph.hpp"\n#endif\n'
        "enum ggml_status ggml_graph_compute(struct ggml_cgraph * cgraph, struct ggml_cplan * cplan) {\n"
        "#ifdef IMAGE_NATIVE\n    return image_graph_compute(cgraph,cplan);\n#endif")
    stamp.write_text(signature)
    return destination


# ------------------------=
# FUNC: units
# DESC: Selects the upstream CPU engine and required readers without server, GPU, UI or external media frameworks.
# ------------------=
def units(source):
    return [source / name for name in ("stable-diffusion.cpp", "model.cpp", "util.cpp", "thirdparty/zip.c")]


# ------------------------=
# FUNC: ggml_units
# DESC: Selects only the pinned GGML CPU implementation and its native allocator.
# ------------------=
def ggml_units(source):
    return [source / "ggml/src" / name for name in ("ggml.c", "ggml-alloc.c", "ggml-backend.c", "ggml-quants.c")]


# ------------------------=
# FUNC: compile_unit
# DESC: Reuses an object only when its exact command and every recorded header dependency remain unchanged.
# ------------------=
def compile_unit(source, output, flags, compiler):
    dependency = output.with_suffix(".d")
    command = [str(compiler), *flags, "-MMD", "-MF", str(dependency), "-c", str(source), "-o", str(output)]
    cache = output.with_suffix(".json")
    inputs = {str(source): digest(source)}
    if dependency.exists():
        import shlex
        text = dependency.read_text().replace("\\\n", "")
        for name in shlex.split(text.split(":", 1)[1]):
            path = Path(name)
            if path.exists():
                inputs[name] = digest(path)
    signature = {"command": command, "inputs": inputs}
    if output.exists() and cache.exists() and json.loads(cache.read_text()) == signature:
        return
    run(*command)
    # The next pass records the complete generated dependency list.
    if dependency.exists():
        import shlex
        text = dependency.read_text().replace("\\\n", "")
        for name in shlex.split(text.split(":", 1)[1]):
            path = Path(name)
            if path.exists():
                inputs[name] = digest(path)
    cache.write_text(json.dumps(signature, sort_keys=True))


# ------------------------=
# FUNC: host_converter
# DESC: Builds isolated CPU conversion or numerical-reference tools, never linked into InfinityOS or used as installed-runtime proof.
# ------------------=
def host_converter(source, reference=False):
    output = WORK / "host"
    output.mkdir(parents=True, exist_ok=True)
    common = ["-O2", "-DNDEBUG", "-DGGML_MAX_NAME=128", "-DSD_USE_FLASH_ATTENTION",
              "-I" + str(OWN), "-I" + str(source), "-I" + str(source / "thirdparty"),
              "-I" + str(source / "ggml/include"), "-I" + str(source / "ggml/include/ggml"), "-I" + str(source / "ggml/src"),
              "-include", str(OWN / "engine.h")]
    if reference and os.environ.get("IMAGE_REFERENCE_NO_FLASH") == "1":
        common.remove("-DSD_USE_FLASH_ATTENTION")
    if reference:
        common.append("-DIMAGE_REFERENCE")
    objects = []
    for index, path in enumerate(units(source) + ggml_units(source) + [OWN / ("reference.cpp" if reference else "convert.cpp"), OWN / "host-hooks.c"]):
        cxx = path.suffix == ".cpp"
        flags = common + (["-std=c++17", "-include", str(OWN / "model-stream.hpp"), "-include", str(OWN / "block-types.hpp")] if cxx else ["-std=gnu11"])
        obj = output / f"{index}-{path.name}.o"
        compile_unit(path, obj, flags, LLVM / ("clang++" if cxx else "clang"))
        objects.append(obj)
    run(LLVM / "clang++", *objects, "-o", output / ("sd-image-reference" if reference else "sd-image-convert"))
    if reference:
        return
    (output / "manifest.json").write_text(json.dumps({"purpose": "checkpoint-conversion-only",
        "sd_commit": SD_COMMIT, "ggml_commit": GGML_COMMIT,
        "policy": "Q4_0 only model.diffusion_model.* rank2; preserve other source tensor precision",
        "binary_sha256": digest(output / "sd-image-convert")}, indent=2) + "\n")


# ------------------------=
# FUNC: self_test
# DESC: Runs typed graph-cast, bounded model-stream and actual Rust request-validation behavior without claiming image inference.
# ------------------=
def self_test(source, workspace_only=False, vae_allocation=False):
    output = WORK / "tests"
    output.mkdir(parents=True, exist_ok=True)
    run(LLVM / "clang", "-O2", OWN / "finite-values-test.c", "-o", output / "finite-values-test")
    run(output / "finite-values-test")
    common = ["-O2", "-DGGML_MAX_NAME=128", "-I" + str(OWN), "-I" + str(source),
        "-I" + str(source / "thirdparty"), "-I" + str(source / "ggml/include"),
        "-I" + str(source / "ggml/include/ggml"), "-I" + str(source / "ggml/src"),
        "-include", str(OWN / "engine.h")]
    objects = []
    for index, path in enumerate(ggml_units(source) + [OWN / "host-hooks.c"]):
        obj = output / f"{index}-{path.name}.o"
        compile_unit(path, obj, common + ["-std=gnu11"], LLVM / "clang")
        objects.append(obj)
    if vae_allocation:
        run(LLVM / "clang++", *common, "-std=c++17", "-fno-rtti", "-DSD_USE_FLASH_ATTENTION",
            OWN / "vae-allocation-test.cpp", *objects, "-o", output / "vae-allocation-test")
        run(output / "vae-allocation-test")
        return
    if workspace_only:
        workspace_test(source, common, objects, output)
        return
    run(LLVM / "clang++", *common, "-std=c++17", "-fno-rtti", OWN / "block-types-test.cpp", *objects,
        "-o", output / "block-types-test")
    run(output / "block-types-test")
    run(LLVM / "clang++", *common, "-std=c++17", "-fno-rtti", "-DSD_USE_FLASH_ATTENTION",
        OWN / "attention-test.cpp", *objects, "-o", output / "attention-test")
    run(output / "attention-test")
    run(LLVM / "clang++", "-std=c++17", "-O2", OWN / "model-stream-test.cpp", "-o", output / "model-stream-test")
    run(output / "model-stream-test")
    run("rustc", "--edition=2021", "--test", OWN / "backend-test.rs", "-o", output / "backend-test")
    run(output / "backend-test")
    queue_test()
    run(LLVM / "clang", "-std=gnu11", "-O2", OWN / "cpu-test.c", "-o", output / "cpu-test")
    run(output / "cpu-test")
    workspace_test(source, common, objects, output)


# ------------------------=
# FUNC: queue_test
# DESC: Exercises the actual Rust native admission and service authorization against controlled worker and C lifecycle boundaries.
# ------------------=
def queue_test():
    output = WORK / "tests"
    output.mkdir(parents=True, exist_ok=True)
    run("rustc", "--edition=2021", "--cfg", 'feature="native-image"',
        OWN / "queue-test.rs", "-o", output / "queue-test")
    run(output / "queue-test")


# ------------------------=
# FUNC: matmul_test
# DESC: Exercises real tiled and original GGML matrix paths, comparing exact values across shapes, strides and worker counts before paired timing.
# ------------------=
def matmul_test(source):
    output = WORK / "tests"
    output.mkdir(parents=True, exist_ok=True)
    common = ["-O2", "-DGGML_MAX_NAME=128", "-I" + str(OWN), "-I" + str(source / "ggml/include"),
        "-I" + str(source / "ggml/include/ggml"), "-I" + str(source / "ggml/src"),
        "-include", str(OWN / "engine.h"), "-std=gnu11"]
    import platform
    if platform.machine() == "arm64":
        common += ["-march=armv8-a", "-mstrict-align"]
    objects = []
    for index, path in enumerate(ggml_units(source)[1:] + [OWN / "host-hooks.c"]):
        obj = output / f"matmul-{index}-{path.name}.o"
        compile_unit(path, obj, common, LLVM / "clang")
        objects.append(obj)
    run(LLVM / "clang", *common, OWN / "matmul-test.c", *objects, "-o", output / "matmul-test")
    run(output / "matmul-test")


# ------------------------=
# FUNC: workspace_test
# DESC: Runs actual CLIP tokenization and GGML retained-shape allocation against the bounded native prompt workspace policy.
# ------------------=
def workspace_test(source, common, objects, output):
    dependencies = []
    for name in ("model.cpp", "util.cpp", "thirdparty/zip.c"):
        path = source / name
        obj = output / ("workspace-" + path.name + ".o")
        cxx = path.suffix == ".cpp"
        flags = common + (["-std=c++17", "-include", str(OWN / "model-stream.hpp"),
                           "-include", str(OWN / "block-types.hpp")] if cxx else ["-std=gnu11"])
        compile_unit(path, obj, flags, LLVM / ("clang++" if cxx else "clang"))
        dependencies.append(obj)
    run(LLVM / "clang++", *common, "-std=c++17", "-fno-rtti", OWN / "workspace-test.cpp",
        *objects, *dependencies, "-o", output / "workspace-test")
    run(output / "workspace-test")


# ------------------------=
# FUNC: native
# DESC: Cross-compiles and privately prefixes the freestanding CPU engine with image-owned libc adapters.
# ------------------=
def native(source, arch):
    triple = arch + "-none-elf"
    output = WORK / arch
    output.mkdir(parents=True, exist_ok=True)
    newlib = ROOT / f"build/voice-newlib-{arch}" / triple / "newlib"
    cxx_runtime = ROOT / f"build/voice-kokoro/cxx-{arch}"
    # These existing immutable libraries supply libc/libc++; this builder never rebuilds or mutates speech caches.
    for dependency in (newlib / "libc.a", newlib / "libm.a", cxx_runtime / "lib/libc++.a", cxx_runtime / "lib/libc++abi.a"):
        if not dependency.is_file():
            raise RuntimeError(f"Missing existing freestanding toolchain dependency: {dependency}")
    common = ["--target=" + triple, "-O2", "-DNDEBUG", "-DIMAGE_NATIVE", "-DMINIZ_NO_TIME", "-DGGML_MAX_NAME=128", "-DSD_USE_FLASH_ATTENTION",
        "-ffreestanding", "-fno-stack-protector", "-ffunction-sections", "-fdata-sections", "-fno-builtin",
        "-include", str(ROOT / "sdk/compiler/target.h"), "-include", str(OWN / "engine.h"),
        "-I" + str(OWN), "-I" + str(ROOT / "sdk/compiler/include"), "-I" + str(source), "-I" + str(source / "thirdparty"),
        "-I" + str(source / "ggml/include"), "-I" + str(source / "ggml/include/ggml"), "-I" + str(source / "ggml/src"),
        "-isystem", str(newlib / "targ-include"),
        "-isystem", str(ROOT / "build/newlib-4.6.0.20260123/newlib/libc/include")]
    common += ["-mstrict-align", "-mno-outline-atomics"] if arch == "aarch64" else ["-mno-red-zone", "-mno-avx"]
    cxx = ["-std=c++17", "-nostdinc++", "-fno-exceptions", "-fignore-exceptions", "-fno-rtti",
           "-femulated-tls", "-I" + str(cxx_runtime / "include/c++/v1"),
           "-include", str(OWN / "model-stream.hpp"), "-include", str(OWN / "block-types.hpp")]
    allocator = WORK / "allocator"
    allocator.mkdir(exist_ok=True)
    allocator_source = ROOT / "build/newlib-4.6.0.20260123/newlib/libc/stdlib/_mallocr.c"
    allocator_text = allocator_source.read_text()
    original_gate = "if (nb > INT_MAX || nb < bytes)"
    if allocator_text.count(original_gate) != 2:
        raise RuntimeError("Private allocator request gates differ from the audited Newlib source")
    (allocator / "_mallocr.c").write_text(allocator_text.replace(original_gate, "if (nb > PTRDIFF_MAX || nb < bytes)"))
    allocator_units = []
    for name, define in (("image-malloc.c", "DEFINE_MALLOC"), ("image-realloc.c", "DEFINE_REALLOC")):
        wrapper = allocator / name
        wrapper.write_text('#include <stdint.h>\n#include <stddef.h>\n'
            '_Static_assert(sizeof(size_t)==8 && sizeof(ptrdiff_t)==8 && sizeof(long)==8 && sizeof(void*)==8, '
            '"Image allocator requires audited 64-bit size and pointer arithmetic");\n'
            '#define ' + define + '\n#include "_mallocr.c"\n'
            '_Static_assert(sizeof(INTERNAL_SIZE_T)==8 && sizeof(unsigned _POINTER_INT)==8, '
            '"Image allocator chunk and pointer representation must remain 64-bit");\n')
        allocator_units.append(wrapper)
    paths = units(source) + ggml_units(source) + [OWN / "bridge.cpp", OWN / "port.c", OWN / "parallel.c"] + allocator_units
    if arch == "aarch64":
        paths.append(OWN / "fp-aarch64.S")
    paths += [ROOT / "sdk/compiler" / name for name in ("pthread.c", "serial_sync.c", "serial_tls.c")]
    objects = []
    failures = []
    for index, path in enumerate(paths):
        obj = output / f"{index}-{path.name}.o"
        is_cpp = path.suffix == ".cpp"
        flags = ["--target=" + triple] if path.suffix == ".S" else common + (cxx if is_cpp else ["-std=gnu11"])
        if path in allocator_units:
            flags += ["-D_LIBC", "-D__SINGLE_THREAD__", "-D__NO_SYSCALLS__", "-D_HAVE_INIT_FINI"]
        if arch == "aarch64" and path.name in ("ggml.c", "ggml-quants.c"):
            # Only RAM-only math units use vector loads and recognized small memory copies.
            # The strict-compiled port checks the executing CPU before entering these units.
            flags += ["-mno-strict-align", "-Dmemcpy=__builtin_memcpy", "-Dmemset=__builtin_memset"]
        try:
            compile_unit(path, obj, flags, LLVM / ("clang++" if is_cpp else "clang"))
            objects.append(obj)
        except subprocess.CalledProcessError:
            failures.append(str(path))
    if failures:
        raise RuntimeError("Native image compilation failed: " + ", ".join(failures))
    linked = output / "native.o"
    aliases = [f"--defsym={name}=_{name}" for name in
        ("close", "fstat", "getpid", "gettimeofday", "isatty", "kill", "lseek", "open", "read", "sbrk", "stat", "unlink", "write")] if arch == "x86_64" else []
    run("/opt/homebrew/opt/lld/bin/ld.lld", "-r", "--gc-sections", *["--undefined=image_" + name for name in EXPORTS],
        "-T", OWN / "private.ld", *aliases, "--wrap=_malloc_r", "--wrap=_realloc_r", "--wrap=_calloc_r",
        "-o", linked, *objects, "--start-group", cxx_runtime / "lib/libc++.a", cxx_runtime / "lib/libc++abi.a",
        newlib / "libm.a", newlib / "libc.a", "--end-group")
    final = output / "private-native.o"
    run(LLVM / "llvm-objcopy", "--prefix-symbols=infinity_image_private_", linked, final)
    symbols = []
    for name in EXPORTS:
        symbols += ["--redefine-sym", f"infinity_image_private_image_{name}=infinity_image_{name}"]
    for name in ("__extenddftf2", "__trunctfdf2"):
        internal = "image_soft_" + name[2:] if arch == "aarch64" else name
        symbols += ["--redefine-sym", f"infinity_image_private_{internal}={name}"]
    run(LLVM / "llvm-objcopy", *symbols, final)
    unresolved = subprocess.check_output([str(LLVM / "llvm-nm"), "--undefined-only", str(final)], text=True)
    allowed = {"__extenddftf2", "__trunctfdf2"}
    unknown = [line for line in unresolved.splitlines() if line.split()[-1] not in allowed]
    if unknown:
        raise RuntimeError("Unresolved native image dependencies:\n" + "\n".join(unknown))
    (output / "manifest.json").write_text(json.dumps({"architecture": arch, "sd_commit": SD_COMMIT,
        "ggml_commit": GGML_COMMIT, "steps": 4, "sampler": "Euler", "timesteps": [999, 749, 499, 249],
        "cfg": 0, "graph_tasks": 8, "workers": "bounded idle image-eligible native APs", "rng": "CPU Philox", "private_object_sha256": digest(final),
        "allocator_source_sha256": digest(allocator_source), "allocator_request_limit": "PTRDIFF_MAX; arena bounded to boot reservation",
        "unresolved": unresolved.splitlines()}, indent=2) + "\n")


# ------------------------=
# FUNC: main
# DESC: Enforces build-kit authority and exposes bounded host-converter or native-target profiles only.
# ------------------=
def main():
    if os.environ.get("INFINITY_BUILD_KIT_ACTIVE") != "1" or os.environ.get("INFINITY_PROJECT_ROOT") != str(ROOT):
        raise SystemExit("Use ./build-kit run python3 tools/native-image/build.py")
    parser = argparse.ArgumentParser()
    parser.add_argument("--host-converter", action="store_true")
    parser.add_argument("--host-reference", action="store_true")
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--workspace-test", action="store_true")
    parser.add_argument("--vae-allocation", action="store_true")
    parser.add_argument("--queue-test", action="store_true")
    parser.add_argument("--matmul-test", action="store_true")
    parser.add_argument("--target", choices=("aarch64", "x86_64"), default="aarch64")
    args = parser.parse_args()
    if args.queue_test:
        queue_test()
        return
    source = prepare()
    if args.matmul_test:
        matmul_test(source)
    elif args.vae_allocation:
        self_test(source, vae_allocation=True)
    elif args.workspace_test:
        self_test(source, workspace_only=True)
    elif args.self_test:
        self_test(source)
    elif args.host_converter or args.host_reference:
        host_converter(source, args.host_reference)
    else:
        native(source, args.target)


if __name__ == "__main__":
    main()
