# SDXL subject fidelity and default resolution — December 6, 2026

## Acceptance checklist

- Preserve the user's image subject and relationship through the shared request path.
- Compare actual native output at 512 and 1024 pixels using the exact same prompt,
  model, seed and worker count.
- Inspect the pixels; a completed generation alone does not establish subject fidelity.
- Use the user-selected 1024-pixel default and retain explicit 512-pixel drafts.
- Preserve the model, four-step sampler, ownership and frozen audio pipeline.

## Audit and implementation

The pinned ByteDance all-in-one SDXL-Lightning four-step checkpoint, native Euler
sampler, trailing timesteps (999, 749, 499, 249), positive-only CFG 0 conditioning,
CLIP precision and bundled FP16-safe VAE remain unchanged. These settings match
the [official model instructions](https://huggingface.co/ByteDance/SDXL-Lightning),
which describe 1024-pixel generation. No prompt-specific rewrite, seed selection,
new model, additional sampling step or image upscaling was introduced.

After seeing the failed 512-pixel output, the user selected 1024 pixels by default
and retained 512 pixels as a faster option. The shared output-options resolver
implements this for both desktop image agents and Console requests. Direct
ImageKit requests retain their explicitly supplied dimensions.

- Default: `image a cat riding a horse` produces a 1024x1024 PNG.
- Faster draft: `image --size 512 a cat riding a horse`.
- Natural draft request: “Create an image of a cat riding a horse at 512x512”.
- Format selection remains independent: `--format bmp` is still supported.

The two behavioral output-options tests passed under manifest
`builds/manifests/20261207T022456894646Z-45349.json`. They inspect the typed size,
format and unchanged prompt bytes, including explicit draft output, Unicode,
combined options and malformed inputs.

## Matched native output

Both runs use the exact prompt **A cat riding a horse**, seed 42, four native
workers and the same production model/object. These are real SDXL generations
under freestanding ARM QEMU/HVF, not images supplied by an external image service.

The 512-pixel image fails subject acceptance: it shows a human riding a white
horse and omits the cat. Generation took 140.770 seconds in this run. This timing
is under current host load and is not comparable to earlier isolated performance
claims.

- 512-pixel image: `builds/validation/image-generation/native-arm-1796609947444706000/image.png`.
- The PNG is a lossless format conversion of that run's native `image.ppm`.
- Typed evidence and exact input receipts are in the same directory.
- Manifest: `builds/manifests/20261207T021906272479Z-44399.json`.

The first matching 1024-pixel probe was deliberately interrupted to release host
memory while the user's separate VirtualBox session was being saved. Only the
disposable QEMU process was terminated; the user's VM was not modified by this
work. Partial receipts remain in
`builds/validation/image-generation/native-arm-1796610305543186000/`, including
an explicit interruption record. Manifest
`builds/manifests/20261207T022504558703Z-45435.json` records the incomplete run;
it provides no quality or completed-generation timing evidence.

After the user's VirtualBox session finished saving, the matching 1024-pixel run
completed. Visual inspection shows a coherent white horse with a cat-headed
anthropomorphic rider wearing riding clothes and goggles. The cat/horse riding
relationship is represented, unlike the 512-pixel human rider, but the model adds
unrequested clothing and a human-shaped body. This is an improvement in subject
recognition, not proof of literal natural-cat anatomy or exact prompt adherence.

- 1024-pixel image: `builds/validation/image-generation/native-arm-1796610589354725000/image.png`.
- The PNG is a lossless format conversion of that run's native `image.ppm`.
- Manifest: `builds/manifests/20261207T022948460067Z-46021.json`.
- Generation: 339.611 seconds; peak arena usage: 7,130,521,600 bytes.
- Actual native cancellation, deadline, output release, reuse and float ABI
  checks passed, with no native exceptions or failed assertions.

The two resolution runs had different host-memory contention and must not be
used to claim a comparative speedup or slowdown. Higher resolution is not a
guarantee of every subject or relationship for every seed. This comparison does
not establish installed desktop delivery, fresh-install parity or VirtualBox
performance. No inference model or mathematical setting was changed to select
this result.
