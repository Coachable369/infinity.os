#define IMAGE_NATIVE 1
#include "block-types.hpp"
#include "model-stream.hpp"
#include "clip.hpp"
#include <cassert>
#include <cstdio>

// ------------------------=
// FUNC: image_fail
// DESC: Exposes typed native-boundary failures to this tokenizer and allocation fixture.
// ------------------=
extern "C" void image_fail(int error) { throw static_cast<uint32_t>(error); }
// ------------------------=
// FUNC: image_assert
// DESC: Keeps real GGML graph assertions observable rather than replacing the allocator.
// ------------------=
extern "C" void image_assert(const char *, unsigned) { image_fail(IMAGE_ENGINE); }

// ------------------------=
// FUNC: allocate_shapes
// DESC: Uses real GGML allocations for retained conditioning, four-step latent work and full-resolution decoded pixels.
// ------------------=
static void allocate_shapes(size_t prompt_bytes, size_t chunks, unsigned width) {
    const size_t base = 10 * 1024 * 1024 + width * width * 3 * sizeof(float);
    const size_t extra = image_prompt_workspace_extra(prompt_bytes);
    assert(extra != SIZE_MAX && extra <= 108 * 1024 * 1024);
    ggml_init_params params = {base + extra, nullptr, false};
    ggml_context *ctx = ggml_init(params);
    assert(ctx && ggml_get_mem_size(ctx) == base + extra);
    ggml_tensor *chunk = ggml_new_tensor_2d(ctx, GGML_TYPE_F32, 2048, 77);
    for (size_t index = 0; index < chunks; ++index) {
        auto first = ggml_new_tensor_1d(ctx, GGML_TYPE_I32, 77);
        auto second = ggml_new_tensor_1d(ctx, GGML_TYPE_I32, 77);
        auto weighted = ggml_dup_tensor(ctx, chunk);
        assert(first->ne[0] == 77 && second->ne[0] == 77 && weighted->ne[0] == 2048);
    }
    auto retained = ggml_new_tensor_2d(ctx, GGML_TYPE_F32, 2048, chunks * 77);
    assert(retained->ne[1] == (int64_t)(chunks * 77));
    ggml_new_tensor_1d(ctx, GGML_TYPE_F32, 1280); // XL pooled conditioning.
    ggml_new_tensor_1d(ctx, GGML_TYPE_F32, 2816); // XL geometry conditioning.
    for (unsigned i = 0; i < 6; ++i)
        ggml_new_tensor_4d(ctx, GGML_TYPE_F32, width / 8, width / 8, 4, 1);
    for (unsigned i = 0; i < 4; ++i) ggml_new_tensor_1d(ctx, GGML_TYPE_F32, 1);
    auto pixels = ggml_new_tensor_4d(ctx, GGML_TYPE_F32, width, width, 3, 1);
    ggml_set_f32_1d(pixels, ggml_nelements(pixels) - 1, 0.75f);
    assert(ggml_get_f32_1d(pixels, ggml_nelements(pixels) - 1) == 0.75f);
    assert(ggml_used_mem(ctx) < ggml_get_mem_size(ctx));
    if (chunks >= 28) assert(ggml_used_mem(ctx) > base); // The previous fixed context cannot contain this valid shape.
    ggml_free(ctx);
}

// ------------------------=
// FUNC: verify_prompt
// DESC: Checks real byte BPE and BOS/EOS chunking preserve every token, then exercises the corresponding retained allocation shapes.
// ------------------=
static void verify_prompt(FrozenCLIPEmbedderWithCustomWords &clip, const std::string &prompt, bool digits) {
    auto raw = clip.tokenizer.encode(prompt, [](std::string &, std::vector<int32_t> &) { return false; });
    auto padded = clip.tokenize(prompt, true);
    const auto &tokens = padded.first;
    const size_t expected = std::max<size_t>(1, (raw.size() + 74) / 75);
    assert(raw.size() <= prompt.size() && tokens.size() == expected * 77);
    assert(tokens.size() == padded.second.size());
    if (digits) assert(raw.size() == prompt.size());
    size_t source = 0;
    for (size_t start = 0; start < tokens.size(); start += 77) {
        assert(tokens[start] == BOS_TOKEN_ID && tokens[start + 76] == EOS_TOKEN_ID);
        for (size_t index = 1; index <= 75; ++index) {
            if (source < raw.size()) assert(tokens[start + index] == raw[source++]);
            else assert(tokens[start + index] == PAD_TOKEN_ID);
        }
    }
    assert(source == raw.size());
    for (unsigned width : {256u, 512u, 1024u}) allocate_shapes(prompt.size(), expected, width);
    std::printf("prompt_bytes=%zu tokens=%zu chunks=%zu extra=%zu\n", prompt.size(), raw.size(), expected,
                image_prompt_workspace_extra(prompt.size()));
}

// ------------------------=
// FUNC: main
// DESC: Covers exact chunk boundaries, maximum ASCII/UTF-8 inputs, unchanged short workspaces and fail-closed over-limit policy.
// ------------------=
int main() {
    std::setvbuf(stdout, nullptr, _IONBF, 0);
    std::printf("plain_char_unsigned=%u\n", static_cast<unsigned>(char(-1) > 0));
    for (size_t size : {size_t(0), size_t(1), size_t(74), size_t(75)})
        assert(image_prompt_workspace_extra(size) == 0);
    assert(image_prompt_workspace_extra(76) == 2 * 1024 * 1024);
    assert(image_prompt_workspace_extra(4095) == 108 * 1024 * 1024);
    assert(image_prompt_workspace_extra(4096) == 108 * 1024 * 1024);
    assert(image_prompt_workspace_extra(4097) == SIZE_MAX && image_prompt_workspace_extra(SIZE_MAX) == SIZE_MAX);
    auto backend = ggml_backend_cpu_init();
    {
        FrozenCLIPEmbedderWithCustomWords clip(backend, GGML_TYPE_F16, VERSION_XL);
        ModelLoader loader;
        clip.tokenizer.load_from_merges(loader.load_merges());
        // https://huggingface.co/openai/clip-vit-large-patch14/raw/main/vocab.json
        // Official vocabulary: compare numeric IDs,
        // not decoded prose or logs, to catch a shifted embedding-row mapping.
        for (const auto &fixture : std::vector<std::pair<std::string,int>>{
            {"a",320},{"dog",1929},{"cat",2368},{"horse",4558},{"riding",6765},
            {"man",786},{"woman",2308},{"back",893},{"two",1237},{"animals",4995}}) {
            auto tokens=clip.tokenizer.encode(fixture.first,[](std::string &,std::vector<int32_t> &){return false;});
            assert(tokens.size()==1 && tokens[0]==fixture.second);
        }

        for (size_t size : {size_t(1), size_t(74), size_t(75), size_t(76), size_t(4095), size_t(4096)})
            verify_prompt(clip, std::string(size, '7'), true);
        std::string unicode;
        for (unsigned i = 0; i < 1365; ++i) unicode += u8"界";
        verify_prompt(clip, unicode, false);
        unicode += "x";
        verify_prompt(clip, unicode, false);
        verify_prompt(clip, "A lighthouse on a rocky coast at sunset, watercolor painting", false);
    }
    ggml_backend_free(backend);
    return 0;
}
