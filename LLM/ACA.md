# Adaptive cognitive arbitration

This is an opt-in CPU research profile for the Ariaes host reader. The promoted reader and its registry are unchanged. Run from the checkout with the pinned Ariaes research assets available.

```sh
./build-kit run LLM/ariaes --aca --inspect "Ira is above Pam. Pam is above Sal. Is Sal above Ira?"
./build-kit run LLM/ariaes --aca --conversation --json
./build-kit run LLM/ariaes --aca --choice "Ira is above Pam. Is Pam above Ira? A) Yes B) No Answer A or B."
```

Inspection prints the ranking to stderr and emits a JSON decision on stdout. The marker identifies the selected graph. The probability estimates graph fidelity on development examples. Check proof, uncertainty, fallback, final margin and validation together. The estimate can be badly overconfident outside those examples. Keep traces private since they include entities and evidence. Use `/reset` between conversations. Use `--ali` in place of `--aca` for the previous reader. Use `--aca --legacy` for the NSG comparison. The typed procedure endpoint retains its existing example verifier.

## Runtime contract

* The inherited batch reader commits first. A nonzero margin is final. Only unresolved numeric and yes/no choices have a supported semantic response contract. Every fast return records a reason. Abstention is a zero margin. Conversation uses a scoped discourse state.
* A maximum of five graphs compete before native review. Simple questions can stop at agreement. Contradictions, missing evidence and unresolved references can block alternatives. The voter combines learned feature scores, an isotonic calibration table, signed routing credit and a deterministic work estimate. Specialist review runs on the winner. Its output is advisory for relational choices.
* Branch rank caches expire on return. Reopen the reader after learning, import, consolidation or rollback. Never share a mutable reader across concurrent sessions. Use a fresh reader for each owner.
* The read-only client accepts `--profile PRIVATE_DIRECTORY USER --key-fd FD` for an authorized store and `--domain DOMAIN` for its language context. Do not pass keys as command arguments. The verifier lives outside inference. It can use `aca_memory.feedback` to propose a typed event and `dam_learning.Learner.learn` with the owner's current revision, an independent verifier attestation and a regression veto. Select explicit verified evidence IDs with `Learner.export` and import with `Learner.receive`. Sender, recipient, revision, model compatibility, authority and transport checks apply. The routing junction is scoped to this policy family. The reader ignores other junctions. No automatic registration or write access is granted by the inspector.
* The fit artifact lives in the private, hash-checked research run referenced by `aca_reader.FIT`. Rebuilding requires the original development resources. A new fit is a separate candidate and must be validated and pinned independently. Never repoint a production registry entry.

## Reproduction

Each benchmark writes to its own private build ID. Run each script with `./build-kit run python3 -Bu LLM/bench/SCRIPT`. Protected inputs and original lock directories must already exist. The baseline lock, development fit and live profile are separate. Use `qa20_base.py` for the reference, `qa20_eval.py REFERENCE_SUFFIX` for the frozen panel, and `qa20_audit.py EVALUATION_SUFFIX` for saved graph calibration and paired prior-panel comparisons. `qa20_ceiling.py` is a post hoc diagnostic with additional branch work. Its oracle never participates in runtime. `qa20_regression.py` requires identical historical decisions and checks the performance envelope. `qa20_cli.py` exercises concurrent profile isolation. Timing can vary under host contention. Research results and raw traces stay outside version control.
