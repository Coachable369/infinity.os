# Qwen prefill and follow-up editing — 2026-12-08

## Status

Partial acceptance. Prompt processing improved; source-update routing remains unresolved. The reported terminal-calculator-to-GUI workflow is **not accepted**: Qwen still produces incorrect application logic. Six unsuccessful correction cycles reached the repository limit; no further speculative prompt changes are included. ARM delivery contains the bounded improvements below, not a claim that generated GUI applications are now reliable.

## Changes

- Qwen-only four-token causal prefill reuses cached weight tiles and activation quantization. Extra scratch belongs only to Qwen. The final prompt token and normal decoding retain their existing path. Progress counts committed KV positions; interruption discards incomplete batches. Existing speech worker reservations are unchanged.
- New-program prompts omit the duplicate native workflow plan and shorten terminal C guidance while preserving API and arithmetic requirements.
- The experimental Hermes routing prompt was removed after it misclassified an image-button source edit as image generation. Existing routing and owner/session/source-bound dispatch remain unchanged.
- Python context recognizes the full phrase “user interface.” Updates reuse the existing native UIKit example and use the same single Python code-block framing as initial creation. Unchanged responses enter bounded repair instead of being saved as successful updates. Domain-specific prompt experiments that did not produce a working calculator were removed.
- Regression harnesses cover completed-goal reuse, source authority, context selection, atomic prompt insertion, no-op rejection, live editor delivery, cancellation, and a running terminal app's isolated validator. The dock input fixture reflects the existing 20% enlargement; exact source paths avoid intentionally ambiguous same-name app registrations.

## Actual evidence

- Native Qwen, identical 89-token prefix, six workers: sequential **5.346 s**, batch **4.071 s**, cancellation replay **4.062 s**. Same next token; sampled final-logit maximum error **0**. About **24% less prefill time** in this controlled engine check. Manifest `builds/manifests/20261208T184309009788Z-19906.json`.
- Installed ARM calculator benchmark: **538 prompt tokens**, previously 748; first token **61.203–61.426 s**; decode **6.46 tokens/s** over 60 seconds. Live editor delivery and user-edit cancellation passed. Evidence `builds/validation/coder-installed/prefill08/benchmark-1796755759542767000/evidence.json`. The prior installed record was approximately 74 s and 7.35 tokens/s, under different host load. This does not establish a decode improvement. Initial latency remains substantial.
- Experimental, reverted routing: actual Hermes screenshot request initially produced conversational instructions rather than an update. After correction it produced an authorized `SourceUpdateCurrent` receipt in **7.215 s**. Manifest `builds/manifests/20261208T184108642379Z-19791.json`.
- Completed-app lifecycle/source-authority contracts passed: `builds/manifests/20261208T184405156342Z-20077.json`. Editor/context/no-op contracts passed: `builds/manifests/20261208T190503072123Z-21097.json`.
- With the subsequently reverted routing prompt, actual-model paraphrases, questions, negation, wrong-app requests and ordinary Browser dispatch passed their native operation-receipt assertions: `builds/manifests/20261208T190530339887Z-21137.json`. Reply wording is not the oracle.
- The private installed run admitted the follow-up while the original Python process remained alive. It exposed unchanged output, then malformed framing after GUI guidance was supplied. The latter was rejected before saving; the original document and process remained intact. Installed failure evidence: `builds/validation/coder-installed/prefill08/ui-fixed/`; manifest `builds/manifests/20261208T191031746426Z-21192.json`.
- Native replay retained exact model output. Single-code-block framing subsequently passed, but generated candidates omitted called helpers, blocked on terminal input, reused IDs, or mishandled operands. The final failed-quality candidate is `builds/validation/coder-update-complete-dec08/candidate.py` (framing-only manifest `builds/manifests/20261208T193502426960Z-21868.json`). A framing pass is **not** functional acceptance. No successful installed GUI arithmetic test is claimed.

- Final editor contracts passed, but the shared classifier regression case 4 (add an image button to this app) failed: `builds/manifests/20261208T194013005737Z-21981.json`. The routing prompt was reverted rather than shipping that regression. Earlier routing passes do not describe the delivered source.

## Remaining blockers

The screenshot request can still fail routing. Reliable GUI source updates require code-quality/behavioral validation beyond syntax and source framing. The observed calculator references undefined helpers/operands and maps button input incorrectly. Prompt-only correction did not resolve this. The final generic update prompt has focused contract coverage, but no successful installed end-to-end GUI result. Initial processing is still roughly a minute in the measured installed C case; normal token decoding was not accelerated by this change.

No GPU backend, x86 runtime acceptance, full release validation, audio regression test, or tenfold performance gain is claimed. Private tests used a disk-only authenticated ARM clone; they did not update the user's VirtualBox installation. Image inference and frozen speech assets were not changed. Reports and screenshots were retained when superseded private compiler products were reclaimed.

## ARM delivery

Published `/opt/codebase/infinity.os/builds/InfinityOS-aarch64.iso`, **30,300,063,744 bytes (28.22 GiB)**, written 2026-12-08 14:11:45 America/Chicago. Build manifest `builds/manifests/20261208T200148037794Z-28381.json` passed; source commit `b1bef4ad`. Command: `./build-kit incremental --build-only --target aarch64`. Release tests and ISO checksums were skipped; no x86 ISO was built.

Three earlier packaging attempts stopped on disk-space guards and preserved the old ISO. Superseded validation compiler binaries and this task's stopped disposable disk were reclaimed; reports, screenshots, source exports, baseline fixtures and the user's VM were preserved. Reclamation receipts are under `builds/validation/desktop-repaint-dec06/reclaimed-dec08-*.json` and the private coding test folder. The final successful run published the current ISO; no earlier failed manifest is presented as success.

The user VM `infinityos-4` was resumed from its saved state after packaging; `VBoxManage` reported `VMState="running"` at 2026-12-08 14:12:47 America/Chicago. Its installed system was not upgraded or re-provisioned.
