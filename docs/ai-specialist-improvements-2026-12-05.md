# AI specialist improvements — December 5, 2026

## Changes

- Added Bonsai coding and SDXL-Lightning image entries to the existing widget
  selector. Specialist selections keep Hermes for communication. Image selection
  survives identity persistence without reinterpreting the historical Hermes slot.
- Explicit image creation requests enter the existing authorized image operation
  with the original owner, session and prompt. Tests cover every widget model,
  incorrect owners, negation, explanatory questions and software requests.
- Display the actual leased model in the existing application assistant subtitle
  and coding prefill progress. Existing geometry and artwork are unchanged.
- Inhibit inactivity logout during bounded work owned by the same local session.
  Expiry, cancellation, explicit lock and identity changes retain their authority.
- Reduce irrelevant coding context and accelerate Bonsai's packed ARM matrix and
  shared recurrence kernels without changing worker ownership or the audio path.
- Embed a pinned FP16-safe SDXL VAE and reject nonfinite latents or decoded tensors.
  The image stays local and publication still uses the user's Documents namespace.

## Measured evidence

| Check | Result | Evidence |
| --- | --- | --- |
| Bonsai numerical tests and two-token reference | 10 tests passed; reference argmax 353 retained | `builds/ai-native-optimizations.log`; manifest `20261205T233002601961Z-81480` |
| Warm two-token native engine on the Mac host | 1.1347s → 0.84034s, about 35% more throughput | Same numerical/reference run; not installed timing |
| Calculator prompt | 705 → 485 tokens, 31% smaller | `builds/ai-specialist-final-contracts.log`; manifest `20261205T231538833275Z-80743` |
| Complete source workflow before final DotProd optimization | First output 203.861s; 1,035 output tokens in 719.747s; ARM compile/link, streaming and lease cleanup passed | `build/ai-widget-performance/calculator/result.json` and `attempt.json`; manifest `20261205T231732690231Z-81132` |
| Original SDXL VAE with finite saved 1024px latent | All 3,145,728 decoded values nonfinite | `builds/image-decode-original-vae-1024.log`; manifest `20261205T233713636480Z-81756` |
| Corrected VAE embedded in local GGUF, no external VAE override | Zero nonfinite values; coherent lighthouse watercolor; 48.610s host decode with eight threads | `builds/image-decode-bundled-vae-1024.ppm`; manifest `20261205T233911675339Z-81824` |
| Widget selection/persistence, image routing and nonfinite rejection | Passed final executable contracts | `builds/ai-specialist-contract-receipt.log`; manifest `20261205T235516299381Z-82418` |
| Production ARM decoder with the same saved latent | Correct 1024px lighthouse; ready at 580.993s; peak arena 7,130,521,600 bytes; no exception; latent scrubbing and release passed | `builds/validation/image-generation/native-decoder-arm-1796514302032101000/evidence.json` and `vae-decoder-fixture.png`; manifest `20261205T234500692808Z-82131` |

The source workflow's compile success does not establish generated application
correctness. Manual inspection found calculator domain errors; no functional
calculator claim is made. Host reference tools are separate diagnostic binaries,
not external services or dependencies used by the installed OS.
The standalone native decoder used hardware-accelerated QEMU and the production
freestanding object. Its latent came from the host denoiser; it is not a complete
native text-to-image or installed desktop acceptance run. Idle-inhibition and
native-image self-tests passed earlier in manifest `20261205T234348128590Z-81969`;
that combined run subsequently failed compiling the probe's missing copy
declaration, fixed before the passing native run above.

## Remaining acceptance

- No 10x speedup is established. SDXL's corrected VAE is a correctness improvement;
  the production image engine still has one worker and no measured speed gain.
- Installed widget operation, generated-image appearance, inactivity behavior and
  model timing must be exercised after installing the updated ISO. A standalone
  native decoder probe does not establish installed-session acceptance.
- `infinityos-4` has eight CPUs and 22,480 MiB RAM. ARM VirtualBox image admission
  needs at least nine CPUs because the timer and frozen speech cohort retain
  their reservations. Full image plus text-model memory fit is not validated at
  the current VM allocation. No VM settings or disks were changed by this task.
- No updated x86 runtime or installed x86 acceptance is claimed.

Unrelated Studio edits and the pre-existing voice-conversation edit remain outside
this change. No direct audio implementation, model or worker reservation changed.
