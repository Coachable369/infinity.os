# App update stuck at Ready — investigation

Status: **reported app-update behavior accepted on installed ARM; updated ARM ISO published**.
The exact follow-up saved a revised application; the generated GUI passed arithmetic,
visible pixel updates, lifetime and cleanup checks. Evidence is composed across
successive private disk-only boots, not one uninterrupted test.

The reported request is `Update the application. Implement a UI.` after a
generated Python calculator has launched. The user confirmed that Ready remains
visible for more than two minutes; the editor still shows the prior completed plan.
The installed build identity remains unconfirmed.

Focused evidence:

- `20261209T032519273321Z-46192.json`: source-intent behavioral contracts pass,
  including separate scheduler polls between native save, compile and launch
  receipts before the exact follow-up. These receipts are supplied by the harness;
  this is not installed Python execution.
- `20261209T032431034206Z-46133.json`: actual Hermes inference through public
  `submit_chat` after the retained completed plan admits `SourceUpdateCurrent`
  and an owner-bound source ticket. Admission took 6.419 seconds on this host;
  this is not a guest performance measurement or proof that source was updated.
- `20261209T032128655814Z-45838.json`: private installed ARM kernel linked at
  `builds/validation/desktop-repaint-dec06/update-stall-dec08/installed-kernel-qemu.elf`.

The installed harness now offers `--followup-only`, which skips the unrelated
throughput benchmark, creates the Python terminal calculator, sends the exact
reported update, verifies source/version changes while retaining the original
process, and explicitly launches the revision for calculator interaction checks.
The first attempt was blocked by a hung VirtualBox save-state. On December 9,
the user explicitly authorized forced power-off. The exact hung VM process was
terminated, its state became aborted, and its disk was left unchanged.

Next: run the bounded installed follow-up against the private kernel, inspect
the first failed typed state transition, and fix that failure before packaging.
Do not treat the passing routing contracts as application-update acceptance.

## December 9 installed evidence

- `20261209T164552689739Z-48636.json`: disk-only private installed ARM guest,
  current coding payload. Initial Python calculator generated/validated/launched
  in about 90 seconds. The exact follow-up admitted a new goal in 14.558 seconds;
  source streaming started at 145.639 seconds and version 3 replaced version 2
  at 269.125 seconds. The original process remained alive while the isolated
  validator ran. This run did **not** reproduce stalled execution.
- Explicitly launching the revised source exposed a real defect: operation
  buttons, no number-entry controls, and a display ID overwritten by a button.
  GUI arithmetic therefore failed. Saving and validation are not functional
  acceptance or hot-reloading of the old process.
- Evidence: `builds/validation/coder-installed/ready09/terminal-ui-followup/`
  and exported versioned sources under `ready09/exported/`.

## Ready publication defect

The cached plan summary previously omitted ready/running task counts. A busy
executor followed by successful admission could leave all compared fields
unchanged, suppressing publication of the Running state. The summary now includes
both counts, without changing dispatch, authorization, or speech ownership.

The typed busy-to-running regression fails before the change
(`20261209T165440025603Z-48874.json`) and passes after it
(`20261209T165927889513Z-49158.json`, focused `--ready-transition` check).
The full intelligence harness fails at an older active-voice-request replacement
case on both candidate and unchanged HEAD. Baseline evidence:
`20261209T165850784134Z-49096.json`. That existing failure is not waived or
reported as a passing suite.

## GUI correction attempts

1. Added explicit input/ID guidance. Framing passed; actual generated callbacks
   failed due to duplicate display/button ID 3 and omitted input. Evidence:
   `20261209T165927889513Z-49158.json`, `20261209T170200656877Z-49336.json`.
2. Removed the counter example. Helpers were retained, but output invented
   editable-display events and unsupported keyword parameters. Behavioral replay
   failed: `20261209T170231040086Z-49360.json`.
3. Numeric-entry example initially exceeded the bounded prompt. No source was
   truncated or submitted: `20261209T170620634149Z-49469.json`.
   Duplicated guidance was shortened for the next measured attempt.

4. Compact numeric-entry example: digit input worked, but operation buttons
   were omitted. Behavioral replay failed:
   `20261209T170704520443Z-49521.json`.
5. Explicit operation/control obligations: buttons were added outside the window;
   the calculation function was omitted and operands were not retained correctly.
   Behavioral replay failed: `20261209T171034262004Z-49602.json`.
6. Final complete-program guidance: generated source failed at startup with
   `NameError` because `ui` was not imported. The retained artifact also contains
   incorrect button-to-operand/operator mappings. Behavioral replay failed:
   `20261209T171410392507Z-49782.json`.

At the end of that earlier cycle, experimental generation-prompt edits and the
unused numeric-entry example were removed. The production prompt was unchanged. Only the verified
ready/running-summary fix is retained (`d1b91f7b`, pushed to mainline).
The replay harness now uses the exact reported request and retains behavioral
checks for generated control bounds/IDs, numeric input, arithmetic, decimals and
error recovery. These are host handler checks, not installed rendering evidence.

No new ARM ISO was built: the requested app-update gate remains unmet. The
existing ISO does not contain the new status-summary fix. The user's VM remains
powered off/aborted, with its disk untouched. No direct-audio changes were made.

The next investigation should address generated-code correctness and validation;
more successful source saves or prompt-only changes do not establish acceptance.

Final retained-code verification: `20261209T171805371448Z-49864.json` passed
both the busy-to-running state regression and the source-intent ingress, protocol,
exact-request, broker and context-ticket contracts after prompt experiments were
removed. This does not change the failed generated-application acceptance above.


## December 9 continued investigation

The user explicitly overrode the six-correction limit. An independent local
llama.cpp diagnostic used the same GGUF, complete chat prompt, greedy decoding
and float32 KV cache. All 1,137 prompt token IDs matched the native tokenizer;
the generated program AST also matched, including its missing SDK import.
This identifies a reproducible generation-quality defect for this request,
not evidence of native math/tokenization corruption. The reference executable
is diagnostic-only and is not an InfinityOS dependency.

- Reference source revision: `5e01c729d7460409158a8b3c7e97c2056106d4de`.
- Comparison manifest: `20261209T174931857468Z-52724.json`.
- Numeric/AST evidence: `builds/validation/qwen-reference-comparison.json`,
  `qwen-reference-tokens.json`, and `qwen-reference-compare.log`.
- New native SDK signature lint catches unsupported calls and bad arity/keywords
  before source-update publication. It executes no candidate code and does not
  claim functional correctness. Focused cases passed:
  `20261209T175832112675Z-53055.json`.

The exact-prompt generation and installed validation below supersede that earlier open state.


## Native numeric utility composition

`infinity.numeric_form(title, fields, actions)` now reuses the existing native
UIKit controls for 1-4 numeric operands and 1-8 caller-owned computations. It
provides bounded digit/decimal/sign editing, operand selection, Clear, Equals,
error recovery and the existing pointer/authorized-AI event loop. It does not
implement calculator arithmetic: the generated program retains and calls its
own domain functions. The kit composition is documented in
`assets/ui-design-kit/default/native-numeric-form.md`.

The terminal-to-GUI update guide uses this API for an existing numerical utility
rather than asking the model to reconstruct controls and event wiring. Other
application updates retain the low-level SDK path. Unsupported low-level SDK
calls receive source-located validation diagnostics; lint is not runtime proof.

- `20261209T180834239829Z-53409.json`: actual native Qwen generated a complete
  revised program in 65.27 seconds on the host runner. The generated code passed
  real callback tests for digit entry, +, -, *, /, decimals, clear and recovery.
  The shared SDK separately passed unary/binary callable dispatch, bounds,
  invalid input definitions, pointer/AI event handling and repeat calculations.
- `20261209T181030502620Z-53467.json`: editor transaction checks, SDK/validator
  checks and immutable installed ARM kernel build passed. Direct audio native
  object matched the preserved baseline. No new audio behavior is claimed.
- Installed reproduction is running against this kernel under
  `builds/validation/coder-installed/form09/`; no installed acceptance is claimed
  until actual generated GUI interactions pass.


## Installed update and SDK boundary correction

`20261209T181358836229Z-54400.json` created and ran the terminal calculator,
then submitted the exact reported update. The same source object advanced from
version 2 to 3; all update tasks completed. The original process remained alive
while isolated validation ran and reclaimed its allocation. Update admission took
13.506 seconds, the first draft appeared at 107.647 seconds, and source publication
completed at 141.356 seconds (prior reproduction: 269.125 seconds). This is one
comparison for this request, not a general throughput claim.

The generated source was not hand-edited. Its four registered callbacks retained
the actual calculation functions. Launch exposed a native SDK caption-boundary
failure. The C adapter requires a NUL terminator within its 32-byte label buffer,
so captions now use at most 31 UTF-8 bytes; titles similarly allow 47 bytes.
The host publication adapter now enforces this real boundary and checks UTF-8
truncation. Saved-code relaunch uses the same private disk, patched only with the
corrected immutable kernel. Generation and relaunch are separate evidence layers.

The first saved-launch attempt queried the catalog before opening Console and
failed before app launch; the test setup now initializes it through the normal
Console path. The next run exposed the terminator boundary above. Both failed
runs and their screenshots remain preserved; neither is counted as acceptance.


## Long-lived generated application supervision

The installed trace showed successful real button results (12, 6 and 42) followed
by a stopped process with all pages reclaimed and no Python exception. Read-only
extraction of its native `/Logs` journal identified `Budget`: the interpreter
inherited the compiler's one-million cumulative syscall/slice budget. Idle event
polling consumed this lifetime cap, so a working GUI disappeared during normal use.

`Process::for_task` now distinguishes explicitly long-lived tasks (the existing
`u64::MAX` deadline) from bounded compilation/validation jobs. Long-lived tasks
retain per-visit hardware preemption, memory limits, owner/session authorization,
monitor cancellation and cleanup; finite jobs retain the prior lifetime cap and
deadline. A focused behavioral regression runs beyond the former cap, verifies
continued execution and explicit cancellation, and verifies finite jobs still
exhaust their budget. No audio scheduling or speech worker changes are included.

The pointer test now focuses the existing app rather than reopening Console,
records each event and actual numerical result, and retains the native process
state when an interaction fails. Earlier pointer failures are not counted as
acceptance; the corrected installed lifetime check remains pending.


## Retained-pixel correction

The installed calculator's arithmetic callbacks passed on the lifetime-fixed
kernel (`20261209T185002006457Z-57507.json`), including decimal values and recovery
after division by zero. That run failed only at the final diagnostic counter
reader, which incorrectly treated a monotonic process record as a seqlock. Its
passing arithmetic records are retained separately and are not discarded or
reported as a whole-run pass.

Manual screenshot review then found the displayed number stayed at its initial
value despite the typed UIKit state changing. The desktop content hash omitted
the native presentation revision, allowing retained application pixels to hide
new values. The hash now includes the native revision and active state. A final
installed check compares stable display-region pixels before/after real 7+5
button input, then verifies the process remains runnable beyond one million
visits and releases all pages on cancellation. This check does not regenerate
source or repeat the already passing arithmetic suite.


## Final installed acceptance

- Supervisor regression and immutable ARM build passed:
  `20261209T184707668368Z-57187.json`.
- Final repaint-fixed immutable ARM build passed:
  `20261209T185545526669Z-57687.json`.
- Final installed runtime check passed:
  `20261209T185832795536Z-58054.json`.
- Disk-only boot authenticated normally; no installer media attached. The saved
  generated source was reused unchanged, not regenerated or patched by the test.
- Stable display pixels changed from 0 to 12 after real 7,+,5,= clicks (331 changed
  pixels within the result display). The full native screenshot was reviewed.
- The process remained runnable after 1,004,897 native visits, beyond the previous
  one-million cap. Ctrl+C produced Cancelled, detached interaction authority, and
  restored available pages from 33,723 to the original 65,536.
- Arithmetic and decimal/error-recovery evidence from the same SDK and lifetime
  fix is retained at `form09/launch-before-progress/result.json`; the final
  repaint check references it rather than rerunning passing cases.
- Final structured result: `builds/validation/coder-installed/form09/launch-fix/result.json`.
  Reviewed render: `launch-fix/node-1/calculator-after-pixel-update.png`.

Scope/limits: this proves the reported terminal-calculator-to-UI update, not all
possible model-generated applications. Updates preserve a running program's state;
explicit restart/launch runs the saved revision. No audio, VirtualBox runtime,
x86 installed acceptance or universal 95% visual-fidelity claim is made. The
small restored Console viewport clips the optional bottom hint; the result and
all tested input/action controls are visible. This pre-existing viewport sizing
constraint remains a separate layout issue. The user's VM remains powered off
and its installed disk was not updated by these private tests.


## ARM delivery

- Implementation commit: `75ed4d99` (mainline, pushed and fast-forward pull current).
- Command: `./build-kit incremental --build-only --target aarch64`.
- Passed manifest: `builds/manifests/20261209T190245245757Z-58383.json`.
- Source revision: `75ed4d997a9bb07103f5c15ef30c94a7ce3a588b`.
- Published ISO: `/opt/codebase/infinity.os/builds/InfinityOS-aarch64.iso`.
- Size: 30,300,063,744 bytes (28.22 GiB).
- Publication time: 2026-12-09T19:13:00.367082+00:00.
- ARM only; no release suite, x86 packaging or ISO release checksums. No new
  VirtualBox installation or automatic VM restart was performed.
- The old canonical ISO and completed disposable guest disk were removed for
  packaging space after installed acceptance. Reports, generated source exports,
  screenshots and current final kernel evidence remain; the user's VM disk and
  the preserved baseline are untouched. Removal receipts are under
  `builds/validation/app-update-dec09-{retired-captures,packaging-space}.json`.
