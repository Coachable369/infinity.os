# Native SDXL-Lightning image engine

The runtime is a privately linked CPU build of
`leejet/stable-diffusion.cpp` at `1d2af5ca3fc30dec9657a6cca8f87c20dfd83f1c`, with
its exact GGML submodule `57869ad3b7b1f49ae18e3238b0d69a9467a8f068`. It contains
the real CLIP encoders, SDXL UNet, Euler sampler and full VAE. There is no server,
host runtime, synthetic image fallback or tiny-autoencoder substitute.

The image-owned patch uses the four trailing training timesteps 999, 749, 499,
249 followed by terminal sigma zero. CFG zero means positive conditioning only,
matching the [official four-step recipe](https://huggingface.co/ByteDance/SDXL-Lightning).
Only two-dimensional `model.diffusion_model.*` weights are converted to Q4_0.
Other checkpoint tensors retain their source precision; native CLIP uses F16 and
the full SDXL VAE uses F32 activations with the upstream convolution storage types.
After sampling, the engine copies the exact unscaled latent, destroys generation
owners and resets its private heap. It then loads only VAE parameters and decodes
the full frame through the existing XL normalization and RGB conversion path.
The upstream
`CUDA_RNG` selector denotes its CPU Philox implementation here; no CUDA backend
is compiled or used. Explicit 64-bit seeds never fall back to wall-clock randomness. The exact
checkpoint, converted output and tensor-policy receipt are packaging inputs.

F16 and F32 matrix operations share each activation load across four independent
output rows. The image-private tile preserves each output's existing SIMD
accumulators, reduction order and scalar tail. Unsupported types and remaining
rows retain the original dot path; the portable scalar fallback remains available.
The bounded joining cohort still uses only image-eligible CPUs.

Run exact-output matrix coverage and paired host kernel timings with:

```
./build-kit run python3 tools/native-image/build.py --matmul-test
```

The December 6 paired native 512px run fell from 93.99 to 75.09 seconds with
identical RGB pixels, four workers, four steps and full VAE. See
`docs/sdxl-matrix-performance-2026-12-06.md` for evidence and acceptance limits.

The optional model is exposed as one immutable virtual file. A separate 8 GiB
boot-reserved arena bounds allocations. No image allocation uses text-model or
speech storage. Admission requires a separately authorized image worker; the
backend itself never borrows a speech worker, opens a camera or uses a network.
Cancellation and deadlines are checked at graph nodes, reads, allocations and
progress callbacks. A graph node may finish before cancellation takes effect.
Every terminal worker path scrubs its workspace before publishing a result.
The handoff preserves the original cancellation state and absolute deadline;
its latent reservation is erased on success as well as failure. Heap high-water
reporting retains the maximum across both phases.
The service must recheck the full session identity before saving RGB bytes and
must publish completion only after durable persistence succeeds.

The image-only ARM math units permit ordinary unaligned RAM vector loads after
the worker checks its current translation/alignment policy. Other native units,
allocator boundaries and shared CPU state remain unchanged. The image heap peak
includes its 8 MiB output/reset prefix and allocator overhead; it excludes the
separately mapped checkpoint, linked static storage and worker stack.

Prompts remain bounded to 4096 UTF-8 bytes. The retained conditioning context
adds at most 108 MiB inside the same 8 GiB arena for additional 75-token chunks.
Prompts of at most 75 bytes retain the original context size. All tokens remain
available to conditioning; the workspace policy does not truncate descriptions.

Build the host conversion tool with:

```
./build-kit run python3 tools/native-image/build.py --host-converter
./build-kit run build/native-image/host/sd-image-convert INPUT.safetensors OUTPUT.gguf
```

Build a native object with:

```
./build-kit run python3 tools/native-image/build.py --target aarch64
```

The native output is `build/native-image/aarch64/private-native.o`; x86_64 uses
the same source and its own target directory. Existing immutable freestanding
newlib and libc++ archives are read as dependencies, never rebuilt or changed by
this tool. All patched source copies and compiler flags belong to native-image.
Image-private malloc/realloc copies replace Newlib's legacy 2 GiB request gate
with a checked `PTRDIFF_MAX` limit. Compile-time assertions require the audited
64-bit chunk, offset and pointer representation; the unchanged private `_sbrk`
still enforces the 8 GiB reservation. Shared allocator archives remain unchanged.
The native graph uses checked concrete/ancestor type tags because the private
C++ runtime is built without RTTI. Mismatched graph nodes fail the image job.
ARM-only register adapters preserve the C runtime's floating-point calling
convention when calling the kernel's existing soft-float conversion primitives.

Run focused graph-cast, immutable-stream and request-boundary checks with:

```
./build-kit run python3 tools/native-image/build.py --self-test
```

A prepared image request remains queued when its dedicated worker is temporarily
occupied. Only requests with no granted worker lease retry, at most once per
50 ms. Cancellation and the original absolute deadline settle queued requests
without a worker; session revocation is checked before retry. This does not
change speech reservations or the shared worker scheduler.

```
./build-kit run python3 tools/native-image/build.py --queue-test
./build-kit run python3 tools/native-image/handoff-probe.py --queue
```

The first gate exercises the production Rust queue and service authorization
with controlled native boundaries. The second exercises the actual ARM C port's
cadence, cancellation, deadline, prompt erasure and reuse without model inference.

The focused prompt gate exercises the real vocabulary, tokenizer and GGML
allocation shapes, including maximum-length UTF-8 descriptions:

```
./build-kit run python3 tools/native-image/build.py --workspace-test
```

After an ARM object build, compare its actual dot kernels with strict code
generation in a disposable hardware-accelerated ARM guest:

```
./build-kit run python3 tools/native-image/math-probe.py
```

Exercise the actual native port's phase reset, allocator reuse, cancellation,
deadline and terminal erasure using counted inference wrappers:

```
./build-kit run python3 tools/native-image/handoff-probe.py
./build-kit run python3 tools/native-image/handoff-probe.py --allocator
```

That lifecycle fixture performs no model inference. The separate real-weight
VAE comparison and complete text-to-image run remain required acceptance gates.
The allocator variant covers requests around 2 GiB, the full VAE graph buffer,
alignment, free/reuse, realloc and overflow/capacity failures. A real 1024px VAE
decode can be tested without repeating text conditioning and sampling:

```
./build-kit image-native-probe --decoder-test
```

This decoder fixture uses a known latent and is not text-to-image proof.

Host conversion, successful cross-linking and typed service tests are separate
from actual native SDXL inference acceptance. Memory peak, generated pixels,
cancellation/restart and installed resource parity require their own evidence.

Ship the contents of `licenses/` with both live and installed image resources.
