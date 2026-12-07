# Generated-image output formats — December 6, 2026

## Behavior

New widget/agent and Console images default to PNG in the authenticated user's Documents folder. The original format release used 512x512; the later user-approved quality correction makes 1024x1024 the default and retains `--size 512` for faster drafts. `image --format bmp PROMPT` and natural image requests ending in `as BMP` choose BMP. `--format png` and `as PNG` explicitly select PNG. Format and `--size 512|1024` options combine in either order. Invalid CLI formats and contradictory options are rejected. Existing images and generation/inference settings are unchanged; JPEG/WebP export is not implemented.

A native allocation-free PNG encoder writes standard 24-bit RGB, stored DEFLATE blocks, Adler-32 and chunk CRCs. All output pixels are preserved. Stored blocks favor low CPU cost and compatibility; this version does not reduce file size through compression. Extension and MIME come from the same typed format carried by the owned job. Saving retains native atomic publication, no-overwrite filenames and authorization revalidation. Shared code serves ARM and x86; no host service or speech change was introduced.

## Evidence

- Format/default/size parsing and PNG decoding: `builds/manifests/20261206T083550058221Z-12162.json`, four tests passed. Actual encoded bytes decoded through the production PNG preview with independent system-zlib inflation at 1x1, 3x7, 512x512 and 1024x1024. Every RGB pixel, orientation, dimensions and opacity checked; corrupted CRC, truncated inputs and insufficient output bounds rejected.
- Service lifecycle: `builds/manifests/20261206T083600598528Z-12214.json`, eight tests passed (ownership, cancellation, atomic publication and existing BMP behavior).
- Native storage adapter: `builds/manifests/20261206T083743825955Z-12433.json`, passed. Production-size PNG and BMP content, owned Documents namespace, filename extension, MIME relationship, immutable version and independent remount checked through the real ObjectStore. Write-failure rollback and identity revocation checks passed. The host-only admission fixture was corrected to expect the actual unavailable-engine boundary before CPU admission; it does not prove real worker availability.

## Delivery and limits

Incremental ARM packaging passed: `builds/InfinityOS-aarch64.iso`, 23,555,622,912 bytes (21.938 GiB), source `24518107`. Manifest: `builds/manifests/20261206T083834722964Z-12591.json`. Both installed and live kernels compiled through `./build-kit package-aarch64 --build-only`; packaging tests/checksums were skipped. No x86 or installed-VM format acceptance is claimed. This evidence verifies encoding, preview decoding and production storage through host harnesses, not an installed-VM end-to-end generation run. User reports that image generation now works well; this change only adds output-format selection. Unrelated Studio documents and audio label edits remain outside the scoped commit.
