# Coding performance and repair checkpoint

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
