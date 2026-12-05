#!/bin/sh
# Optional independent host reference; never linked into an InfinityOS image.
set -eu
cd "$(dirname "$0")/../.."
. tools/require-build-kit.sh
archive=build/bonsai-audit/llama-reference.tar.gz
source=build/bonsai-audit/llama-reference
mkdir -p build/bonsai-audit
if ! test -f "$archive"; then
    curl -fL --retry 3 'https://github.com/PrismML-Eng/llama.cpp/archive/refs/tags/prism-b12220-41c86f7.tar.gz' -o "$archive.part"
    mv "$archive.part" "$archive"
fi
printf '%s  %s\n' d28384b13975adb1f56421951638fa5af9d451bbf5ab47d93e998ec27e945135 "$archive" | shasum -a 256 -c -
if ! test -f "$source/CMakeLists.txt"; then
    mkdir -p "$source"
    tar -xzf "$archive" -C "$source" --strip-components=1
fi
cmake -S tools/bonsai-reference -B build/bonsai-reference -DCMAKE_BUILD_TYPE=Release
cmake --build build/bonsai-reference --target bonsai-reference --parallel 4
