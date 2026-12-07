# VirtualBox ARM native compute investigation — December 7

## Scope and acceptance

Target: the user's Apple M2 Max Mac, VirtualBox 7.2.16r174877, ARM guest. Checklist: establish actual native GPU access; verify Bonsai-format arithmetic; measure meaningful throughput before enabling inference; preserve the installed CPU path, frozen audio and user VMs. Image subject fidelity remains a separate acceptance item.

**Native GPU arithmetic works. Production Bonsai acceleration is not complete.** No runtime driver, model replacement, editor change or audio change is shipped by this investigation. The new code is a reproducible native EFI compute harness, not an installed InfinityOS GPU backend.

## Actual device and numerical proof

The private guest discovered PCI `15ad:0406` (SVGA3), MMIO BAR `0x90400000`, interface ID `0x90000003`, DX contexts and Shader Model 5. It submitted physical command buffers, created guest-backed objects/context/shaders, executed compute, and read back real results. This replaces the earlier assumption that VirtualBox graphics could not expose a usable native compute protocol. It does not establish model inference performance.

The final fixture computes a 16,384 by 5,120 PQ2/Q8 matrix. All output rows match both independent scalar arithmetic and the unchanged production ARM dot-product kernel, including varied signed half scales and non-power-of-two activation scales. The shader caches packed payload words, reads vector activation words, performs exact integer-valued partial products in F32, and uses a separate ordered GPU reduction. Only the final result buffer is read back. Weight upload and initialization are deliberately excluded from warm timing; they must be included in any inference claim.

Six bounded performance iterations were measured. The last two columns are paired native-device timings, **not installed token rates**:

| Iteration | Matrix rows × width | Warm GPU median | One CPU core median |
| --- | --- | ---: | ---: |
| Serial packed block, combined readback | 1,024 × 5,120 | 1.041 ms | 0.140 ms |
| Cooperative block reduction | 1,024 × 5,120 | 0.866 ms | 0.099 ms |
| Larger cooperative workload | 16,384 × 5,120 | 4.898 ms | 1.606 ms |
| Split buffers, GPU reduction, batched commands | 16,384 × 5,120 | 2.958 ms | 1.655 ms |
| Vector dot products | 16,384 × 5,120 | 1.765 ms | 1.631 ms |
| Cached payload/vector loads | 16,384 × 5,120 | 1.407 ms | 1.607 ms |

Every listed row passed its numerical fixture. An intermediate cached-load shader had an incorrect resource swizzle and failed all rows; it was corrected before its timing was accepted. A harness link failure and a generated-header include-order failure were also corrected. No failed candidate was added to the production inference path.

The stronger final fixture measured 1.494 ms GPU versus 1.632 ms for one CPU core (1.09×). This is insufficient evidence for replacing the existing **multicore** path or for the requested major speedup. After the six unsuccessful performance iterations, further tuning stopped under the repository correction-loop limit. The probe's functional acceptance must not be presented as throughput acceptance.

## Evidence

- Six-iteration receipts: `builds/validation/gpu-native-dec07/comparison.json`, backed by the individual `.bin` files.
- Varied-scale numerical run: `builds/validation/native-gpu/1796671099234779000/result.json`; manifest `20261207T191817891081Z-75170.json`.
- 3D-disabled rejection/skip: `builds/validation/native-gpu/1796671129467418000/result.json`; manifest `20261207T191848121148Z-75221.json`. The guest reports SM5 absent and submits no compute work.
- Final named-profile run: `builds/validation/native-gpu/1796671232447331000/result.json`; manifest `20261207T192031098013Z-75298.json`. Zero numerical mismatches, 1.507 ms GPU versus 1.636 ms single CPU (1.085×).
- Reusable entry point: `./build-kit native-gpu-probe`; implementation and boundaries in `tools/native-gpu-probe/README.md`.

These are isolated native EFI guests with no network or audio. They are not installed-system tests. The previously named `infinityos-4` VM was not registered; no user VM was created, changed or removed. Probe VMs are shut down and unregistered. No host inference service or cloud computation was introduced.

## Remaining failures and next architectural gates

- Installed Bonsai throughput remains the previously reported approximately 3.4 tokens/s; no new installed decoding or first-source improvement is established.
- A production GPU backend still needs native kernel discovery/ownership, bounded asynchronous scheduling, buffer and model lifetime handling, cancellation, fault recovery and CPU fallback. EFI blocking poll loops must not be transplanted into the desktop reactor.
- The probe reports a 4 GiB guest-object memory budget and 1 GiB maximum MOB. The current Bonsai file is approximately 7.2 GB. A measured residency/streaming strategy and grouped matrix operations are necessary; silently uploading the whole model on every token is not a solution.
- Full-graph timing must include activation preparation, transfers, recurrent layers, model loading and editor delivery. Neither successful shader dispatch nor a single-core comparison proves a usable application speedup.
- Image subject accuracy remains unresolved; no new accuracy claim or image-model change is made. A distinct candidate is [FLUX.2 Klein 4B](https://huggingface.co/black-forest-labs/FLUX.2-klein-4B), supported by current upstream [stable-diffusion.cpp](https://github.com/leejet/stable-diffusion.cpp/blob/master/docs/models/flux2.md). It requires a new transformer, Qwen3 text encoder and VAE support absent from the currently pinned native image engine. It has not been downloaded, benchmarked or accepted here. Another SDXL prompt rewrite would not establish a fix.

The existing ARM ISO has **not** been replaced by this experimental-only change. It does not contain a production GPU inference backend. The implementation cycle remains incomplete; a new installer will be required after a native runtime candidate actually passes performance and installed-system acceptance.
