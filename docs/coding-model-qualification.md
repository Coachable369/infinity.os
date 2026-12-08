# Coding performance and repair checkpoint

Current delivery (2026-12-08): Qwen2.5-Coder 7B is the default native coding
engine; Bonsai 27B remains selectable and Hermes remains the communication model.
Installed ARM streaming sustained 7.35 tokens/s; initial context processing still
takes about 74 seconds. Cancellation and both coding-model switches passed.
The updated incremental ARM ISO is published; no GPU backend or 10x gain is claimed.


## Implemented behavior

Saved-document runtime repairs can return a single unique SEARCH/REPLACE block.
The editor checks the saved source fingerprint and revision, applies the block to
an isolated candidate, and preserves compiler validation and explicit Run.
Compiler retries against private candidates do not inherit this patch authority.
Malformed, ambiguous, cancelled and stale edits cannot replace the document.
For C only, uniform space indentation may differ; every source token and relative
indent must still match a unique complete block. Python continues to require an
exact match. Existing whole-source repair remains available for disjoint changes.

Calculator guidance now uses the actual native decimal SDK signatures and status
conventions, requests both clear and reset, finite numeric handling and EOF
recovery. Graphical calculator requests retain graphical interaction requirements.
Guidance is not evidence that generated programs work.

## Actual evidence

- Focused editor behavioral checks passed, including patch isolation, stale
  revisions, ambiguous blocks, compiler fallback, atomic undo and no automatic
  relaunch. Manifest: `builds/manifests/20261208T063037801667Z-8560.json`.
- Qwen2.5-Coder 7B host-reference localized C repair passed 13 executable input/
  output/exit cases. Generated patch took 87.24 seconds, versus 119.57 seconds for
  the earlier full-file proposal, which did not fix the failure. These are host
  reference timings, not installed-system throughput.
- Native ARM Qwen 7B Python repair: 853 prompt tokens, 385 output tokens, first
  token 74.10 seconds, 8.49 tokens/s, total 119.45 seconds. Its generated program
  passed 14 host-executed interaction cases including finite inputs/results,
  division recovery, both reset commands and EOF. Native-generation manifest:
  `builds/manifests/20261208T061037793500Z-7937.json`.
- The same native run's C whole-file retry still failed to correct the source.
  Neither model selection nor installer payload was changed by this checkpoint.
- Native localized C repair subsequently passed all 13 executable cases. A
  localized Python trial missed coordinated input validation, so localized
  prompting is now C-only; Python retains the previously accepted whole-source
  prompt. Focused policy/editor verification passed in
  `builds/manifests/20261208T064507297197Z-9287.json`.
- The refreshed Qwen3 4B trial still failed arithmetic and Python execution;
  it is not eligible to replace the coding default. Qualification manifest:
  `builds/manifests/20261208T064546901503Z-9353.json`.

## Open acceptance

Installed execution of the localized C repair, broader generated-code
quality, model memory/payload integration, and usable installed throughput remain
open. The latest smaller-model trial uses the corrected SDK guidance. No default
coding model change, GPU inference, installed VM update or new ISO is claimed.
Direct audio and its CPU reservations are unchanged.

## Separate image accuracy evidence

Four-step native FLUX.2 Klein 4B Q4 with explicit literal-animal conditioning
produced a normal dog and a normal cat, respectively, sitting on a fully framed
horse. Both saved images were visually inspected. Native manifest:
`builds/manifests/20261208T062017241139Z-8219.json`. Six-worker completion was about
145-147 seconds. This remains a private candidate; short-prompt generalization,
installed integration and packaging are not accepted. A two-step trial failed
visual accuracy and was rejected. The user subsequently directed performance
work back to the coding model; no audio-worker borrowing was authorized.

## Native fast-model integration (December 8)

Qwen2.5-Coder 7B Q4_K_M is the fast coding candidate; Hermes remains the
communication model and Bonsai 27B remains an explicit quality selection.
The engine uses the existing native transformer and CPU workers, with Qwen2
biases, tokenizer segmentation, split-half RoPE and its exact tensor geometry.
Coding-only independent attention heads run in bounded batches of at most six.
No host service, GPU passthrough, audio worker borrowing or speech change is
introduced.

Paired native ARM engine runs used identical prompts and emitted identical
responses before and after attention parallelization:

| Case | Prompt/output tokens | Before | After | First token before/after |
| --- | --- | --- | --- | --- |
| C repair | 1496 / 72 | 7.36 tokens/s | 10.95 tokens/s | 148.05 / 119.95 s |
| Python trial | 899 / 530 | 8.13 tokens/s | 11.27 tokens/s | 82.48 / 67.39 s |

Manifests: `20261208T063237802969Z-8814.json` and
`20261208T063845849922Z-9040.json`. The C repair passed 13 executable cases.
The paired localized Python trial is timing evidence only: its output failed
quality checks and localized Python prompting was rejected. The accepted
whole-source Python repair and its 14 cases are documented above. A separate
logit comparison remains outside its provisional 0.02 relative-RMS threshold
(actual 0.025956); matching generated tokens and behavioral cases do not close
that numerical comparison.

The installed integration reserves the previous maximum coding weight window
and arena, loading one pinned engine at a time. Boot prefers the packaged P6
Qwen payload. Bonsai P3 remains packaged and loads on selection through bounded
native FAT reads, incremental SHA-256, an idle-execution barrier and a finite
deadline. No model is advertised ready before artifact verification. Failed
selection does not silently execute another coding engine. Switching does not
replace an active coding job. Existing UI indices and durable tags are preserved;
Qwen appends index 6 with a new durable tag. The existing selector displays actual
loading progress and the editor names its actual inference model.

Focused FAT reader, attention batch and worker checks passed in
`20261208T071051638149Z-10485.json`; that aggregate stopped at the original
selection compatibility failure. Corrected saved selection and remount checks,
and the ARM bootloader build, passed in
`20261208T071559410492Z-11719.json`. The unoptimized aggregate initially exceeded
the host main-thread stack; focused optimized preference checks passed. Installed
throughput, model switching and the new ARM ISO remain pending at this checkpoint.

Final preference coverage was consolidated to reuse its existing identity fixture;
the normal unoptimized host contract now also passes:
`20261208T072158248691Z-12471.json`. Updated installed ARM kernel build:
`20261208T071851323492Z-12089.json`; the frozen audio object matches its accepted
baseline. Installed acceptance is running against that immutable kernel.

## Installed coding delivery

The private disk-only ARM guest booted the new loader and verified P6 Qwen model,
authenticated, and generated through the real application/editor dispatcher.
Actual model identity was read from the versioned coding snapshot, not inferred
from the selector label. Across 442 output tokens in 60.14 seconds, it sustained
**7.35 tokens/s**. First-token observation was **73.63–73.84 seconds** for 748
prompt tokens. The first 128-token window measured 6.91 tokens/s. These installed
numbers supersede the faster standalone engine timing for end-user claims.

Native framebuffer captures show live source appearing while the committed
buffer remains unchanged; the assistant labels Qwen2.5-Coder 7B and reports real
source/token progress. Editing cancels generation, retains the user's edit, and
does not start compilation. This is streaming/cancellation acceptance, not a
completed generated-application correctness test. The private fixture omitted
old image weights to fit its historical 16 GiB ESP; production packaging retains
SDXL, and no image or audio runtime regression is inferred from this probe.

Switching to Bonsai read and verified all 7,206,168,928 bytes in 85.59 seconds.
The return-switch harness initially missed an arrow-key dispatch and selected
Images (index 5), so that aggregate manifest is failed:
`20261208T072229813901Z-12495.json`. Its passed generation evidence is retained at
`builds/validation/coder-installed/fast-dec08/benchmark-1796714634541625000/evidence.json`.
The targeted switch retry waits for each actual highlighted row and uses End
for the appended fast-model choice. No production change or generation rerun was
made for this input-harness correction.

The state-wait retry exposed the actual cause of the picker failure: the reader
of the packed menu state still clamped selection to 5 even though the writer and
menu geometry allowed index 6. Manifest `20261208T072930307674Z-12937.json` records
that failure. The bound now derives from `MODEL_CHOICES` on both read and write.
A focused behavioral test publishes and reads every model index plus an invalid
index; the installed retry uses a new kernel containing only this production
picker correction. Earlier generation measurements remain valid for the unchanged
inference implementation. This corrects the initial input-harness diagnosis.

Final installed picker and model-switch acceptance passed in
`builds/manifests/20261208T073654329143Z-13636.json` with source `89e54bf6` and
immutable kernel `builds/validation/desktop-repaint-dec06/coder-picker-dec08/installed-kernel-qemu.elf`.
The focused picker test and kernel build passed in
`20261208T073310683561Z-13019.json`. Both native model identities were observed
ready after complete disk reads and pinned digest verification: Bonsai in
81.89 seconds after selection, then Qwen in 54.72 seconds. The final native
selector screenshot was reviewed. No further inference changes were made after
the 7.35 tokens/s installed run. User VM state was not modified; only the
completed disposable test disk and reproducible superseded probe artifacts were
removed, retaining reports, screenshots, source and the final tested kernel.

Remaining performance limitation: 74 seconds of initial context processing is
still substantial. The 10x performance aspiration is not met. Completed native
application behavior beyond the documented C/Python quality cases, GPU inference,
and x86 installed acceptance are not claimed by this delivery.

## ARM delivery receipt

- Canonical artifact: `builds/InfinityOS-aarch64.iso`.
- Size: 30,300,063,744 bytes (28.22 GiB).
- Published: 2026-12-08 07:51:32 UTC.
- Successful manifest: `builds/manifests/20261208T074119870026Z-13795.json`.
- Build source: `a3bb88ab9267d1a4b8c4d31d2cd7a376420b83c6`, with existing unrelated
  working-tree Studio assets preserved and packaged normally, not committed here.
- Command: `./build-kit incremental --build-only --target aarch64`.
- ARM only; release tests and ISO checksums skipped. This is incremental packaging,
  not a full release validation or a new installation into the user's VirtualBox VM.
