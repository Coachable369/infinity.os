#!/bin/sh
# Package the native framebuffer desktop and browser without the large optional model bundles.
set -eu
. tools/require-build-kit.sh
export INFINITY_ISO_BUILD_AUTHORITY=build.sh
image=InfinityOS-Lite-x86_64.iso
stage=$(mktemp -d build/tmp/lite-x86.XXXXXX)
trap 'rm -rf -- "$stage"' EXIT
trap 'exit 130' HUP INT TERM
make NATIVE_BROWSER=1 build/infinity-x86_64.img
mkdir -p "$stage/disc/EFI/BOOT"
cp build/x86_64/BOOTX64.EFI "$stage/disc/EFI/BOOT/"
ln build/infinity-x86_64.img "$stage/disc/efi.img"
python3 tools/iso-staging.py check builds "$(( $(wc -c < "$stage/disc/efi.img") + 1073741824 ))"
xorriso -as mkisofs -iso-level 3 -R -V INFINITYOS_LITE -e efi.img -no-emul-boot \
    -o "$stage/$image" "$stage/disc"
python3 tools/iso-kernel-freshness.py "$stage/$image" build/x86_64/kernel.elf build/x86_64/installed-kernel.elf
python3 tools/full-bundle-iso-test.py "$stage/$image"
python3 tools/voice-kokoro/install-parity.py --installer-media "$stage/disc/efi.img" \
    build/x86_64/installed-kernel.elf build/x86_64/kernel.elf
python3 tools/native-python/parity.py --arch x86_64 --iso "$stage/$image" --report builds/validation/native-python/parity-lite-x86_64.json
python3 tools/lite-install-test.py "$stage/$image"
(cd "$stage" && shasum -a 256 "$image" > "$image.sha256" && shasum -a 256 -c "$image.sha256")
mv "$stage/$image" "builds/$image"
mv "$stage/$image.sha256" "builds/$image.sha256"
if [ -f builds/SHA256SUMS ]; then
    awk -v image="$image" '$2 != image && $2 != "./" image' builds/SHA256SUMS > "$stage/SHA256SUMS"
fi
cat "builds/$image.sha256" >> "$stage/SHA256SUMS"
mv "$stage/SHA256SUMS" builds/SHA256SUMS
