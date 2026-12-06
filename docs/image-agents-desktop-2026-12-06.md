# Image agents and desktop interaction — December 6, 2026

## Scope and changes

- Explicit typed/voice image requests automatically enter the existing bounded desktop-agent lifecycle. Semantic Hermes image decisions transfer their original owner/session-bound receipt to that same lifecycle. Agent jobs use their own history/status rather than placing a foreground image card over chat. Existing native authorization, Documents saving, cancellation and cleanup remain in force.
- Native image engine sources are now explicit prerequisites of live/installed kernel links on both architectures; source updates cannot silently reuse an older private engine object.
- Native image GGML work now uses disjoint task indices across a bounded joining cohort (maximum eight CPUs). The image adapter excludes the six existing service APs and never submits work to speech queues. Task-local recovery prevents cross-CPU unwinding; the owner joins helpers before releasing tensors. No POSIX, external inference or host service was added.
- An optional versioned 64-edge firmware mouse queue preserves button transitions between polls. Unchanged motion reports do not fill the queue; overflow resynchronizes the final button state. Current pointer motion is dispatched before queued button edges. Older firmware handoffs retain their existing path. Dismissing a hover peek no longer consumes a click intended for the underlying control.
- Launcher geometry follows the actual enlarged dock, with a hover-clearance gap and 100 framebuffer pixels of extra width on each side, bounded by screen margins. Rendering and hit testing share the transform.
- Dock glass is retained only when its complete backdrop and material parameters match exactly. Icons and hover states still render each frame. No artwork, typography or motion physics was replaced.

## Evidence

- Focused behavior checks: `builds/manifests/20261206T070926174299Z-6604.json`. C firmware producer/Rust consumer covers rapid press/release, unchanged reports, multiple buttons, index wrap and overflow recovery. Three image-worker tests cover cohort isolation, disjoint work, cancellation/joining and service availability. AI ingress and semantic image contracts cover exact receipts, model selections, identity/permission changes and independent foreground operations. Dock checks cover cache invalidation, geometry, spring retargeting, reduced motion and full/damaged rendering equality.
- Dock production painter on host, 1672x1000, 60 repaint samples: median 1.991 ms, p95 2.147 ms, max 2.776 ms. Previous recorded median 6.950 ms. This excludes guest presentation and is not a guest frame-rate claim.
- Production launcher/dock render review at 1672x1000 and 2560x1440: `builds/validation/dec06-desktop/launcher-{1672,2560}.png`. Existing kit assets retained; panel clears the dock and extends 100 pixels per side. Manifest `builds/manifests/20261206T070104529473Z-6230.json`. Installed visual fidelity remains unverified.
- First four-worker native ARM SDXL run: `builds/validation/image-generation/native-arm-1796539844603541000/`, manifest `20261206T065044055331Z-5721.json`. Actual 1024x1024 RGB output inspected. Generation approximately 417 seconds; four denoising steps and full VAE unchanged. Float ABI, cancellation, deadline, erasure and output release passed. This is freestanding native execution under hardware-accelerated QEMU, not an installed desktop test.

## Default image size

The user selected faster 512x512 output by default. Authorized image requests now share that default across widget agents and Console dispatch. `image --size 1024 PROMPT` and a natural request ending in `at full resolution` select 1024x1024; invalid CLI sizes are rejected. Existing explicit-size service API requests retain their size. CLI help documents both choices. Default/explicit-size parsing, subject preservation and invalid-size rejection passed with the existing behavioral contracts in `builds/manifests/20261206T071641119983Z-7574.json`.

The four-worker 512x512 native run took 93.94 seconds using the same cat/horse prompt and seed, with genuine nonuniform RGB output and cleanup passing. Visual review found that this output omitted the requested cat, so subject fidelity is not accepted. This is about 16.8x faster than the old single-worker 1024x1024 run, **including the user-approved reduction in output dimensions**. It is not a 16.8x same-resolution kernel improvement. Evidence: `builds/validation/image-generation/native-arm-1796541265518368000/`; manifest `20261206T071425309802Z-7519.json`.

The final subject-only prompt also produced a human rider rather than a cat (generation 93.79 seconds after submission; `native-arm-1796542004300322000`, manifest `20261206T072637358421Z-7921.json`). Faster 512 output is implemented at the user's request, but reliable cat/horse subject fidelity remains an explicit failure. The earlier 1024 outputs did depict a cat riding a horse. Final size-selection and explicit-intent checks passed in `20261206T072840282884Z-8067.json`.

A bounded 512-pixel size-conditioning experiment did not improve the direct instruction prompt and was removed from release source. The native probe now rebuilds its engine dependency before copying it, preventing a source edit from being tested against a stale object. Failed and stale experimental outputs remain in validation evidence only.

## Open acceptance

A tenfold same-resolution image speedup is not established. The exact-prompt/seed comparison completed: 1,576.97 seconds single-worker versus 412.08 seconds with four workers, a 3.83x speedup. Same 1024x1024 resolution, four steps and full VAE. Final native engine evidence: `builds/validation/image-generation/native-arm-1796540523670965000/`, manifest `20261206T070203161718Z-6291.json`; valid image, no exceptions, cleanup passed. VM mouse interaction, agent status/completion with Documents persistence, and animation frame pacing require installed-runtime verification. No x86 runtime result is claimed.

The original infinityos-4 disk is preserved. The VM was shut down with prior authorization for the memory-intensive benchmark. Existing Studio documents and unrelated speech-label edits remain uncommitted and excluded from this change.

## Delivery

The first ARM packaging run was deliberately stopped to include the user-selected 512x512 default (manifest `20261206T071109350610Z-7016.json`, interrupted). Replacement incremental ARM packaging completed successfully through `./build-kit package-aarch64 --build-only`. Both live and installed kernels compiled. Canonical artifact: `builds/InfinityOS-aarch64.iso`, 23,555,622,912 bytes (21.938 GiB), published December 6 at 07:39:43 UTC. Build manifest: `builds/manifests/20261206T072915979965Z-8259.json`, source `4d3ea504ae6bb09955d66a5336cc1f2bb9508b73`. This is not a clean/full release: packaging tests, parity verification and release checksums were skipped, and x86 media was not rebuilt. The existing Studio and unrelated label edits were packaged from the workspace but remain excluded from these scoped code commits. The installed VM was not updated or tested by this packaging pass.
