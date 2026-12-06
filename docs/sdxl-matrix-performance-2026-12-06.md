# SDXL matrix performance — December 6, 2026

The image-private GGML path now shares activation loads across four F16 or F32
output rows. Previously each dot product independently loaded and converted the
same activation row. Every result retains the original multiply/accumulate and
reduction order. Odd row tails, other tensor types and the scalar fallback use
the original dot functions. The pinned model, quantization, four Euler steps,
full VAE, prompt, output dimensions and worker ownership are unchanged.

No speech sources, shared runtime libraries, CPU reservations or service
scheduling were changed. The implementation is shared by ARM and x86; numerical
and native inference evidence below is ARM only.

## Matched native result

Both runs use the production freestanding engine in a private QEMU/HVF guest,
four image CPUs, 16 GiB RAM, seed 42 and 512x512 output. The exact request was
`A cat riding on the back of a horse in a meadow, detailed natural scene`.
Time is measured from admission of the successful request to its first Ready
receipt; preliminary cancellation/deadline fixtures and final RGB export are
excluded equally.

| Measurement | Previous engine | Four-row tiles |
| --- | ---: | ---: |
| Total generation | 93.986896 s | 75.091684 s |
| Text conditioning | 2.332008 s | 1.497967 s |
| Four denoising steps | 53.906681 s | 45.954126 s |
| Full VAE decode | 36.366344 s | 25.961100 s |
| Private arena peak | 3,806,244,864 bytes | 3,806,244,864 bytes |

This is **20.10% less generation time**, or **1.252x throughput**, at the same
resolution. All 786,432 generated RGB bytes are identical. Both fixtures pass
native floating-point ABI, cancellation, deadline, erasure, release and reuse
checks. These are native engine observations, not installed desktop latency or
VirtualBox measurements. Existing 512px subject-fidelity limitations remain;
unchanged pixels do not establish better prompt adherence.

- Before: `builds/validation/image-generation/native-arm-1796581239666035000/`
- After: `builds/validation/image-generation/native-arm-1796581582699542000/`
- Before manifest: `builds/manifests/20261206T182038698697Z-34104.json`
- After manifest: `builds/manifests/20261206T182619884352Z-34865.json`
- Reproducible artifact comparison: `tools/native-image/compare-runs.py BEFORE AFTER`
  through `./build-kit run python3`. It compares typed inputs, terminal receipts,
  model identity, dimensions, peak memory and complete image bytes, then saves
  `performance-comparison.json` alongside the after evidence.

## Numerical coverage

`./build-kit run python3 tools/native-image/build.py --matmul-test` passed 200
full-graph comparisons covering F16/F32, widths 1–576, odd row counts and tails,
padded strides, batch broadcasting and one/four host threads. Each graph runs
both the original and tiled paths and requires bit-identical complete outputs.
The fixture also compares two realistic 576x128x512 matrix shapes across five
alternating before/after samples. Median host matrix time fell from 5.517 to
3.829 ms for F32 and 2.885 to 1.829 ms for F16. Host kernel timings are separate
from the complete native image result above.

Focused manifest: `builds/manifests/20261206T182609962927Z-34850.json`.

The native-image source/header dependency set already covers the new header on
both live and installed kernel links. Updated installer packaging and installed
runtime acceptance remain separate delivery steps.
