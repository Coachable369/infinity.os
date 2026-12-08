# Fast coding and image-model qualification — December 7

## Acceptance checklist

- Keep Hermes as communication model and Bonsai 27B available for coding quality.
- Evaluate a smaller Bonsai for useful coding throughput, but switch the default only after generated programs compile and behave correctly.
- Check animal subjects in actual generated images; a faster anthropomorphic rider is not a fidelity fix.
- Keep all shipped inference inside InfinityOS. Host reference executions qualify candidates only.
- Preserve audio, user VMs and unrelated working-tree edits. Package an ARM-only ISO after the fixes are accepted.

## Current status: incomplete, no new installer

The 4B default/UI/boot/package edits were withdrawn from the working tree after coding-quality failures. The shared 4B engine and qualification harness remain under evaluation. The original 27B coding default is unchanged. No new ISO includes this work yet.

### Bonsai

The shared geometry implementation supports the pinned 4B artifact without copying the 27B command or application stack. It handles 512-lane rotation, tied embedding/output weights, F32 recurrent gates and the smaller recurrent geometry. The native probe measures 23.538 tokens/s; thirty prompt tokens take 1.200 seconds through the three-token path versus 1.287 sequentially. These are standalone native measurements, not installed desktop throughput.

Independent reference logits, interrupted state/resume/rewind, and exact batched-versus-sequential logits passed. Evidence: `builds/manifests/20261207T201513804271Z-88224.json`, `20261207T201433597758Z-88065.json`, and `20261207T202058222572Z-89250.json`.

Actual generated-program acceptance failed. A simple C Fibonacci program compiled and emitted the requested sequence. The Python calculator parsed but its advertised operations did not execute correctly. Repair returned the same faulty program. Recommended nonthinking sampling also failed; an extended thinking trial returned syntactically invalid Python. The C calculator trials for both 4B and 9B were invalid. Reports and responses are retained under `builds/validation/bonsai-fast-quality-dec07/`. No reasoning/sampler change is shipped.

Increasing only the Bonsai single-token AP chunk from 32 to 128 rows measured 5.630 native tokens/s versus 5.160 before. The installed result is still unverified. Speech reservations, BSP work bounds and three-token chunks are unchanged. The worker-cancellation harness had a false start notification from BSP assistance; it now waits for an actual AP callback. Four focused queue tests pass (`20261207T204446129924Z-90312.json`). The preceding 25 math checks also passed. This is not yet a solution to the usability complaint.

### Image candidate

FLUX.2 Klein 4B Q8 with Qwen3 4B Q4 text encoding and the small decoder produced a literal dog on a horse in a host Metal reference and a literal cat on a horse in a CPU-only reference. A plain dog prompt still produced an anthropomorphic rider. The successful prompts describe the animal's physical form explicitly; general subject-preserving conditioning and broader acceptance remain open. The CPU reference took 121.975 seconds for 512px/four steps with six threads. These results do not establish native or installed performance.

The private native port links against the unchanged freestanding runtime libraries and uses immutable resource views, a bounded arena, cancellation and deadlines. Lazy stage admission, zero-copy compatible diffusion weights and aligned F32 normalization buffers reduce peak image workspace to 4,391,198,720 bytes. Removing strict-alignment and out-of-line memory-copy penalties from image-owned RAM math produced an actual native 512px image in 147.821 seconds, with six CPU participants. The image shows a normal dog seated on a horse, without a human-shaped rider; the horse's head is cropped. This uses the explicitly expanded literal-anatomy prompt, not the user's unexpanded short prompt. Evidence: `builds/validation/flux2-accuracy-dec07/native-1796681860069664000/image.png` and its typed receipt. This is a private native guest, not installed-system acceptance, and is not a like-for-like speed win over the current SDXL backend.

The new image-only team interface determines final membership before graph barriers, reserves only existing image-eligible idle APs, preserves the six reserved service CPUs, and joins every callback before returning. Host behavioral checks passed partial capacity, exact lane membership, cancellation, cleanup and existing speech-background scheduling (`20261207T223050580377Z-999.json`). A C failure-containment adapter and native integration remain under validation. No image backend or packaged model has been switched.

Source and candidate receipts: `builds/.studio-work/native-flux/`, `builds/.studio-work/flux2-qualification/models.json`; image evidence: `builds/validation/flux2-accuracy-dec07/`. These private prototype paths are not production packaging inputs.

## Coding-specialized candidates

The user authorized a coding-specialized fast default only after generated-code checks pass. The pinned Qwen2.5-Coder 7B adapter now runs through the existing native Transformer/Service interfaces, with grouped KV geometry, projection biases and split-half RoPE. A private ARM greeting probe measured 12.406 tokens/s and 1.521 seconds to its first token (`20261207T214317507359Z-98933.json`). This is not installed coding throughput. It is not wired into the model catalog, boot payload or default selection. Independent logit agreement and meaningful generated-code acceptance remain open.

Qwen2.5-Coder 1.5B/7B, Qwen3 4B Instruct 2507 and Qwen3.5 4B Q4 candidates have not yet passed the complete calculator checks. Host reference runs are diagnostic-only and never used as runtime services. Natural fenced-source prompts avoid control markers entering generated programs; compiler repair now retains the originating native SDK contract. The Qwen3 4B Python candidate passes decimal/negative arithmetic, zero-division rejection and quit, but permits nonfinite overflow; its C candidate does not compile. Qwen3.5 nonthinking output still violates native C APIs and misroutes Python interactive input. The original reasoning trials used an incomplete chat prefix and are not valid model-quality evidence. A corrected-template sampled C trial exhausted its 6,000-token budget without a final answer (269.214 seconds, host reference only). The corrected Python reasoning trial also exhausted its 6,000-token budget without a final answer (259.668 seconds); no reasoning behavior has been changed in production. The latest 7B Python candidate handles quit and rejects nonfinite inputs, but still permits nonfinite results; a real-error repair check remains pending.

Exact candidate artifacts and reports are under `builds/validation/qwen-coder-dec07/`. No fast default, image replacement, updated installed environment, or new installer is claimed by these experiments.

## Focused implementation checks

The real editor-assistant behavioral executable and the image-team contract both passed under build-kit manifest `20261207T223050580377Z-999.json`. Natural fenced source uses the existing transactional admission path. Prompt instructions now precede document data consistently, and repairs retain native SDK restrictions. These checks prove editor/state behavior, not generated-program correctness or installed runtime performance.

The C team adapter also passed after replacing deprecated atomic initializer macros (`20261207T225535498436Z-2117.json`). Its combined native I8MM/dynamic-team run produced a correct literal dog-on-horse image in 184.381 seconds (`20261207T224637651602Z-1867.json`, `native-1796683650217920000`). Because both the math flags and team adapter changed, the slowdown cannot yet be attributed to either one. I8MM is not promoted; the private builder is restored to the SDOT target pending a matched run.

The reordered 7B runtime repair fixed nonfinite result display but introduced a division-by-zero TypeError: nine of ten actual interaction scenarios passed. Tests observe numeric values entering formatting and actual input consumption, not response prose. A focused editor test additionally found that repair prompt reordering broke the installed-library directory's required objective suffix; the production assembly has been corrected to retain that suffix, including when referenced source lines are added. Revalidation passed under `20261207T230652728883Z-2425.json`; the repair and source-framing changes are committed as `779b442b`.

Qwen2.5-Coder's GGUF chat template includes a default system turn absent from the initial candidate adapter/reference. The candidate-only native path and reference now include it; Hermes/Bonsai conversation templates are unchanged. Correct-template first-pass C still used unavailable `strtod`, so no default change is accepted from that run (`20261207T225647888583Z-2169.json`).

The Qwen3.5 4B reasoning-budget trial did not resolve coding quality: the C result was incomplete and the Python calculator did not wire operands consistently. Those candidates remain unselected. The next authorized candidate is Qwen3-Coder-30B-A3B-Instruct Q4_K_M, pinned to Unsloth revision `b17cb02dd882d5b6ab62fc777ad2995f19668350`, expected SHA-256 `fadc3e5f8d42bf7e894a785b05082e47daee4df26680389817e2093056f088ad`. Its 18,556,689,568-byte footprint also requires an explicit VM memory-admission decision; a host reference result alone will not qualify it for the installed default.

## SDK support and remaining qualification failures

Commit `e9f75e6f` adds shared checked fixed-point decimal operations to the native
C compiler and installed SDK package sources. The API passed 30,405 arithmetic
cases, 2,009 parse/format round trips, both target object builds and actual ARM
Clang/link/execution with memory reclamation. See `native-decimal-sdk-2026-12-07.md`.
This is SDK support, not evidence of a coding-throughput gain.

The repaired 7B Python calculator passed 13 host interaction cases
(`20261207T233536510883Z-3379.json`). The shorter C result using the SDK compiled,
but failed clear. Subsequent runtime repair still failed visible zero display,
reset and invalid-operator recovery. The final C check observes numeric strings
actually supplied to printf, converts those to typed decimal values, and checks
input consumption; merely calling the formatter is not accepted as displaying
its value. Evidence: `builds/validation/qwen-coder-dec07/clear-runtime-repair.behavior.json`.
No candidate has passed the combined C/Python qualification.

Qwen native/reference token IDs agree exactly. The 30-token prompt's full-vocabulary
relative RMS difference remains 0.025956 against the provisional 0.02 threshold.
A one-token graph trace shows agreement around 1e-6 through the first two layers,
then accumulation of differences beginning at the third layer's down projection.
Signed activation quantization and an exact-float private variant did not improve
the final comparison; neither change was applied to production. This narrows the
investigation to numerical drift rather than a prompt mismatch, but does not
establish native model acceptance. Trace manifest: `20261208T000728506611Z-5516.json`;
prefix comparison: `20261208T000153567161Z-4820.json`.

The expanded literal-anatomy SDXL dog-on-horse prompt completed in the native probe
but produced a dog/horse hybrid rather than two correctly arranged animals.
Evidence: `builds/validation/image-generation/native-arm-1796686446213876000/image.png`,
manifest `20261207T233404094678Z-3282.json`. It is not an accuracy fix.

The default remains Bonsai 27B; Hermes communication and the frozen audio pipeline
are unchanged by this work. Experimental model adapters and generation guidance
remain uncommitted and unselected. No new ARM ISO or installed-system acceptance
is claimed. Completing a qualified model integration, memory admission, image
composition acceptance and ARM packaging remains outstanding.
