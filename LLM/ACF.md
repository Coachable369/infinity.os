# Adaptive Cognitive Fabric · research protocol 1

## Integration map before implementation

Inspected at eb4625a3. The registry selects 0.11.0. The experimental reader
from 0.12 is external and cannot publish. Neither is a new training target.

* `src/ariaes.rs` owns three transformer layers, width 128 and 112 positions.
  `Model::step_with` exposes a normalized answer state after prefill. Its
  tokenizer can reject unfamiliar inputs. A failed encoding must stay visible.
* `src/specialist.rs` authenticates a paired bank and backbone. The selector
  compares 512 centroids and applies one Q4 128 → 3808 → 128 residual. The
  original adaptive confidence guard and text projection stay untouched.
  A feature-gated host probe can separately read a first answer state and
  apply a selected expert to a bounded intermediate state without changing KV.
* `Core::begin` already checks structured, perceptual, compositional and lexical
  paths before general decoding. The delayed memory probe clears state.
  Do not send retrieved text into the tokenizer as instructions.
* `verbal.py` exposes distinct 96 and 200 channel lexical planes. The CPU
  study uses the latter. Train mappings for distinct spaces, never infer
  equivalence from vector length. `experimental12.py` and `activation.py`
  provide independent frozen controls. No Hermes weights enter the fabric.
* `versions.py` gates publication. No fabric or profile API may register,
  overwrite, or promote a checkpoint. Preserve ordinary CLI and dialogue.
* Start with opt-in local development tooling. No kernel, installed system,
  UI surface or audio changes. Diagnostic traversal uses terminal text only.

## Sequence

1. Typed sparse links, quotas and counters.
2. Concept activation, real expert probes and bounded recurrence.
3. Separately fitted representation, analogy and event bridges.
4. Goal-anchored search, contradictory evidence, alternatives and stopping.
5. Explicitly authorized personal profiles with proposed updates and tests.
6. Contextual plasticity, retention, consolidation and safe portability.
7. Freeze everything before new evaluation. Compare on identical inputs.
   Keep negative results and record failures without editing the test keys.

## Research disposition · December 31, 2026

**Opt-in local research only.** The native registry still selects 0.11.0.
No specialist, audio, chat, or installer default changed. The scored reader
combines the experimental context reader with the fabric on explicit graph
requests and otherwise unsupported alternatives. It does not replace free-text
decoding. Enrollment into personal learning is a separate, authorized host API.

### Local operation

Use the existing Ariaes research environment, installed CPU Python dependencies
and local model files. Run from the project root. Compile the worker once
before invoking tests or running the diagnostic under the build lock.

```sh
./build-kit run cargo build --offline --release --manifest-path LLM/Cargo.toml --bin acf-probe --features acf-probe
./LLM/ariaes --acf 'momentum friction' --inspect
./LLM/ariaes --acf 'water' 'steam' 'sand' --kind effect
./LLM/ariaes --acf --task 'Links: a1>b1, b1>c1. Avoid: . From a1 which is reachable? A) c1 B) d1 Answer A or B.'
./LLM/ariaes --acf --reader 'It started raining. Which is the more likely effect? A) The ground got wet. B) The sky cleared. Answer A or B.'
```

The inspector shows activation paths, selected expert IDs, source, decisions,
support, bridge calls, stop reason and timing. Use n/p for next/previous, b
for the parent, m to compare strategies and q to leave. A JSON choice is
zero-based. Null means the available evidence was insufficient. The interactive
trace is for developers and may contain input-derived terms. It has no file,
shell, account or profile grant.

The standalone fabric requires the paired 0.11.0 artifacts, lexical tables
and the three checked-in bridge binaries. The combined reader also requires
the locally trained contextual head, events and credit files referenced by
`bench/results/context12`, plus the pinned joint assessment worker.
Hermes is used only by the benchmark. No model downloads occur in inference.

### Implementation and trust boundary

1. Sparse rows retain context, strength, confidence, cost, domain support,
   provenance and success counts. The initial graph has 3,969 edges and
   occupies 755,936 bytes as canonical JSON. No dense expert adjacency table.
2. Tokens activate learned co-occurrences and actual Q4 residuals. Suppress
   duplicates, cycles, weak signals, forbidden branches and stalled frontiers.
   A new supplied link may complete an analogy without making it a fact.
3. CPU ridge fits compare dense, truncated and sparse projections on internal
   development data. Rank 24 maps 128-channel expert states to lexical vectors.
   Ranks 8 and 48 map example and event relationships in the 200-channel space.
   Total 30,272 float32 coefficients, 121,088 bytes. Causal development cosine
   was only 0.028, below the dense 0.036. A factorized map saves arithmetic.
   `./build-kit run python3 -Bu LLM/fit_acf.py --only causal --version 0.1.1`
   writes a new run. It does not edit pins or replace accepted weights.
4. The goal stores intent, alternatives, constraints, unresolved questions,
   discoveries, competing hypotheses and contradictions. Alternatives compete
   within one bounded search. Confidence is relative separation. Explicit
   recall requires a verified chain. Results return a supplied alternative,
   related concepts or a clarification. No unrestricted tool execution.
5. A trusted local caller authenticates a principal, grants a subset of
   read/learn/revise/rollback/share/import, and supplies independent per-user
   journal and evidence keys, a private directory and a regression callback.
   Keep all grants, keys and verifier logic outside model access. Use one
   `fabric_session.Session` per identity. `ask` cannot enroll data. `propose`
   binds the last result to a revision. `confirm` checks a separate attestation.
   Explicit facts must go through independent verification via `Profile.learn`.
   Close the session on sign-out. The trusted host must manage keys and
   enforce access to any transferred file. MACs authenticate data, they do
   not encrypt it or defend against a compromised host or restored old disk.
6. Signed outcomes adjust edges independently of the model. Inference access
   counts and last use are session-local, separate from durable evidence ticks.
   Journal updates distinguish association, record and neural changes.
   Consolidation every 16 events or by explicit request decays stale paths
   and prunes repeated failures, including shortcuts. A maximum of 512 records,
   512 learned edges, 1,024 receipts, four retained states and 768 KiB per
   journal applies. Writes fail closed at quota. A stale revision, changed
   signature, replay, conflicting fact or failed regression prevents a commit.
   Export requires explicit references and recipient. Import requires a
   dedicated exchange key and compatible schema and bank. Re-sharing imported,
   contested or episodic records is denied. Profiles are local research files,
   separate from InfinityOS account storage.
7. Experiments below use the same per-request exploration ceilings of eight
   rounds, six live branches, four specialists, 16 projections, 48 activations,
   256 KiB of estimated scratch reservations, 100 ms CPU and 250 ms elapsed.
   These are cooperative bounds on search. They exclude resident models, the
   outer context reader, initialization and Python allocator overhead. Peak RSS
   of the mixed evaluation process was 753 MiB and largest child 340 MiB.
   The full arm averaged 2.44 experts, 3.20 projections and 4.15 rounds.
   Median and p95 search latencies were 1.42 and 1.81 ms. Combined execution
   measured 0.429 s for 312 batched decisions, excluding initialization, or
   302 correct per measured CPU second with child startup. CPU accounting
   includes child process time and timed parent work. Hermes uses a different
   batch implementation. No cross-runtime speedup or energy result is claimed.

The host may introduce new typed operators through the bounded context,
proposal and verification interfaces. Replace the explicit bank version and
capacity only after validating a new specialist manifest and retraining any
dependent projections. The current worker accepts exactly 512 specialists.
The optional `fabric_policy` study is offline and disabled in the reader.

## Locked comparisons

Count a tie, timeout or abstention as a miss. The first 312-item trial
([lock](bench/results/acf/lock.json), [results](bench/results/acf/evaluation.json),
commit 820f512c) rejected unconstrained blending. Physical accuracy fell from
56 to 49 of 96 and coverage fell from 94 to 82. Preserve direct evidence
when present and use the fabric for missing support or a required derivation.
Lock this policy before evaluating a new set of normalized premises, new
analogies and new graph structures. No feedback from evaluation keys.

| New panel | n | Reader + fabric | Standalone full | Context reader | Hermes | Overlap / graph search |
|---|---:|---:|---:|---:|---:|---:|
| Causal | 96 | 62 | 57 | 62 | 73 | 32 |
| Physical | 96 | 49 | 37 | 49 | 67 | 18 |
| Analogies | 24 | 20 | 21 | 2 | 16 | 0 |
| Functional transfer | 24 | 21 | 21 | 4 | 19 | 0 |
| Composition, detours and long paths | 72 | 72 | 72 | 0 | 36 | 72 |
| Total | 312 | 224 | 208 | 117 | 211 | 122 |

The official native 0.11.0 choice probe answered only 10 of these unfamiliar
prompts and scored 7. This is a severe input coverage limitation. The reader
answered 310. Hermes answered all 312. The overall paired advantage over Hermes
is inconclusive (75 wins, 62 losses, two-sided exact p = 0.305). On language
alone the reader trailed 152 to 175 of 240. On causal and physical questions
it trailed 111 to 140 of 192. This comparison includes explicit graph parsing
on Ariaes's side. Simple reachability solved the same 72 graph questions.
The two-sided comparisons are exploratory, with no multiple-test correction.

| Other arm | Correct / 312 | Answered | Batch time in seconds |
|---|---:|---:|---:|
| Lexical only | 137 | 206 | 0.038 |
| Associations | 185 | 254 | 0.090 |
| Direct bridges | 138 | 206 | 0.040 |
| Dynamic pathways | 185 | 254 | 0.265 |
| Goal constraints | 209 | 278 | 0.271 |
| Experience enabled, empty profile | 209 | 278 | 0.249 |
| Full fabric | 208 | 276 | 0.324 |
| Randomized associations | 185 | 254 | 0.084 |
| Fixed routing | 185 | 254 | 0.181 |

Equal ceilings allow early exits. The random control changes the source
graph, preserving supplied relations. Fixed routing suppresses residual
rerouting. Active expert counts differ. Empty profiles prevent evaluation
leakage. Neither recurrent expert activation nor learned associations showed
a clear general advantage here. See the [replication](bench/results/acf/replicated.json),
[post-fix lock](bench/results/acf/recheck.json) and [paired results](bench/results/acf/gate.json).

### Learning and transfer

* [Retention](bench/results/acf/retention.json) kept 24 of 24 signed facts
  after 24 distractors, blocked 48 invalid or contradictory writes and gave
  zero responses from the other account. Median search changed from seven
  rounds to one and 0.122 to 0.045 ms with the profile already loaded.
* [Transfer](bench/results/acf/transfer.json) recovered 24 of 24 new
  assignments after corroboration in two source domains. Earlier search
  [stopped too soon](bench/results/acf/transfer-failed.json). No inferred
  assignments passed factual recall or entered target storage. A direct join
  also solved all 24. The constrained construction operator found valid
  two-resource plans for 24 of 24 cases, matching enumeration. This is a
  narrow creativity proxy.
* [Structural matching](bench/results/acf/alignment.json) found the relevant
  roles on 48 of 48 relabeled directed graphs, versus 13 for one-step matching
  and zero for random roles. A chain plus randomized extra edges makes roles
  identifiable. This is an algorithmic result, not evidence of spontaneous
  language understanding.
* [Expert choice](bench/results/acf/route.json) learned contextual reward
  from 761 encodable training premises with eight candidate specialists.
  The one-expert policy won 107 to 103 against centroid routing on 192 new
  effects. On [independent replication](bench/results/acf/route-replica.json)
  it lost 200 to 206 of 384 (paired p = 0.526). No residual scored 210,
  fixed 199 and random 197. Do not enable the learned policy.

### Gates and reproducibility

[Native parity](bench/results/acf/parity.json) preserved 5,320 output values
across 3,044 binary, joint, recall and coding requests. The original and
rebuilt binaries were kept separate. All four historical forms and eight
extensions passed the existing quality and +10 gates. On the first form
fluid and rotation were 64/64 each, similarities 62/64, concepts 63/64,
ordered recall 24/24 and coding 133/133. The [research replay](bench/results/acf/history-recheck.json)
used the fabric on 17 of 9,420 inputs. The experimental human-reference index
of 135.63 equals the earlier context reader and is 11.63 above the promoted
124.00. The forms reuse the same index panel. These are neither four
independent human samples nor a human IQ measurement. The 145 target remains
open. This external reader cannot promote a native checkpoint.

Use these commands with the retained local research artifacts. The current
replay verifies all margins against commit 52a9aaa7 after the search fix.
A fresh reference inference requires the local pinned Hermes model. Never
overwrite a prior lock to accommodate changed code or missing binary hashes.

```sh
./build-kit run python3 -Bu -m unittest discover -s LLM -p test_acf.py -v
./build-kit run python3 -Bu LLM/bench/acf_verify.py verify
./build-kit run python3 -Bu LLM/bench/acf_history.py
./build-kit run python3 -Bu LLM/bench/acf_learning.py
./build-kit run python3 -Bu LLM/bench/acf_transfer.py
./build-kit run python3 -Bu LLM/bench/acf_alignment.py
./build-kit run python3 -Bu LLM/bench/acf_route_check.py
./build-kit run python3 -Bu LLM/bench/acf_gate.py
```

The gate command checks research evidence only. Native release eligibility
continues to be enforced separately in `versions.py`. A passed research
replay never changes the promoted pointer.

### Masked descriptions

The [definition diagnostic](bench/results/acf/discovery.json) used all 35
eligible single-word subjects with noun definitions, masking subject names
and aliases. Of 35 foils, 31 came from the same WordNet category. Direct
source associations recovered 10 answers on 11 attempts, matching term
overlap. Shuffled links recovered one on one attempt. The full fabric scored
28/35 against 29/35 for static embeddings, with one additional abstention
and no wins. This fails the prespecified incremental benefit test. WordNet
was used in earlier lexical work, and first senses can differ from the
training sense. This is a diagnostic only. Reproduce with
`./build-kit run python3 -Bu LLM/bench/acf_discovery.py`.

### Contrastive action pathways · 0.1.0

This separate, opt-in reader uses a new signed graph for two proposed
solutions. It can choose an alternative or abstain. It cannot execute actions,
write profiles, or dispatch operating-system commands. An unresolved choice
returns to the unchanged research reader. Ordinary Ariaes stays unchanged.

```sh
./LLM/ariaes --acf-actions 'Dry a wet floor. Which is the more likely solution? A) Wipe it with a towel. B) Pour water on it. Answer A or B.'
./build-kit run python3 -Bu -m unittest discover -s LLM -p test_fabric_actions.py -v
./build-kit run python3 -Bu LLM/bench/acf_action_gate.py
```

The packaged graph is 155,294 bytes compressed, 3,544,021 bytes as JSON.
Check both digests, the backbone, the expert bank and arc schema before use.
This reader requires the same local CPU assets as the contextual reader.
For a separate new trial, `./build-kit run python3 -Bu LLM/bench/acf_actions.py reference`
creates an independent lock and runs Hermes and native Ariaes.
Pass its build ID to `./build-kit run python3 -Bu LLM/bench/acf_action_eval.py BUILD_ID`.
Those commands write under runs without changing this head or the release.

Two balanced PIQA panels excluded previous goals by normalized text.
Neither panel contributed goals or exact option strings to training.
PIQA train supplied 7,201 annotated examples for learning associations
and 7,202 separate examples for calibration. Both halves use the same tasks
and annotation conventions as validation. Their labels are supervision,
not independently verified statements about the world. Signed outcome
differences reinforce or inhibit links between goals and actions and between
co-occurring action terms. The graph stores 16,384 arcs. A common ridge
fit combines these features with lexical alignment, option differences,
word priors and a 200-channel representation of distinguishing terms.
The controls refit on the same examples with identical regularization.

| Correct, abstentions counted as misses | First 384 | Second 384 | Combined 768 |
|---|---:|---:|---:|
| Prior experimental reader | 180 | 192 | 372 |
| Static similarity | 192 | 212 | 404 |
| Shuffled credit | 225 | 215 | 440 |
| Without edges | 223 | 219 | 442 |
| Action graph and readout | 234 | 236 | 470 |
| With general reader fallback | 234 | 238 | 472 |
| Hermes 3B | 293 | 289 | 582 |

The standalone head beat its matched no-edge control by 28 answers
(56 paired wins, 28 losses, exact two-sided p = 0.003). In the first half
alone the difference was inconclusive (p = 0.108). The second half gave
p = 0.016. On the 261 requests without a retained differential arc the
difference was 148 vs 144, p = 0.50. This subset can still contain familiar
concepts. These secondary tests have no multiple-comparison correction.
The full 100-answer improvement over the prior reader includes new training,
other features and fallback. The graph alone cannot take credit for it.
The integrated route answered 763/768. It still trailed Hermes by 110.

The original 312-question panel rose from 224 to 227, with 310 answered.
Historical replay preserved the four forms, eight extensions and seven
transfer panels. The index remained 135.63. These results support a narrow
gain in choosing physical actions. They do not establish a general
intelligence improvement, an advantage over Hermes on open language,
or a benefit from changing specialist weights. No native promotion.

[Panel identities](bench/results/acf/action-lock.json) ·
[Fit, signed predictions and ablations](bench/results/acf/action-fit.json) ·
[Reader and historical gate](bench/results/acf/action-gate.json)
