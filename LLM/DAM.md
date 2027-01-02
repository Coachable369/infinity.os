# Ariaes • Distributed Associative Memory and Cognitive Pathway Pretraining

**Release status, 31 December 2026.** The [guarded local reader 0.12.0](RELEASES.md)
is promoted for supported structured requests above native Ariaes Core 0.11.0.
The unrestricted router failed the historical replay. Neither experiment
qualified as a native checkpoint replacement. The reader does not enroll
users, run in the background or change InfinityOS chat, audio or installation media.

## Using the reader

From the repository root with the existing ACF weights and local CPU worker:

```sh
./LLM/ariaes --adaptive --inspect --problem '{"domain":"math","cues":["scale","difference"],"examples":[[[2,4],[3,7]],[[5,6],[9,11]]],"query":[8,9]}'
./LLM/ariaes --adaptive --inspect 'It rained. Which is the more likely effect? A) The road was wet. B) The road got drier. Answer A or B.'
```

The first example returns [15, 17] from double followed by subtract. The
terminal prints branch scores and the accepted program separately from JSON.
Choices are zero-based. A null value indicates abstention. The command has no
profile secret or write grant. It loads a fixed training-only profile. In a
trusted host, use the following interfaces for a separate personal profile.

* Open one `dam.Store(root, principal, profile_key, rights)` per authenticated
  session in a private directory (0700). Default access is read-only. Explicit
  grants enable learning, rollback, sharing and importing. Keep separate random
  secrets of at least 32 bytes for storage, each verifier and each sharing pair.
  Bind keys to stable principal IDs. A different secret selects a different namespace.
* Construct `guarded.Guarded(store)`. Use `activate(goal, context)` for graph
  traversal, `reason(problem)` for typed synthesis and `batch(prompts)` for
  choices. Graph expansion retrieves signed decisions automatically. Explicit
  recall stays with the original proof engine. The guarded search never replaces
  a supported result. It retries exhausted programs within the residual budget.
  It only attempts to fill causal abstentions when the projections agree.
  The raw `adaptive.Adaptive` route remains available for research comparisons.
* Use `adaptive.proposed` or `dam_learning.observation` to propose outcomes.
  A trusted verifier checks each outcome independently, assigns a fresh evidence
  ID and signs the batch via `attest(key, principal, revision, events)`. The host
  must authenticate sources and prevent reissuance of old evidence. A signature
  authenticates the assertion. It cannot establish that the source was correct.
  Give `Learner(store, verifier_keys, guard)` a regression callback that evaluates
  the proposed profile against protected tasks. Only an explicit True commits.
  Call `learn(revision, events, proof)` with 1–256 decisions. Test fixtures use
  synthetic grants and structural checks, with the full cognitive replay separate.
* After learning or `rollback(current, retained)`, refresh `reader.index = Index(store)`
  from `dam_route` or reopen the reader. Stale views fail closed. Inspect
  `adaptive.inspect(reader.last)` after a program or causal retry, graph
  `answer.stats['memories']` after exploration and
  `adaptive_cli.inspect_evolution(store, junction, earlier_revision)` for
  changes in local support. Close both reader and store on sign-out.
* For selective sharing, call `export(evidence_ids, recipient, recipient_revision, pair_key)`
  and `receive(blob, sender, pair_key)` on the respective learners. Transfer
  only by a separately authorized private channel. Packages are authenticated,
  unencrypted, limited to 64 selected records and 128 KiB. Only local verified
  successes qualify. Episodes, conflicts, stale imports and transitive exports
  are excluded. Imports start with one discounted vote. Exchange v2 requires
  both hosts to trust the same independent verification authority. Only that
  authority may hold the verified evidence secret. Pair credentials alone
  cannot authorize an outcome. Both tags cover identities, revision, model
  pair and all transferred fields. Older packages must be re-verified.
  Imported votes cannot override a local decision on the same pathway.

External evidence and user corrections remain separate, inspectable records
with no routing credit until independently verified under a fresh evidence ID.
Journal v2 binds a set of consumed evidence IDs to each generation. Replaying
an ID after consolidation, restart or rollback fails. At 65,536 receipts the
profile refuses further learning or imports. A rollback keeps all receipts.
Older authenticated journals can be inspected, but cannot supply active
routing votes, be extended or be shared without independent re-verification.
Keep an archive and enroll a new profile for verified outcomes.

For semantic records only, retrieval uses the existing local lexical dictionary.
Exact same-domain bindings take precedence. A single direct substitution must
preserve word order and adjacent context, with explicit opposite and negation
checks. This is lexical evidence only. It does not establish causal equivalence.
The search is limited to 256 term lookups per request. Other memory types
continue to use the existing sketch search.

SQLite holds up to four authenticated generations per profile, 2,048 rows and
3 MiB of records plus up to 1 MiB of receipts per generation, with a shared 32,768-page ceiling. Files use mode 0600.
The trusted host owns authorization and confidentiality. An administrator who
can read the database can see plaintext data. Deleting or restoring an entire
database cannot be detected without an external version counter. The host
must isolate database access and track evidence freshness across restores.
No personal profile data, private journals or key material enter the repository.

## What was learned

Each junction stores a signed-byte sketch of 128 features derived from concepts
and directed pairs. These are hashed features, separate from the frozen neural
representations. There are at most eight relevant votes per junction. Only
procedural, analogical and causal memories transfer across domains, at reduced
weight. Negative evidence lowers credit. Conflicting semantic values are
quarantined. Consolidation runs every 256 observations and on capacity pressure.
Established skills are protected. A full protected store rejects new entries.

The [procedural prior](bench/results/dam/cpp-0.1.0.json) learned 2,423 transitions
from 1,920 episodes with verified programs and counterexamples. The 12 source
families model deduction, induction, math, spatial operations, physical and causal
relations, analogy, transfer, hypothesis generation, design, diagnosis and
verification using small integer programs. They test limited operations.
They do not establish broad scientific reasoning or artistic creativity.
The [causal prior](bench/results/dam/causal-0.1.0.json) learned direction-specific
weights over four local evidence channels from 2,048 e-CARE training examples.
Both priors are digest-bound to the original model and specialist bank. Neither
the 512 specialists nor the transformer received weight updates.

## Locked experiment

Two separate streams supplied up to 10,000 verified training cases each.
A case can produce multiple decision records. Outcomes for evaluation inputs
never enter the profiles. All arms use the same examples and budgets. For
language, the control is ACF with its action reader. For programs, the native
reader has no such input format, so the control is the same interpreter and
search without learned preferences. Each cell lists control / DAM / CPP / both.

| Experiences | e-CARE, 192 | Structured rules, 312 | Unfamiliar designs, 64 |
|---:|---:|---:|---:|
| 0 | 110 / 110 / 122 / 122 | 148 / 148 / 266 / 266 | 27 / 27 / 18 / 18 |
| 10 | 110 / 110 / 122 / 114 | 148 / 155 / 266 / 268 | 27 / 27 / 18 / 19 |
| 100 | 110 / 110 / 122 / 110 | 148 / 223 / 266 / 283 | 27 / 24 / 18 / 14 |
| 1,000 | 110 / 114 / 122 / 125 | 148 / 282 / 266 / 288 | 27 / 26 / 18 / 19 |
| 10,000 | 110 / 115 / 122 / 125 | 148 / 292 / 266 / 288 | 27 / 25 / 18 / 17 |

* On the balanced unseen language panel, local Hermes scored 140/192. The
  combined route gained 36 and lost 21 against ACF (two-sided paired p=0.063).
  Against Hermes it gained 28 and lost 43 (p=0.096). Neither establishes superiority.
  Cause/effect counts went from 60/50 to 65/60 out of 96 each.
* The 312 structured rows are 13 rules with 24 varied inputs each. Eleven
  families reached 24/24 combined, diagnosis 21/24, and a withheld composition
  fell from 7 to 3. At the family level, combined beat fixed on nine, lost on
  one and tied on three (p=0.0215). Versus CPP it won four and tied nine
  (p=0.125). These are exploratory paired sign tests without multiplicity
  adjustment. Trained cue groups and repeated structures limit generalization.
* Each new design required generating a program from three examples and
  satisfying eight further probes. Exact three-operation source groups were
  excluded. Different programs that solve the same task receive credit. These
  designs share probe inputs and an interpreter, so they are correlated.
* All 32 original bindings were recovered at every checkpoint after reopening
  the store and adding up to 10,000 unrelated outcomes at the same junction.
  An isolated profile recovered zero. This tests association retention only.

### Resource use at 10,000

Resident decision medians in milliseconds and correct answers per process CPU
second exclude loading, training and reference generation. The language timing
path was checked against full batch decisions. Hermes was run separately on
identical prompts, so no comparative throughput claim follows.

| Arm | Language ms | Correct/CPU s | Programs ms | Correct/CPU s |
|---|---:|---:|---:|---:|
| Control | 0.744 | 761 | 1.088 | 472 |
| DAM | 1.037 | 571 | 2.348 | 439 |
| CPP | 0.848 | 748 | 1.166 | 798 |
| Combined | 1.014 | 639 | 2.461 | 414 |

The study peaked at 835,076,096 bytes parent RSS and 356,581,376 maximum
child RSS, measured separately on macOS. Causal learning took 12.72 process
CPU seconds for 39,934 observations, retaining 128 records in 376,832 bytes.
Program learning took 2.57 seconds for 23,403 observations, retaining 359 in
1,064,960 bytes. No reliable energy measurements were available.

## Regression decision and follow-up

Unrestricted causal replacement dropped historical e-CARE from 128 to 116/192
and the mixed panel from 227 to 218/312. **Rejected.** The guarded reader
restored 128 and 227, retained 472/768 on action problems and passed all four
historical forms. Its new e-CARE score was unchanged at 110/192. The experimental
index remained 135.63. This is not a validated human IQ measurement.

The follow-up used common ceilings of 384 activations, 1 MiB of search accounting,
100 ms CPU and 250 ms wall time. Width-five guarded recovery solved 292/312
rules versus 148 fixed and 214 with a wider fixed beam. It solved 30/64 replay
designs versus 27 and 35. On 128 further sealed combinations it scored 60
versus 55 and 69. Relative to width five it gained five without losses
(p=0.0625), but lost 12 and gained only three against width eleven (p=0.0352).
Throughput was 191, 380 and 237 correct/CPU second respectively. Wider fixed
search remains a stronger alternative on unfamiliar designs. The original
scope of general transfer and overall efficiency gains remains unproven.

## Reproduction

Requires intact local weights, reference runs, native CPU workers and the ACF
datasets described in [ACF.md](ACF.md). The frozen [panel](bench/results/dam/panel.json)
and [follow-up lock](bench/results/dam/guard-lock.json) identify the specific
experiment. Running dam_panel.py generates another panel, with a new identity.
The two fitting scripts write to local run directories. They cannot replace the
pinned priors. Use these commands from the repository root.

```sh
./build-kit run python3 -Bu -m unittest discover -s LLM -p 'test*.py'
./build-kit run python3 -Bu LLM/bench/fit_pathways.py
./build-kit run python3 -Bu LLM/bench/fit_causal_paths.py
./build-kit run python3 -Bu LLM/bench/dam_study.py
./build-kit run python3 -Bu LLM/bench/dam_retention.py
./build-kit run python3 -Bu LLM/bench/dam_guard.py
./build-kit run python3 -Bu LLM/bench/dam_replay.py --guarded
./build-kit run python3 -Bu LLM/bench/dam_verify.py
```

The final command audits the recorded runs. Omitting --guarded on dam_replay.py
reproduces the rejected experiment and should exit nonzero. See the
[learning curves](bench/results/dam/study.json), [retention](bench/results/dam/retention.json),
[failed replay](bench/results/dam/failed-replay.json), [guarded replay](bench/results/dam/guarded-replay.json),
[reserve test](bench/results/dam/guard.json) and [audit](bench/results/dam/audit.json).
