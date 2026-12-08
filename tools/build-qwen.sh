#!/bin/sh
# Builds the shared native model image for the selected architecture.
set -eu
cd "$(dirname "$0")/.."
. tools/require-build-kit.sh
if test "${INFINITY_ISO_BUILD_AUTHORITY:-}" != build.sh; then
    echo 'ERROR: ISO publication is restricted to ./build.sh' >&2
    exit 2
fi
arch=aarch64
machine=native
while test "$#" -gt 0; do
    case "$1" in
        --target) test "$#" -ge 2 || exit 2; arch=$2; shift 2 ;;
        --machine) test "$#" -ge 2 || exit 2; machine=$2; shift 2 ;;
        *) exit 2 ;;
    esac
done
case "$arch" in
    aarch64) triple=aarch64-unknown-none-softfloat; boot=BOOTAA64.EFI; installed_fat=build/installed-fat-aarch64 ;;
    x86_64) triple=x86_64-unknown-none; boot=BOOTX64.EFI; installed_fat=build/installed-fat ;;
    *) echo 'Unsupported native model target' >&2; exit 2 ;;
esac
case "$machine" in native) ;; qemu) test "$arch" = aarch64 || exit 2 ;; *) exit 2 ;; esac
bonsai=model-cache/Ternary-Bonsai-2-27B-PQ2_0.gguf
coder=model-cache/qwen2.5-coder-7b-instruct-q4_k_m.gguf
hermes=${INFINITY_HERMES_MODEL:-}
if test -z "$hermes"; then exec sh tools/build-hermes.sh --target "$arch" --machine "$machine"; fi
test -f "$hermes"
python3 tools/coding-model.py ensure
python3 tools/image-model.py ensure
image_model=model-cache/sdxl-lightning-4step-unet-q4_0.gguf
mkdir -p model-cache build/qwen build/hermes build/tools builds
installer_output=builds/InfinityOS-$arch.iso
installed_kernel=build/$arch/installed-kernel.elf
linker_script=linker/$arch.ld
if test "$machine" = qemu; then
    installer_output=build/test-media/InfinityOS-aarch64-qemu-models.bootmedia
    installed_kernel=build/aarch64/installed-kernel-qemu.elf
    linker_script=linker/aarch64-qemu.ld
    mkdir -p build/test-media
fi
if test -n "${QWEN_ISO_OUTPUT:-}" && test "$QWEN_ISO_OUTPUT" != "$installer_output"; then
    echo "ERROR: installer output is fixed at $installer_output" >&2
    exit 1
fi
# A fresh staging tree cannot inherit removed model shards from an older build.
lock=builds/.$arch-build-lock
if test "$machine" = qemu; then lock=builds/.$arch-qemu-build-lock; fi
if ! mkdir "$lock" 2>/dev/null; then
    echo "ERROR: $arch ISO build already active ($lock)." >&2
    exit 1
fi
trap 'rmdir "$lock"' EXIT
payload_build=$(mktemp -d build/hermes/payload.XXXXXX)
# This private staging tree is disposable; keep published ISOs and model-cache
# files, but do not retain tens of GiB after every successful or failed build.
trap 'test ! -d "$payload_build" || rm -r -- "$payload_build"; rm -f -- "$installer_output.partial"; rmdir "$lock"' EXIT
trap 'exit 130' HUP INT TERM
if ! test -f "$bonsai"; then
    curl -fL --retry 3 --continue-at - -o "$bonsai.part" 'https://huggingface.co/prism-ml/Ternary-Bonsai-2-27B-gguf/resolve/839bd57023c1558945afea70a74fa83c054f35f9/Ternary-Bonsai-2-27B-PQ2_0.gguf'
fi
# Verify both reused cache entries and downloads before publishing a cache file
# or starting packaging. Keep the previous model cache until release acceptance.
python3 - "$bonsai" <<'PY'
import hashlib
from pathlib import Path
import sys

target = Path(sys.argv[1])
source = target if target.is_file() else Path(str(target) + '.part')
if source.stat().st_size != 7_206_168_928:
    raise SystemExit('Bonsai artifact length mismatch')
digest = hashlib.sha256()
with source.open('rb') as stream:
    while chunk := stream.read(1024 * 1024):
        digest.update(chunk)
if digest.hexdigest() != '3907dc1658db1f78a9826bf8d5bcb8dc65db0d466388937af57f2294fae62ec1':
    raise SystemExit('Bonsai artifact SHA-256 mismatch')
if source != target:
    source.replace(target)
PY
model_bytes=$(wc -c < "$hermes")
secondary_bytes=$(wc -c < "$bonsai")
coder_bytes=$(wc -c < "$coder")
image_bytes=$(wc -c < "$image_model")
python3 tools/iso-staging.py check build "$((2 * (model_bytes + secondary_bytes + coder_bytes + image_bytes) + 3221225472))"
# The canonical ISO must never inherit an installed kernel accepted only because
# a timestamp or incomplete dependency list left an older Make product in place.
# Remove only this architecture's disposable kernel products; durable toolchains,
# model caches and unrelated architecture outputs remain available.
rm -f "build/$arch/installed-kernel.o" \
      "build/$arch/installed-kernel.stamp" \
      "$installed_kernel" \
      "build/$arch/libinstalled-kernel.a" \
      "build/$arch/installed-esp.img" \
      "build/browser-payload/$arch/manifest.rs"
# Allow an explicitly named, validation-only prerequisite change to reuse the
# existing toolchain while all kernel and actual compiler sources stay tracked.
set --
if test -n "${INFINITY_MAKE_OLD_FILE:-}"; then
    set -- -o "$INFINITY_MAKE_OLD_FILE"
fi
make "$@" build/$arch/$boot "$installed_kernel" build/$arch/installed-esp.img
CARGO_TARGET_DIR=build/behavior-harness cargo build --quiet --release --manifest-path tools/behavior-harness/Cargo.toml --bin qwen-pack
mkdir -p ${payload_build}/installed/EFI/INFINITY/PAYLOAD ${payload_build}/live/EFI/BOOT ${payload_build}/live/EFI/INFINITY/PAYLOAD ${payload_build}/iso
mkdir -p ${payload_build}/iso/EFI/BOOT
cp build/$arch/$boot ${payload_build}/iso/EFI/BOOT/
cp -R "$installed_fat/EFI/." ${payload_build}/installed/EFI/
build/behavior-harness/release/qwen-pack bonsai "$bonsai" ${payload_build}/installed/EFI/INFINITY/PAYLOAD
python3 tools/coding-model.py package "${payload_build}/installed/EFI/INFINITY/PAYLOAD"
if test -n "$hermes"; then
    build/behavior-harness/release/qwen-pack hermes "$hermes" ${payload_build}/installed/EFI/INFINITY/PAYLOAD
    cp docs/licenses/Hermes-Llama-3.2-LICENSE.txt ${payload_build}/installed/EFI/INFINITY/PAYLOAD/HERMES-LICENSE.txt
    cp docs/licenses/Hermes-NOTICE.txt ${payload_build}/installed/EFI/INFINITY/PAYLOAD/HERMES-NOTICE.txt
fi
cp docs/licenses/Bonsai-Apache-2.0.txt ${payload_build}/installed/EFI/INFINITY/PAYLOAD/BONSAI-LICENSE.txt
cp docs/licenses/Bonsai-NOTICE.txt ${payload_build}/installed/EFI/INFINITY/PAYLOAD/BONSAI-NOTICE.txt
cp docs/licenses/Unicode-Tokenizer-LICENSE.txt ${payload_build}/installed/EFI/INFINITY/PAYLOAD/UNICODE-TOKENIZER-LICENSE.txt
python3 tools/image-model.py package "${payload_build}/installed/EFI/INFINITY/PAYLOAD" --model "$image_model"
esp_size=$(python3 tools/iso-staging.py size "${payload_build}/installed")
# Match the native installer cache and installed-kernel layout before copying
# multi-gigabyte staging data. This includes any optional P5 bytes in the ESP.
kernel_bytes=$(wc -c < "$installed_kernel")
if test "$esp_size" -gt 34359738368 || test "$kernel_bytes" -le 0 || test "$kernel_bytes" -gt 1610612736; then
    echo 'ERROR: installer exceeds the 32 GiB ESP or 1536 MiB kernel boot limit' >&2
    exit 1
fi
# Consumptive copies need headroom for one model shard, not a second whole tree.
python3 tools/iso-staging.py check "$payload_build" 1073741824
mkfile -n "$esp_size" ${payload_build}/installed-esp.img
mformat -F -i ${payload_build}/installed-esp.img -v INFINITYEFI ::
python3 tools/iso-staging.py consume "${payload_build}/installed" "${payload_build}/installed-esp.img"
# The packed ESP owns these bytes now; release the disposable duplicate tree.
rm -r -- "${payload_build}/installed"
if test "${INFINITY_SKIP_VALIDATION:-0}" != 1; then
    CARGO_TARGET_DIR=build/behavior-harness cargo run --quiet --release --manifest-path tools/behavior-harness/Cargo.toml --bin qwen-install-parity -- ${payload_build}/installed-esp.img --bonsai
    if test -n "$hermes"; then
        CARGO_TARGET_DIR=build/behavior-harness cargo run --quiet --release --manifest-path tools/behavior-harness/Cargo.toml --bin hermes-install-parity -- ${payload_build}/installed-esp.img
    fi
    python3 tools/coding-model.py verify-esp "${payload_build}/installed-esp.img"
    python3 tools/image-model.py verify-esp "${payload_build}/installed-esp.img" --model "$image_model"
fi
python3 tools/iso-staging.py check "$payload_build" "$((esp_size + 1073741824))"
build/behavior-harness/release/qwen-pack install ${payload_build}/installed-esp.img "$installed_kernel" ${payload_build}/live/EFI/INFINITY/PAYLOAD build/qwen/payload-manifest.rs
# Behavioral fresh-install parity: the reassembled kernel payload must be byte
# identical to the installed kernel, including native UI and transport changes.
if [ "${INFINITY_SKIP_VALIDATION:-0}" != 1 ] && [ "${INFINITY_SKIP_BYTE_COMPARE:-0}" != 1 ]; then
    cat "${payload_build}"/live/EFI/INFINITY/PAYLOAD/P1-*.BIN | cmp - "$installed_kernel"
fi
# Its validated bytes now belong to the payload shards. Release only this
# invocation's disposable ESP before allocating another full EFI image.
rm -- "${payload_build}/installed-esp.img"
payload_features=streamed-payload
set --
# Match the already-built installed kernel's browser configuration. The model
# installer has its own streamed manifest, but uses the same native component.
if test "$(cat build/browser-mode)" = 1; then
    payload_features=streamed-payload,native-browser
    set -- --strip-debug --undefined=infinity_browser_private_infinity_browser_run "build/servo-platform-probe/browser-private-$arch.o"
fi
# Build-kit serializes this shared Cargo cache. Cargo tracks the freshly generated
# payload manifest and target/features; do not recompile every dependency into a
# disposable staging directory on every packaging attempt.
RUSTC_BOOTSTRAP=1 CARGO_TARGET_DIR=build/cargo cargo build --release -Z build-std=core --target "$triple" --features "$payload_features"
/opt/homebrew/opt/lld/bin/ld.lld -nostdlib -static -T "$linker_script" -o ${payload_build}/live/EFI/INFINITY/KERNEL.ELF build/cargo/$triple/release/libinfinity_kernel.a build/$arch/qwen-math.o build/$arch/bonsai-math.o build/voice-kokoro/$arch/private-native.o build/native-image/$arch/private-native.o "$@"
if test "${INFINITY_SKIP_VALIDATION:-0}" != 1; then
    rustc --edition=2021 -O tools/cursor-install-parity.rs -o build/tools/cursor-install-parity
    python3 tools/voice-kokoro/install-parity.py "$installed_kernel" ${payload_build}/live/EFI/INFINITY/KERNEL.ELF
    build/tools/cursor-install-parity "$installed_kernel" ${payload_build}/live/EFI/INFINITY/KERNEL.ELF
fi
cp build/$arch/$boot ${payload_build}/live/EFI/BOOT/
iso_size=$(python3 tools/iso-staging.py size "${payload_build}/live")
python3 tools/iso-staging.py check "$payload_build" 1073741824
mkfile -n "$iso_size" ${payload_build}/iso/efi.img
mformat -F -i ${payload_build}/iso/efi.img -v INFINITYOS ::
# Preserve the exact current live kernel for enabled validation before the
# consumptive staging copy transfers and removes the live tree.
if test "${INFINITY_SKIP_VALIDATION:-0}" != 1; then
    cp "${payload_build}/live/EFI/INFINITY/KERNEL.ELF" "${payload_build}/current-live-kernel.elf"
    python3 tools/native-compiler-parity-test.py --arch "$arch" \
        --live-kernel "${payload_build}/current-live-kernel.elf" --installed-kernel "$installed_kernel"
fi
python3 tools/iso-staging.py consume "${payload_build}/live" "${payload_build}/iso/efi.img"
# The ISO's EFI image now owns the live payload. Release this private mktemp
# duplicate before allocating the final ISO alongside the previous release,
# retaining only the exact current live kernel needed by the publication gate.
test ! -d "${payload_build}/live" || rm -r -- "${payload_build}/live"
# Keep a failed image out of the canonical filename until packaging and any
# enabled validation have completed.
python3 tools/iso-staging.py check "$(dirname "$installer_output")" "$((iso_size + 1073741824))"
xorriso -as mkisofs -iso-level 3 -R -V INFINITY_LOCAL -e efi.img -no-emul-boot -o "$installer_output.partial" ${payload_build}/iso
# The candidate now owns the EFI bytes. All following gates read the candidate,
# so release this run's duplicate before reconstructing the installed ESP.
rm -- "${payload_build}/iso/efi.img"
if test "${INFINITY_SKIP_VALIDATION:-0}" != 1; then
    if [ "${INFINITY_SKIP_BYTE_COMPARE:-0}" != 1 ]; then
        python3 tools/iso-kernel-freshness.py \
            "$installer_output.partial" \
            "${payload_build}/current-live-kernel.elf" \
            "$installed_kernel"
    fi
    python3 tools/ui-payload-parity.py "${payload_build}/current-live-kernel.elf" "$installed_kernel"
    python3 tools/sdk-parity.py "${payload_build}/current-live-kernel.elf" "$installed_kernel"
    python3 tools/full-bundle-iso-test.py "$installer_output.partial"
    python3 tools/audio-install-parity.py "$installer_output.partial" "$arch" "$installed_kernel"
fi
mv "$installer_output.partial" "$installer_output"
