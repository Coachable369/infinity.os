# Contextual updates to an open application

The reported request, `update the app. Add simple sign, cosine calculations.`,
was admitted as a source update but resolved `app` as a filename search. The
already-open Python calculator was skipped before code generation began.

Natural follow-up requests now pass through the AI intent engine with the
current owned editor document and conversation as context. The model decides
whether the user wants to change that application; it does not need an exact
command phrase. A bounded model decision selects one of three outcomes: update the current
source, answer or clarify, or use general OS tools. This prevents
code advice and unrelated window actions from replacing an actual update request.
The update action carries no path, code or rewritten instruction. Native code preserves the original request and
binds it to the authenticated user, session, source object, saved version and
editor revision captured before inference.

The dispatcher rechecks that context immediately before generation. Changing
the document, selection, session or saved version invalidates the pending
update. The action is single-use, cancellation clears it, and restored plans
cannot regain authority from their text alone. Unsaved work is preserved; publishing
requires the unchanged saved source binding. Explicit filenames and paths retain native
resolution, ownership and ambiguity checks. Generic source references also
resolve correctly on that native path.

The resulting update uses the shared source-generation, validation and atomic
persistence workflow. It preserves the original request rather than constructing
a synthetic command, and does not implicitly launch the updated application.
A rejected follow-up replaces stale panel request metadata, so an old successful
creation plan is no longer displayed as the new request's result.

No calculator-specific routing, production source template, transcript substitution,
speech pipeline change or weaker execution authorization was introduced.

## Behavioral evidence

The editor and source suite passed through `./build-kit run make
editor-assistant-test`, manifest
`builds/manifests/20261203T192513470435Z-35669.json`.

The production resolver is exercised with native identity sessions, object
storage and editor documents. Coverage includes generic and named references,
dirty buffers and undo, explicit unrelated paths, ambiguous targets, ownership,
inactive sessions, stale saved versions and a concurrent write during a pinned
read. Panel cases cover contextual generation, continuation, repair, atomic
apply, save binding, cancellation and replacement of stale request state.

The deterministic AI-runtime contract passed with manifest
`builds/manifests/20261203T202759802712Z-40102.json`. It exercises ingress,
strict protocol decoding, typed planning, the execution broker and one-shot
receipt delivery. It rejects invented paths, additional commands, wrong
origins, owner/session changes and restored source plans without their native
context. The original request survives unchanged, and update plans have no
implicit launch task. The classifier grammar admits all three outcomes, rejects additional bytes,
and applies only to the intent turn. The answer path irrevocably retires both
source-edit and general-action authority. General OS actions resume the normal
resident tool flow, with full discovery only when requested. Attached-editor requests
preserve their original application provenance through this fallback.

The resident model selected the typed current-source update for all three requests:

- `update the app. Add simple sign, cosine calculations.`
- `Could you give this calculator sine and cosine buttons?`
- `Please extend the app I have open with basic trigonometry.`

Manifest `builds/manifests/20261203T201901104827Z-38926.json` records these
actual-model cases (17.6–18.0 seconds each). The original request, owned source
and no-launch plan were verified through the broker. A question about how
sine/cosine would work produced an answer without action
(`20261203T204336738228Z-41071.json`). A request naming another app was refused
by the native target fence; a browser request selected the general browser tool
without a source receipt (`20261203T201735203355Z-38786.json`). This proves routing,
not a browser launch. Wrong-target rejection now explicitly asks the user to
open that application's source.

## Running Python application acceptance

Review of the screenshot's running-app state exposed a second failure:
`console_python::start_snapshot` reserves the single foreground Python job,
so validating an update fails while that job is still alive. Stopping the app
before the test concealed this condition.

Updates now use an isolated compile-only native task with private filesystem
state while the foreground Python job remains alive. Validation checks the
staged candidate without executing it. Publication rechecks the initiating
user, session, source object/version, editor revision, request and goal, then
uses the existing atomic source transaction. The original application keeps
its process, window and state until the user explicitly restarts it. Cancellation
and stale authority reclaim the validator without replacing the foreground job.

The ARM native two-process probe passed with manifest
`builds/manifests/20261203T203509026285Z-40797.json`. Successful validation, syntax
failure and cancellation each left the original Python process producing
binary heartbeats. A candidate containing an exit sentinel was validated but
never executed. Validator resident memory returned to zero in every case;
write, GUI, network, child-process and camera services were denied. Evidence:
`builds/validation/native-python/aarch64/python-concurrent-validation.json`.

The final implementation compiled for ARM in
`builds/manifests/20261203T203209716007Z-40438.json`.

## Installed calculator update

The first installed attempt stopped before exercising the update: its model-created
starter calculator was a console program with a runtime `UnboundLocalError`.
That failed evidence is preserved in `builds/validation/python-followup-dec03a/`;
AI creation is not accepted by this result.

The follow-up isolates the reported update using a working four-function UIKit
fixture (`tools/test-fixtures/native-applications/calculator_start.py`), typed,
saved and run through the actual native editor. It contains no trigonometry.
The real model must add sine/cosine while that application remains running.
Acceptance requires the same saved source object, a newer version, retained
parent identity and working arithmetic during validation, followed by an explicit
launch of the saved revision and six independent numeric sine/cosine checks.
The harness labels setup as a fixture and does not claim AI creation.

Installed acceptance remains **open**. The first fixture run auto-locked before
saving (`20261203T205629561942Z-41613.json`). The harness now uses existing
pointer-only attendance and checks authentication around every key; its
behavioral guard tests passed (`20261203T211324514080Z-42411.json`). The corrected
run remained authenticated but failed exact source integrity: 357 entered bytes
instead of 2,530 (`20261203T211359098287Z-42444.json`, evidence in
`builds/validation/python-followup-dec03c/`). It stopped before Save As, Run or
the AI update. No fixture mismatch was accepted or replaced through guest memory.
No native input or presence policy was changed to conceal these failures.

Consequently the passing evidence establishes semantic routing, native ownership
and publication contracts, and independent concurrent Python validation. It does
**not** establish an installed end-to-end sine/cosine update, mathematical correctness
of a generated revision, or successful model creation of the starter app. The
ARM ISO handoff packages the implementation; it does not update the user's VM
or close this installed acceptance gap. x86_64 execution and release verification
are outside the requested ARM-only, build-only handoff.
