# Native VirtualBox ARM compute probe

Run `./build-kit native-gpu-probe` on the ARM Mac with VirtualBox and the existing LLVM/lld/mtools dependencies. To verify the unsupported-device path, run `./build-kit run python3 tools/native-gpu-probe/run.py --disable-3d`.

This boots a small **native EFI numerical harness**, not an installed InfinityOS kernel. It creates its own 2 GiB, two-vCPU ARM VM, with no networking or audio, and a private 64 MiB disk. It never selects, reprovisions, stops or changes a pre-existing VM. The process waits at most 90 seconds and unregisters its own VM. Run files remain under `builds/validation/native-gpu/`; no native guest dependency on macOS APIs, Linux, POSIX, an inference server or the internet is introduced. VirtualBox implements the virtual GPU on the host, as it implements other emulated devices.

Implemented protocol proof:

- PCI SVGA3 MMIO discovery and actual guest capability reads.
- Physical command buffers, bounded polling, device queue start/stop and typed completion checks.
- Guest object tables, page-table-backed memory objects, DX context and shader tables.
- Hand-assembled Shader Model 5 compute programs; no DirectX SDK or external shader compiler.
- Packed Bonsai PQ2 weights and signed Q8 activations, with half-scale decoding.
- Separate immutable weight, GPU partial-result and final readback buffers.
- Ordered GPU block reduction and one batched dispatch/readback submission.
- Numerical comparison of all 16,384 output rows (width 5,120) against independent scalar arithmetic and the production ARM dot-product kernel. The fixture includes all packed coefficient values, both halfword alignments, signed activations, and varied positive/negative half scales and non-power-of-two activation scales.
- Explicit skip when 3D/SM5 support is absent.

`result.json` separates cold GPU dispatch, ten warm measurements, single-CPU measurements, numerical agreement and inference acceptance. A successful probe **does not** establish an end-to-end Bonsai speedup, installed-runtime acceptance, arbitrary-shape support, production resource cleanup, GPU scheduling or cancellation safety. Those gates remain open. The host controls only test setup and artifact extraction; mathematical outputs come from the native guest and its GPU command stream.

The native CPU benchmark subset is generated from three unchanged functions in `kernel/runtime/ai/qwen/bonsai_math.c`; the source digest is recorded. It is a timing comparator, not a source-text test oracle. Actual shader outputs determine numerical acceptance. No duplicate CPU inference implementation is maintained here.

Protocol references are the VMware MIT-licensed ABI headers published in Oracle's [VirtualBox source](https://github.com/VirtualBox/virtualbox/tree/master/src/VBox/Devices/Graphics/vmsvga_include): `svga_reg.h`, `svga3d_cmd.h`, `svga3d_dx.h`, and `VGPU10ShaderTokens.h`. The shader emitter and harness are repository-native code, not copied host graphics backend code.
