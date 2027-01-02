# Ariaes Core releases

The local cognitive model is selected by [the registry](artifacts/versions.json).
Use `./LLM/ariaes --promoted --stats` or `./LLM/ariaes --recall` to run it,
`./LLM/ariaes versions` for history, and `./LLM/ariaes --version 0.1.0` to
inspect the previous version without switching the default. Plain chat,
Hermes and the installed OS remain separate. Model files and optimizer state
live locally under `LLM/runs/<build>`. Git contains the implementations,
digests and evaluations. A checkout alone cannot load these weights.

## Reader 0.13.0 • promoted on Core 0.11.0

The [registered reader](artifacts/readers/0.13.0/release.json) adds semantic
interpretation and [bounded rotation review](POSE_REVIEW.md) to local choice
requests. Run `./LLM/ariaes --promoted --choice` with a complete question.
Use `--version 0.13.0` to pin this release or `--version 0.12.0` to reproduce
the previous guarded reader. Typed programs retain the guarded solver. The
native checkpoint, chat path and installed OS are unchanged.

The adapted reference score increased from 135.63 to 145.34, a gain of 9.71
against a five-point gate. Three corrected choices on one rotation item raised
the score from 65 to 68 of 73. All four forms reuse that panel. Its lower
rank bound remains below the 145 threshold. The point estimate is experimental
and does not establish clinical IQ or a general reasoning improvement.
An independent 64-pair geometry check tied at 37 correct in each version.
The 0.13.0 worker is pinned to the tested local build. A different build
requires its own validation before use.

## Guarded reader 0.12.0 • previous release

The [reader registry](artifacts/readers.json) selects the CPU reasoning layer.
The [release evidence](artifacts/readers/0.12.0/release.json) pins its base,
implementation, verification run and 49,106-byte training profile. The profile
contains 487 aggregate routing records from two training-only streams of
10,000 verified cases each. No personal profiles were imported. The release
does not enable persistent learning for CLI users.

```sh
./LLM/ariaes versions
./LLM/ariaes --promoted --problem '{"domain":"math","cues":["scale","difference"],"examples":[[[4,5,2],[7,9,3]],[[9,2,5],[17,3,9]]],"query":[10,9,8],"depth":2}'
./LLM/ariaes --version 0.12.0 --choice 'Links: a42>b42, b42>c42. Avoid: z42. From a42 which is reachable? A) d42 B) c42 Answer A or B.'
```

The first decision returns [19, 17, 15] after a bounded second search.
The second returns zero-based choice 1. A complete A/B prompt ending in
`Answer A or B.` also routes automatically through `--promoted` and returns A or B.
Use `--adaptive --inspect` for JSON and a trace, or `--recall` or
`--version 0.11.0` to bypass the reader. Ordinary text, interactive chat and
the native frame protocol remain on their previous paths. The installed OS
is unchanged. Like the original ACF experiments, the reader requires the local
trained assets and the two exact CPU executables from the
[worker lock](bench/results/acf/recheck.json). A different worker build needs
its own replay before use.

The release replay reproduced all 504 program outcomes, the 110/192 causal
control, 227/312 mixed and 472/768 action results, and the four historical
forms. The guarded reader preserves supported decisions. The unrestricted
alternative remains rejected. The [DAM study](DAM.md) documents the slower
search, the stronger wide-beam baseline on unfamiliar designs and the gaps
to Hermes. The 135.63 adapted development index belongs to the full reader
evaluation. Core remains at 124.00. No independent IQ gain is attributed to DAM.

## 0.12.0 context study • native promotion withheld

The [CPU context and activation study](bench/results/context12/README.md)
reached 135.63 on the repeated development index, up 11.63 from 0.11.0.
The gains came from visual reconstruction and vocabulary. External specialists
remain experimental and generalization to physical problems is weak.
The registered checkpoint is still 0.11.0.

## 0.11.0 — graph reasoning and 3D reconstruction

[Release decision](bench/results/releases/0.11.0/assessment.json) ·
[Matched cohort](bench/results/releases/0.11.0/comparison.json) ·
[Six faculties](bench/results/releases/0.11.0/faculties.json) ·
[New graph forms](bench/results/path-v1.json) ·
[Hermes CPU observations](bench/results/path-hermes.json)

The local CPU checkpoint advanced from 0.10.0 after the four-form gate.
The adapted volunteer index rose from 111.83 to 124.00 (+12.17) against 84.12 for Hermes.
The 61/73 net score ranks at the 94.52nd percentile of 3,194 volunteers. The same
panel was used during development, including visual inspection of the shapes.
It is a development index on a 100/15 scale, with no clinical IQ or population claim.
The four forms repeat that one panel. Without visible recognition the index went
from 103.41 to 114.02. The 145 target remains open.

| Selected measure | 0.10.0 | 0.11.0 | Hermes 3 3B Q4 |
|---|---:|---:|---:|
| Shaded rotation, net /26 | 11 | 17 | 4 |
| Vocabulary, net /21 | 18 | 18 | 18 |
| Visible recognition, net /26 | 26 | 26 | 10 |
| Fluid, unfamiliar rearrangements /128 | 128 | 128 | 68 |
| Abstract, equivalent repetition patterns /128 | 128 | 128 | 61 |
| Working memory, exact delayed sequences /48 | 48 | 48 | 0 |
| Verbal, held-out SimLex contrasts /192 | 131 | 131 | 145 |
| Quantitative, proposed sequence continuation /128 | 128 | 128 | 68 |
| Generalization, previously unseen directed walks /192 | 101 | 192 | 92 |

Each row measures one task family. Native Ariaes includes purpose-built parsers,
feature extraction, inverse rendering and learned classifiers. Additional Relations
and augmented modes matched these six native totals. Memory compares the two
forms with recorded Hermes outcomes. Other faculty rows use four matched forms.
Hermes ran locally on the new graph prompts. The other comparisons reuse paired
observations, with fingerprints checked. These narrow tasks cannot establish
general superiority. Several suites are saturated.

**Training and expansion.** Run `20261231T080337238307Z-10783` updates Q4 route
251 of 512 using 23,040 distinct one-step examples, preserving the other 511 and
the parent model inside a versioned header. The optimizer selected step 340 on
1,536 validation cases, improving from 730 to 1,536 correct and cross-entropy
0.68963 to 0.00047. Only the new route was trained. The transformer did not
undergo broad pretraining. To add a specialist, train its two projections with
`core_reasoning.fit`, reserve an unused specialist ID among the dedicated routes,
bind it and the parent checkpoint in the header and register a frozen transfer
suite and weight-control gate. This uses existing capacity and requires a native
adapter for new feature types. No arbitrary plug-in loader is enabled.

The native graph adapter repeatedly scores intersections of incoming edges with
the active frontier for up to 16 steps. It supports 26 single-letter vertices.
Swapping in only the old weights scores 96/192. The improvement in the volunteer
index instead comes from visual inference. The visual path adds 631 branched
prototypes, perspective camera refinement, surface shading and a rotation-only
skeleton comparison tolerant of one cube of length error.

**Performance and limits.** The interleaved median on ordinary generation and
short tasks was 67.01 versus 66.47 ms per batch. No meaningful speedup is claimed.
[Shaded pairs](bench/results/releases/0.11.0/latency.json) cost 29.6 versus
130.6 ms median and 31.0 versus 438.6 ms maximum. This slowdown falls outside
the existing generation gate. The separate 64-pair test stayed at 37 correct.
[Post-freeze 13-cube trials](bench/results/releases/0.11.0/blind.json) tied
at 52/96 solid and 54/96 speckled. Broader visual transfer remains weak.

### Separate CPU experiments

[Routing evidence](bench/results/releases/0.11.0/routing.json) and
[policy](bench/results/releases/0.11.0/policy.json) exercise a two-specialist
chain. The walk specialist supplies counts to the order specialist. A linear
policy trained on 640 outcomes from 160 small graphs selects exact or cumulative
reachability and rank or directional comparisons. It scored 192/192 against a best
constant route of 132/192 on 48 larger graphs with four questions each. Instructions
use shared task vocabulary in a different template. Cumulative reachability is
monotone, so the two cumulative comparisons are equivalent. This experiment runs
through a separate local Python driver using the native worker and does not affect
the promoted score. Supply JSON lines with request, edges, start and reference to
`LLM/circuit.py LLM/bench/results/releases/0.11.0/policy.json`.

[Dialogue observations](bench/results/releases/0.11.0/conversation.json) record
real outputs. Try `./LLM/ariaes --promoted --conversation` for session-local facts
and corrections. Raw Ariaes completed 7/16 turns and the assisted session 13/16.
The session handled corrections, forgetting and arithmetic. It declined both
empathy turns and returned an unrelated single word on a simplification request.
Hermes completed 10/16 within its different 40-token cap. Completions cannot
rank naturalness. No human imitation test has passed.

To review independently, collect consenting human replies to the six scenarios
as a JSON array of arrays of strings in question order. Pass its local path to
`conversation_review.py`. Share only review.json with independent raters. Keep
the key and raw observations separate. Have raters score relevance, continuity,
naturalness and omissions before guessing speaker identity. A real imitation
trial needs live human controls, comparable limits, fresh interactive prompts,
independent judges and a preregistered equivalence margin. It cannot determine
consciousness.

### Replay

```sh
./build-kit run cargo build --offline --release --manifest-path LLM/Cargo.toml --bins
./build-kit run python3 -Bu LLM/bench/faculty_report.py
./build-kit run python3 -Bu LLM/bench/test_path_transfer.py -v
./build-kit run python3 -Bu LLM/bench/structure_latency.py 0.11.0
ARIAES_BLIND_VERSION=0.11.0 ./build-kit run python3 -Bu LLM/bench/structure_blind.py
./build-kit run python3 -Bu LLM/bench/circuit_transfer.py
./build-kit run python3 -Bu LLM/bench/conversation_review.py
```

## 0.9.0 — CPU continuation from 0.8.0

[Paired assessment](bench/results/releases/0.9.0/assessment.json) ·
[Volunteer comparison](bench/results/releases/0.9.0/comparison.json) ·
[Frozen question hashes](bench/results/fluid-v1.json) ·
[Hermes on the new forms](bench/results/fluid-hermes.json) ·
[Hermes on the additional contrasts](bench/results/contrast-generalization-hermes.json)

| Measurement | 0.8.0 | New code with 0.8.0 weights | 0.9.0 | Hermes 3 3B Q4 |
|---|---:|---:|---:|---:|
| Transfer a rearrangement /128 | 67 | 64 | 128 | 68 |
| Check the proposed next number /128 | 67 | 64 | 128 | 68 |
| Opposites versus synonyms /96 | 1 | 48 | 96 | 56 |
| Total correct /352 | 135 | 176 | 352 | 192 |
| Additional word contrasts /72 | 20 | — | 67 | 58 |
| Adapted verbal net /21 | 16 | — | 16 | 18 |
| Shaded 3D reasoning net /26 | 4 | — | 4 | 4 |
| Visible recognition /26 | 26 | — | 26 | 10 |
| Volunteer-reference index | 99.77 | — | 99.77 | 84.12 |
| Excluding visible recognition | 93.56 | — | 93.56 | 95.66 |

**What changed.** Local run `20261231T071415237419Z-6050` continued three
existing Q4 experts (424, 289, 287) with CPU AdamW. The attention backbone
and 509 other experts stayed fixed. The new training used 12,288 symbol
transformations, 18,432 numerical sequences and 22,285 word contrasts.
Post-quantization validation loss fell from 0.687 to 0.00014, 0.704 to
0.00030 and 0.739 to 0.124 respectively. Each 1,536-row validation split
was used for checkpoint selection. The local state.pt retains the optimizer.

**Interpretation.** The 352 questions were committed in `ce4a16c8`
before training. The first run missed small swaps on longer permutations.
After reviewing those errors, the representation changed from counts to
presence. These probes now measure development progress. A separate check
tests 224 transformations of length 12–18, beyond the training lengths of
five and six. Numerical questions verify a proposed integer using features
for constant, accelerating, alternating or geometric changes. The questions
do not measure free generation of an arbitrary series.

Earlier WordNet embeddings and dictionary entries can contain the lexical
relationships being tested. Held pairs are excluded from the new optimizer
and validation rows only. Native inference uses engineered features and a
bounded parser. The weight control reuses those features and the dictionary,
replacing only the expert weights. All three modes have identical results
on the 352 questions. These are constrained system-level scores. There is
no measured gain on the separate 3,194-volunteer index, which is sensitive
to visible recognition and does not establish human IQ. The 145 target is open.

**Release checks.** The first registered candidate passed aggregate checks
but failed an ordinary question about hot and cold. Its provisional local
promotion was rolled back. The second candidate uses the same weights and
gives conflict-free antonym evidence priority. The release gate now checks
six plain questions through the CLI before publishing. The added contrast
panel includes 24 examples per group. Ariaes identified 24 opposites and
correctly rejected 20 related and 23 unrelated pairs. Hermes scored 12,
23 and 23. The 72 prompts include development examples, so they are a
regression check. Delayed recall held at 642/672. Across three interleaved
trials per model, median summed resident time on 342 short prompts fell
from 70.39 to 68.49 ms. Median peak RSS went from 280.0 to 280.3 MiB.
The CPU projection optimization specializes fixed inner widths. This
timing excludes model load and does not measure free-form chat throughput.

## 0.8.0 — promoted from 0.7.0

[Paired assessment](bench/results/releases/0.8.0/assessment.json) ·
[Volunteer comparison](bench/results/releases/0.8.0/comparison.json) ·
[Frozen protocol](bench/results/concept-v1.json) ·
[Fresh Hermes CPU scores](bench/results/concept-hermes.json)

| Measurement | 0.7.0 | New inference with old weights | 0.8.0 | Hermes 3 3B Q4 |
|---|---:|---:|---:|---:|
| Same set transformation /128 | 57 | 64 | 128 | 66 |
| Closest meaning /96 | 0 | 91 | 95 | 53 |
| Category from examples /96 | 13 | 43 | 73 | 52 |
| Correct /320 | 70 | 198 | 296 | 171 |
| Adapted verbal net /21 | 12 | — | 16 | 18 |
| Adapted reasoning net /26 | 4 | — | 4 | 4 |
| Visible recognition /26 | 26 | — | 26 | 10 |
| Volunteer-reference index | 95.60 | — | 99.77 | 84.12 |
| Index excluding recognition | 87.91 | — | 93.56 | 95.66 |

**What improved.** The new code with the original expert weights accounts
for 128 more correct answers. Training adds another 98, mostly on set rules
and categories. On the four balanced 80-item forms the trained bank scored
72, 73, 76 and 75 against 52, 49, 49 and 48 with the old weights. Native
coverage rose from 152 to 310. Abstentions count as errors. Both assisted
modes also scored 296. The pre-training lock is commit `f562ddb4`.

**Training.** CPU AdamW updated three existing Q4 experts (336, 169, 92)
in the 512-expert bank. The attention backbone stayed fixed. On 3,072
procedural examples, 23,040 lexical triples and 24,576 noun quadruples,
validation losses went from 0.695 to 0.0028, 0.688 to below 0.0001 and
0.744 to 0.336 respectively. Each 1,536-example validation split was
used for checkpoint selection. Optimizer and training rows are in the
local state.pt under run `20261231T065155505136Z-3813`.

**Limits.** Native inference includes an English parser, membership features,
and pretrained lexical representations. The new optimizer rows exclude the
96 tested synonym links and full test quadruples. Words, topics and rule
families can recur. The 320 prompts use constrained binary answers and have
no human norms. The separate, reused panel compares against 3,194 volunteers.
Its verbal improvement came with 537,403 reciprocal links from
[Moby Thesaurus II](https://www.gutenberg.org/ebooks/3202). The adapted
index is sensitive to recognition format, cannot establish human IQ and
falls short of 145. Broader reasoning and open conversation remain unproven.

**Guardrails.** All four forms passed the score and coverage checks. Across
three interleaved trials per model the median summed resident time on 342
short prompts fell from 87.58 to 69.82 ms. Median peak RSS rose from 275.6
to 279.8 MiB. Prefix processing skips discarded final-layer outputs. A
separate test requires equal cache entries and final features. The ordinary
subset measures completion only (15/22 for each). These timings exclude
loading and do not measure sustained chat speed.

## 0.7.0 — promoted from 0.6.0

[Paired results](bench/results/releases/0.7.0/assessment.json) and
[volunteer comparison](bench/results/releases/0.7.0/comparison.json) show
a focused gain in short logical chains and word relationships. **The human
reference index stayed at 95.60** (42/73, 38.46th percentile among 3,194
volunteers). This adapted index does not establish human IQ. The target of
145 remains open. Removing visible recognition reverses the ordering against
Hermes. The new questions have no human norms and never enter either index.

| Matched measurement | 0.6.0 | New inference with 0.6.0 weights | 0.7.0 | Hermes 3 3B Q4 |
|---|---:|---:|---:|---:|
| Implication /128 | 60 | 64 | 128 | 67 |
| Binary agreement /128 | 0 | 0 | 128 | 65 |
| Association /128 | 2 | 62 | 96 | 75 |
| Synonym judgment /96 | 6 | 45 | 75 | 64 |
| Total correct /480 | 68 | 171 | 427 | 271 |
| Assisted correct /480 | 78 | — | 430 | — |
| Adapted verbal net /21 | 12 | — | 12 | 18 |
| Separate verbal transfer /128 | 125 | — | 125 | 102 |
| Volunteer-reference index | 95.60 | — | 95.60 | 84.12 |
| Index excluding visible recognition | 87.91 | — | 87.91 | 95.66 |

The [protocol](bench/results/reason-transfer-v1.json) was committed in
`4421601f` before training. [Fresh CPU Hermes logits](bench/results/reason-transfer-hermes.json)
come from the same 480 prompts. The older panel reuses input-matched
Hermes measurements. The new scores are binary logit comparisons, with
abstentions counted wrong. Native coverage rose from 150 to 476. Each
120-item form balances truth and response order. The candidate scored
107, 105, 108 and 107 versus 44, 44, 40 and 43 with the parent weights
under the new inference code. These are system-level comparisons. The
control tests the need for learned weights in these new roles, not the
isolated benefit of replay on ordinary chat.

**Training.** CPU only. Kept the attention backbone, vocabulary, centroid
assignments and bank dimensions. Replayed 175,964 examples (730,315 token
states) with fresh AdamW moments and retained 330 Q4 route updates. On the
33,573 calibration tokens evaluated for selection, summed negative log
likelihood fell from 3,021.85 to 2,743.80 and correct predictions rose from
32,224 to 32,308. These are selection statistics, not independent evaluation.
Four additional resident experts learned two elementary transition tables
(nine states each) and two lexical decisions (30,452 and 30,464 training
pairs, each with 1,536 validation pairs). Their optimizer states are saved.

**Scope.** Native inference includes a restricted English parser, bounded
graph traversal and learned transitions. Agreement assumes two possible
positions on one issue. Association asks whether two words belong to a
common category. Randomly mismatched negatives can be easier than close
distractors. No evaluation prompt matched the replay corpus and no test
word pair appeared in either new lexical split. Earlier topics and inherited
word vectors may overlap. The grammar was developed with knowledge of
the question families. These results do not show broad conversational
generalization. A separate native decoder check covers 12 plain yes/no
questions with alternate phrasing, cycles and chains up to 18 nodes.

**Regression gate.** Rc.1 lost an ordinary completion and missed the
resident timing limit. Rc.2 retained the previous weights on route 445
and cached the public start token's attention keys and values. The restored
arithmetic response was already wrong in 0.6.0. Completion alone does
not measure its correctness. All four form checks passed in all three
modes with no losses under the existing rules. Median resident time for
342 prompts fell from 90.34 to 87.92 ms in three interleaved runs per model.
Median load time rose from 204.40 to 204.69 ms and peak RSS rose from
275.27 to 275.45 MiB. Only resident time is gated.

Replay with `./build-kit run python3 -Bu LLM/bench/test_reason_transfer.py`.
The build manifests for CPU replay, expert training, the paired gate and
the separate comparison are `20261231T064045021397Z-2764`,
`20261231T064132833680Z-2790`, `20261231T064217802880Z-2800`
and `20261231T064345997939Z-3022`.

## 0.6.0 — promoted from 0.5.0

The [paired CPU assessment](bench/results/releases/0.6.0/assessment.json)
promoted rc.2. Ariaes gained one net rotation item on the same adapted
volunteer assessment. The total rose from 41 to 42 out of 73, or **94.40
to 95.60** on the experimental index. That places Ariaes at the 38.46th
percentile among 3,194 volunteers. Repeating these questions across modes
and forms gives one estimate. It does not establish human IQ or meet 145.
None of the new 312 trials contribute to this index.

| Matched assessment | Ariaes 0.5.0 | Ariaes 0.6.0 | Hermes 3 3B Q4 |
|---|---:|---:|---:|
| Volunteer-reference index | 94.40 | 95.60 | 84.12 |
| Index excluding visible recognition | 86.30 | 87.91 | 95.66 |
| Adapted rotation net /26 | 3 | 4 | 4 |
| Adapted verbal net /21 | 12 | 12 | 18 |
| Visible recognition /26 | 26 | 26 | 10 |
| Shifted silhouettes /96 | 0 answered | 96 | 48 |
| Cube folding /96 | 0 answered | 96 | 50 |
| Transitive comparisons /96 | 1 | 96 | 52 |
| Paraphrased word meanings /24 | 9 | 19 | 18 |
| Earlier word meanings /192 | 127 | 127 | 145 |
| Second meaning panel /96 | 59 | 59 | 74 |
| Separate verbal transfer /128 | 125 | 125 | 102 |
| Shaded branched solids /64 | 37 | 37 | 32 |

The [protocol](bench/results/geometry-v1.json) was committed in
`bc54f0b5` before training. [New Hermes decisions](bench/results/geometry-hermes.json)
used the same isolated prompts. The [separate comparison](bench/results/releases/0.6.0/comparison.json)
replayed pinned CPU Hermes decisions against both local Ariaes releases.
Abstentions earn zero. Ariaes attempted 14 then 22 paraphrases. The new
geometry inputs are binary grids in text. Hermes has no visual encoder.
Net layouts can repeat at different positions. The task families were
known during development and the fixed panels were reused after rejection.

### Where the gains came from

* The Q4 core and attention encoder stayed frozen. The spatial network
  resumed AdamW with 57,344 new synthetic projection pairs and 65,536
  replay pairs. At step 2,000, development accuracy rose from 4,805 to
  4,887 out of 8,192. On the independent projection check it rose from
  152 to 153 out of 256. Delayed recall stayed at 642/672.
* Two learned corrections use 66,044 matching and 6,671 opposing dictionary
  pairs, excluding 18 conflicts. More flexible parsing improved coverage.
  The older word panels show no broad gain in verbal comprehension.
* Native code compares rotation and translation, propagates face orientation
  across cube nets and follows chains of comparisons. These specialized
  operations are active even in the mode named unassisted. The large gains
  measure the combined system. They cannot be attributed to neural training
  alone. The CLI source label also includes these operations.

All four forms passed accuracy and coverage checks in all three modes.
Rc.1 failed the resident timing check. Rc.2 used the same weights and
routed explicit permutations through the learned equality classifier.
Median time across three interleaved runs of 342 resident prompts fell
from 98.10 to 90.62 ms. Median load time fell from 206.31 to 203.81 ms.
Peak RSS rose from 274.47 to 275.05 MiB. Only resident time is gated.

Replay with `./build-kit run python3 -Bu LLM/bench/test_geometry_transfer.py`.
The paired gate used manifest `20261231T061740456518Z-587` and the separate
comparison used `20261231T061941369995Z-818`. This is a local model release.

## 0.5.0 — promoted from 0.4.0

The [paired CPU assessment](bench/results/releases/0.5.0/assessment.json)
promoted rc.2. The experimental volunteer-reference index rose **93.28 → 94.40**
in all three modes. The same 3,194-person reference places the new raw
score of 41/73 at the 35.44th percentile. This is an adapted task index.
It cannot establish a human IQ, and the 145 target remains unmet.
The new tasks carry zero weight in this index. The repeated reference
questions yield one estimate across the four forms.

| Matched trials | Ariaes 0.4.0 | Ariaes 0.5.0 | Hermes 3 3B Q4 |
|---|---:|---:|---:|
| New word meanings /96 | 54 | 59 | 74 |
| Repetition under renaming /128 | 62 | 128 | 61 |
| Handwriting, two choices /160 | 0 answered | 159 | 78 |
| Previous word meanings /192 | 117 | 127 | 145 |
| Separate verbal transfer /128 | 118 | 125 | 102 |
| Shaded 3D objects /64 | 37 | 37 | 32 |
| Adapted verbal net /21 | 11 | 12 | 18 |
| Adapted rotation net /26 | 3 | 3 | 4 |
| Visible recognition /26 | 26 | 26 | 10 |
| Separate vocabulary net /44 | 17.05 | 24.20 | 23.30 |
| Volunteer-reference index | 93.28 | 94.40 | 84.12 |
| Index excluding visible recognition | 84.86 | 86.30 | 95.66 |

The [384-question protocol](bench/results/induction-v1.json) was committed
in `5674190e` before training. [Hermes](bench/results/induction-hermes.json)
received the same isolated prompts, including hexadecimal image rows. It
is a text model without a pixel encoder. The handwriting comparison measures
the two systems on this encoding, not competing general vision models.
The [earlier comparison](bench/results/releases/0.5.0/comparison.json)
uses the pinned CPU Hermes decisions and new measurements for both Ariaes
versions. Ties and abstentions earn zero on binary items.

### What changed

* The Q4 bank and attention encoder stayed frozen. The 72,312-word table
  now combines the dictionary vectors with [200-dimensional GloVe](https://huggingface.co/kcz358/glove/blob/main/glove.6B/glove.6B.200d.txt)
  after removing two common directions and propagating neighbor evidence.
  Rc.1 failed the older verbal form and adapted verbal score. Rc.2 kept
  dictionary recall and antonym rejection at or above their previous
  development values. Neither used SimLex labels in fitting. Exposure during
  pretraining is unknown. Across the two SimLex panels, correct negative
  decisions rose from 50 to 71, while correct positive decisions fell from
  121 to 115. The gate protects domain totals and coverage, not each subtype.
* A network learned whether pairs of positions preserve equality under
  renaming from 18,000 examples. Its four local logits are pooled across
  the sequence. Test lengths 7–10 were excluded from training. This
  measures one family of abstract relations, not broad reasoning.
* A 196→128→64→10 network learned [MNIST](https://yann.lecun.org/exdb/mnist/)
  digits from 55,000 images with 5,000 for validation. The native Rust
  `Core::classify_digit` API consumes 14×14 four-bit samples directly.
  [Ten-class testing](bench/results/releases/0.5.0/pixels.json) found
  **9,810/10,000** correct, falling to 1,065 when spatial positions were
  permuted. There were no duplicate training rasters in the test set.
  Rust and CPU PyTorch agreed on every top prediction. Maximum logit
  deviation was 0.00000763. The binary handwriting subset comes from this
  same test split. These counts are not independent.

All four forms passed every existing domain and coverage check in native,
assisted and augmented modes. Delayed recall held at 642/672. Median CPU
time for 342 resident prompts was 98.25 → 97.88 ms over three runs per
model, effectively flat. Median load time increased 194.95 → 207.71 ms
and peak RSS rose 264 → 274.45 MiB. The timing gate measures resident
inference only. The forms were reused after rejection, so further evidence
of generalization requires fresh questions.

Replay locally with `./build-kit run python3 LLM/bench/test_induction.py`.
The paired gate used manifest `20261231T060136281045Z-98806`. Native pixel
verification used `20261231T060300118867Z-98927`. The host release does
not change installed InfinityOS or its default chat model.

## 0.4.0 — promoted from 0.3.0

The [four-form assessment](bench/results/releases/0.4.0/assessment.json)
promoted rc.4. [Protocol v1](bench/results/depth-v1.json) was committed in
`48094304` before the new training run. It retains every older domain,
coverage, transfer, recall and timing check. The four-answer gain required
on each form can now come from either new domain as well. Even excluding
the geometry solver, verbal gains alone were +26, +19, +20 and +16.
No tested domain or coverage count declined in any of the three Ariaes
modes. The new items do not contribute to the volunteer-reference index.

| Matched CPU assessments | 0.3.0 | 0.4.0 | Hermes 3 3B Q4 |
|---|---:|---:|---:|
| Held-out verbal /192 | 36 | 117 | 145 |
| Verbal answered /192 | 79 | 191 | 192 |
| Similar pairs correct /96 | 14 | 80 | 57 |
| Dissimilar pairs correct /96 | 22 | 37 | 88 |
| Explicit voxel rotation /128 | 0 answered | 128 | 64 |
| Shaded branched objects /64 | 35 | 37 | 32 |
| Adapted verbal net /21 | -2 | 11 | 18 |
| Adapted rotation net /26 | 0 | 3 | 4 |
| Visible recognition /26 | 26 | 26 | 10 |
| Volunteer-reference index | 73.81 | 93.28 | 84.12 |
| Reference index excluding recognition | 54.06 | 84.86 | 95.66 |
| Separate vocabulary net /44 | -0.05 | 17.05 | 23.30 |

The first five rows use a [new Hermes CPU run](bench/results/depth-hermes.json)
with the same 320 isolated prompts and counterbalanced answer positions.
Ties and abstentions earn zero. The [older comparison](bench/results/releases/0.4.0/comparison.json)
replays the pinned 768-prompt Hermes run and freshly scores both Ariaes
versions. The recognition task leaves the list visible. Without it Hermes
leads. Assisted Ariaes moved from 85.35 to 93.28. The 3,194-person volunteer
reference uses the same adapted items and exclusions throughout, repeated
on each form. These are not four independent IQ estimates. The result is
not a clinical IQ and the target of 145 remains unmet.

### Interpretation and scope

* [SimLex-999](https://huggingface.co/datasets/tasksource/simlex/blob/main/SimLex-999.tsv)
  supplied pairs with mean ratings at most 3 or at least 7. We excluded
  direct lexical supervision, dictionary development links and known prior
  verbal comparisons. The local training-input replay found no identical
  tokenized prompts. Pretraining exposure for Hermes and GloVe is unknown.
  Forms are distinct, but share task types and some words. The model often
  mistakes related terms for synonyms, especially on negative examples.
* The new 72,312-entry int8 table combines the earlier direct-edge head
  with centered [GloVe 6B 50d vectors](https://huggingface.co/kcz358/glove/blob/main/glove.6B/glove.6B.50d.txt).
  A single neighborhood update was inspired by [Faruqui et al.](https://aclanthology.org/N15-1184/).
  Development pairs determined the cutoff. SimLex labels never enter fitting.
  This is a pretrained lexical prior, not a from-scratch retrain of the Q4 bank.
* A native geometry operator compares all 24 proper lattice rotations after
  translation. A trained two-parameter head maps a binary mismatch to a
  margin. The exact algorithm supplies the geometry skill. The legacy
  `unassisted` label means no external Relations or augmented helper. It
  includes this built-in operator. Hermes chose the negative answer on all
  128 voxel items. Neither model received photographs. The older learned
  projection head from rc.2 scored 152/256 against 149/256. Delayed recall
  stayed at 642/672. No broad dialogue or general visual claim follows.
* Median resident CPU time for 342 prompts fell from 106.19 to 98.28 ms
  over three interleaved trials. Correct completions rose from 298 to 303
  of 320. Both finished 15/22 ungraded ordinary prompts. Peak RSS increased
  from 252.2 to 264.0 MiB and median load from 185.90 to 198.66 ms. The
  speed gate applies to resident execution. Timing excludes new test items.

### Replay

With the pinned local model artifacts, restore the SimLex TSV to
`build/ariaes/simlex.tsv` and GloVe text to `build/ariaes/glove50.txt` from the
links above. The evaluator and trainer verify digests. Use the repository
root and the same native toolchain.

```sh
./build-kit run cargo build --offline --release --manifest-path LLM/Cargo.toml --bins
./build-kit run python3 -u LLM/bench/test_depth.py
./build-kit run python3 -u LLM/bench/test_versions.py
./build-kit run python3 -u LLM/bench/test_standard.py
```

To independently remeasure Hermes with the existing local CPU runner and
GGUF, run `./build-kit run python3 -u LLM/bench/depth.py hermes`. It writes
an isolated result without overwriting the locked measurements. A future
phase should add fresh negative pairs and unseen object representations
before training. The current forms are now public regression data.

## Earlier 0.4.0 candidates from 0.3.0 — rejected

**0.3.0 stayed promoted through rc.3.** CPU training changed two specialist heads for
structured comparisons. The text encoder, Q4 expert weights, delayed recall
model and default chat are unchanged. This experiment does not establish a
general chat improvement.

| Matched CPU comparison | 0.3.0 | rc.2 | rc.3 | Hermes 3 3B Q4 |
|---|---:|---:|---:|---:|
| Branched 3D objects /64 | 35 | 37 | 37 | 32 |
| Word relationships /128 | 15 | 115 | 115 | 102 |
| Word questions answered /128 | 29 | 124 | 124 | 128 |
| Adapted verbal net /21 | -2 | 10 | 10 | 18 |
| Adapted rotation net /26 | 0 | 3 | 3 | 4 |
| Visible recognition /26 | 26 | 26 | 26 | 10 |
| Adapted total /73 | 24 | 39 | 39 | 32 |
| Experimental volunteer-reference index | 73.81 | 92.26 | 92.26 | 84.12 |

The [rc.2 comparison](bench/results/candidates/0.4.0-rc.2/comparison.json)
and [rc.3 comparison](bench/results/candidates/0.4.0-rc.3/comparison.json)
use the same 768 prompts and one fresh CPU Hermes run. Figures are serialized
grids, projections can be ambiguous and the two-question gain is small.
Hermes leads on the combined verbal and rotation measures, 22 to 13. The
visible-list task accounts for Ariaes's overall lead. The adapted index uses
3,194 volunteers. It is not a clinical IQ or evidence of reaching 145.

The [spatial training record](bench/results/candidates/0.4.0-rc.2/core.json)
covers 196,608 synthetic pair presentations with a wider projection network
initialized from 0.3.0 and a fresh AdamW optimizer. Development accuracy
rose from 9,109 to 9,800 of 16,384. On a separate [transfer
check](bench/results/candidates/0.4.0-rc.2/transfer.json), projected matches
rose from 149 to 152 of 256, while delayed recall stayed at 642/672.

The 96-dimensional int8 lexical table covers 47,043 words. The
[rc.2 overlap audit](bench/results/candidates/0.4.0-rc.2/lexical.json)
finds direct training links for 52 of 64 synonym pairs. All 52 were correct,
but only 1/12 others was correct versus 11/12 for Hermes. Adding 166,922
two-hop associations raised separate vocabulary net points from 13.25 to
17.90 versus 23.30 for Hermes. [One more positive
pair](bench/results/candidates/0.4.0-rc.3/lexical.json) was now supervised,
leaving rc.3 at 1/11 versus 10/11 for Hermes. Generalization remains weak.

* rc.1 regressed on projected objects (148/256).
* [rc.2](bench/results/candidates/0.4.0-rc.2/assessment.json) preserved all
  four forms, with unassisted similarity gains of 1, 4, 4 and 4. Assisted
  index was 93.28. Median resident time for 342 prompts across three
  interleaved trials fell from 105.73 to 97.98 ms. Graded correct completions
  rose from 298 to 303 of 320. Both completed 15/22 ungraded chat prompts.
* [rc.3](bench/results/candidates/0.4.0-rc.3/assessment.json) stopped on the
  first form when assisted similarity dropped from 62 to 61.

The original protocol required four additional correct answers in one eligible
unassisted domain on **each** form. The first form has at most three left
in any domain (61/64 similarity, 63/64 concepts and otherwise saturated).
The performance check now also runs on candidates that preserve all four
forms but fall short of the gain requirement. The extension above retains
the existing forms as regression checks.

### Local replay with the existing CPU tools and parent artifacts

Historical procedure with 0.3.0 active. Use the build IDs printed by the training and
packing steps. Omit `--indirect` for rc.2. The last command registers a new
candidate and rejects it on any failed release condition.

```sh
./build-kit run python3 -u LLM/bench/test_view_candidate.py
./build-kit run python3 -u LLM/bench/view_audit.py 0.4.0-rc.3
./build-kit run python3 -u LLM/view_train.py
./build-kit run python3 -u LLM/meaning_train.py --indirect
./build-kit run python3 -u LLM/view_pack.py VIEW_BUILD LANGUAGE_BUILD
./build-kit run python3 -u LLM/bench/view_compare.py
./build-kit run python3 -u LLM/bench/view_compare.py HERMES_BUILD BANK_BUILD
./build-kit run python3 -u LLM/bench/reason_gate.py BANK_BUILD 0.4.0
```

## 0.3.0 compared with 0.2.0

The [paired CPU assessment](bench/results/releases/0.3.0/assessment.json)
passed the existing promotion gate on four forms, including a new seed drawn
after freezing the weights. These are related tasks. Only the first two
forms have matched archived Hermes observations.

| Unassisted on the two matched forms | 0.2.0 | 0.3.0 | Hermes |
|---|---:|---:|---:|
| Flat rotation /128 | 32 | 128 | 64 |
| Delayed digits /264 | 191 | 264 | 26 |
| Entire sequences /48 | 14 | 48 | 0 |
| Similarity /128 | 118 | 118 | 113 |
| Categories /128 | 126 | 126 | 70 |
| Symbol transformations /128 | 128 | 128 | 63 |
| Timed substitutions /266 | 266 | 266 | 13 |

Across all four forms, rotation improved from 32 to 256 of 256, delayed digits
from 426 to 528 of 528 and exact sequences from 44 to 96 of 96. The
[additional transfer check](bench/results/releases/0.3.0/transfer.json)
after promotion found 642/672 correct compared with 519/672 on sequences
with repeated digits and varied delays. Native scores matched the Python
projection model within 0.000001. The synthetic 3D task scored 149/256.
Some projected objects can be ambiguous. Future gates repeat these checks.

On the adapted volunteer reference, unassisted net points rose from 23 to
24 of 73 (index 72.56 to 73.81). Visible-list recognition supplied that one
point. Assisted results remained 33 of 73 (85.35). All 48 shaded comparisons
now produce margins, but selecting 40 yielded zero net rotation points.
There is no demonstrated gain on human-reference 3D reasoning. The samples
and input representations do not establish human IQ or the target of 145.

The delayed-recall transformer resumed all 15 AdamW states at step 4,800.
Another 1,800 steps used 86,400 presentations, 38,229 distinct sampled inputs,
and 1,920,876 token exposures. Gradient clipping affected 67 steps. Varied-delay
development loss fell from 0.447 to 0.069. The three-part probe clears study
tokens and their key/value cache before the query. This is separate from
the visible-list comparison. The original text decoder, router and 512 Q4
experts are frozen. The packed model also contains learned heads for explicit
binary choices over 6×6 binary quarter turns, 12×12 shaded projections and
alphanumeric lists. These use structured inputs and architectural priors.
They do not establish unrestricted image understanding or conversation.

On three interleaved resident trials the median summed time for 342 prompts
fell from 529.76 to 210.95 ms. The flat image path bypasses long token
sequences. Peak process memory rose by about 1.3 MiB. Correct unrestricted
completions rose from 266 to 298 of 320. Both models completed 15 of 22
ordinary prompts, without semantic grading. No general chat speedup is implied.

## 0.2.0 compared with 0.1.0

[Native assessment and raw observations](bench/results/releases/0.2.0/assessment.json)
on four forms passed all tracked domain, coverage, prior reference and transfer
checks in all three modes. The table pools the two forms with archived Hermes
observations. The other two vary wording, with one retained failure case and
one newly seeded form. These reuse task families and vocabulary. Do not count
the forms as four independent human studies.

| Native unassisted measure | 0.1.0 | 0.2.0 | Hermes |
|---|---:|---:|---:|
| Similarity /128 | 89 | 118 | 113 |
| Categories /128 | 29 | 126 | 70 |
| Symbol transformations /128 | 62 | 128 | 63 |
| Delayed digits /264 | 32 | 191 | 26 |
| Whole sequences /48 | 0 | 14 | 0 |
| Timed substitutions /266 | 26 | 266 | 13 |
| Rotation /128 | 32 | 32 | 64 |

Forced choices differ from unconstrained outputs. On 320 labeled generation
trials, correct completions rose from 114 to 266. The 22 ordinary prompts
had 15 completions each. Their meaning was not graded. Across three interleaved
resident runs per model the median sum of 342 inference times fell from
663.33 to 588.51 ms. Startup is excluded. Reworded rotations still have zero
native coverage. The previous volunteer-panel indices remain 72.56 and 85.35.
Human IQ is unknown and the 145 target is unverified.

## Training and release policy

The [first stage](bench/results/releases/0.2.0/initial.json) used a quantized
parent, an expanded vocabulary, fresh AdamW moments and 56,641 distinct new
training rows plus 3,975 replay rows. The [second stage](bench/results/releases/0.2.0/resume.json)
and context corruption stage resumed the state. Total sequence training used
4,800 steps, 230,400 presentations and 5,427,498 token exposures including
labels. These are repeated examples. Gradient clipping affected 2,066/2,400
steps at norm 1, then 272/1,800 and 63/600 at norm 3. Delayed digit development
loss fell from 5.384 to 0.260. The last encoder alone scored 135/256 on
analogies. The published model adds a learned router, a second attention path,
and a trained Q4 expert using relative symbol distances. This deliberately
specializes the representation. One of 512 experts changed against the
promoted bank. The other 511 stayed frozen. The router and specialist have
separate training counts. The expert uses the lowest quantized development
loss and restores its matching optimizer. Parameter count has no vote.

For a subsequent delayed-memory pass from the project root, use the new
encoder build and retain the current spatial build from the active core.json.
The first spatial build was trained by `./build-kit run python3 -u LLM/spatial.py`.

```sh
./build-kit run python3 -u LLM/retention.py
./build-kit run python3 -u LLM/reason_bank.py ENCODER_BUILD SPATIAL_BUILD
./build-kit run cargo build --release --offline --manifest-path LLM/Cargo.toml --bin assess --bin ariaes
./build-kit run python3 -u LLM/bench/reason_gate.py BANK_BUILD NEXT_VERSION
```

The first two steps resume the active encoder and retain the paired bank and
router. The final step assigns a candidate number and runs live comparisons.
An older version, tie, any tracked loss, slower median, or fewer completed or
correct generations blocks promotion. Each form must improve at least one
unassisted cognitive measure by four raw points. This engineering threshold
does not establish statistical significance. Rejected versions cannot be
selected from the release history. The serialized release action verifies the
current parent before atomically replacing the pointer. Never reuse a version.

## Ariaes 0.10.0

The [local CPU checkpoint](artifacts/versions.json) advanced from 0.9.0 after
all four [paired forms](bench/results/releases/0.10.0/assessment.json) passed.
The fixed volunteer index increased **12.06 points**, above the required 10.
The 145 target remains open. This is an engineering comparison on a reused
panel of 3,194 volunteer responses, with no claim of human IQ or clinical norms.
The index combines vocabulary, shaded rotation and visible recognition only.
Its 78.48th percentile describes this cohort. The four forms share this index
panel. They provide no independent replications of the index gain.

| Measure | 0.9.0 | 0.10.0 | Hermes 3B Q4 |
| --- | ---: | ---: | ---: |
| Volunteer index | 99.77 | 111.83 | 84.12 |
| Raw total /73 | 46 | 55 | 32 |
| Verbal synonyms, net /21 | 16 | 18 | 18 |
| Shaded 3D rotation, net /26 | 4 | 11 | 4 |
| Visible recognition, net /26 | 26 | 26 | 10 |
| Index excluding recognition | 93.56 | 103.41 | 95.66 |
| Independent vocabulary pairs, net /44 | 24.50 | 34.65 | 23.30 |
| New ordinal and contour comparisons /256 | 33 | 256 | 126 |
| Fluid analogies /128 | 128 | 128 | 63 |
| Concept classification /128 | 126 | 126 | 70 |
| Binary pattern rotation /128 | 128 | 128 | 64 |
| Delayed recall, complete sequences /48 | 48 | 48 | 0 |
| Timed substitutions /266 | 266 | 266 | 13 |
| Numerical extrapolation /128 | 128 | 128 | 68 |

The [matched comparison](bench/results/releases/0.10.0/comparison.json)
replays fingerprinted CPU Hermes logits. Analogies through timed substitutions use
the two forms with matched Hermes data. Timed substitutions use text symbols
and 120 seconds per form. Recall uses a distractor and hidden sequence, with
no calibrated wall-clock delay. Extra delayed probes stayed at 642/672.
The benchmark does not establish broad knowledge, expression, arithmetic,
or reasoning outside these task families. On 22 ordinary prompts, 15 completed
for each Ariaes version. Free-form quality remains ungraded.

### Attribution and limits

* One Q4 expert, route 458, was continued on 23,040 synthetic short examples
  with fresh AdamW moments and 1,536 development presentations. The attention
  backbone and other 511 routes stayed fixed. The input represents pairs of
  ternary comparisons pooled across neighboring or all positions. The expert
  learned the readout. Development loss fell from 0.7021 to 0.000033. Feature
  states repeat, so this is not evidence of 23,040 independent problems.
  The [preregistered questions](bench/results/structure-v1.json) use lengths
  10–16 versus 4–9 in training. The parent answered only 61/256. With the new
  parser but the old expert, accuracy was 128/256. The [fresh Hermes run](bench/results/structure-hermes.json)
  used the same 256 prompts. Signed sequences with ties of length 17–25
  were tested separately.
* **All of the volunteer index gain** came from hybrid inference. The native
  path checks exact synonym claims against a resident WordNet and Moby graph.
  It estimates common 3D structure from a synthetic occupancy atlas with
  577 jointed solids and 2,304 poses each, then refines the cameras. The index
  does not isolate a learned-weight gain. Panel inputs and aggregate scores
  informed development. No panel answer keys entered the training data.
* The first extra [texture challenge](bench/results/releases/0.10.0/texture.json)
  exposed a 54 to 48 drop on noisy branched objects. A runtime boundary
  correlation check restored 54/96 and preserved 57/96 for flat colors.
  [Fresh replication](bench/results/releases/0.10.0/replication.json) tied
  at 57/96 and 55/96 respectively. These 13-cube objects are outside the
  5–11 cube atlas. The full matched comparison remained byte-identical after
  the correction. The separate 64 projected trees stayed at 37/64.
* The three-run median for 342 resident prompts improved from 68.69 to
  67.06 ms. Median startup rose from 212.10 to 234.46 ms and peak RSS from
  280.4 to 314.7 MiB. The standard timing gate excludes shaded images.
  [Resident shaded comparisons](bench/results/releases/0.10.0/latency.json)
  rose from 0.035 to 33.48 ms median, including pipe overhead.

The model and optimizer are local artifacts. Git contains the training and
inference implementation, immutable release hashes and benchmark records.
Replay from the repository root with the retained parent and candidate.

```sh
./build-kit run cargo build --offline --release --manifest-path LLM/Cargo.toml --bins
./build-kit run python3 -Bu LLM/bench/test_structure_transfer.py -v
./build-kit run python3 -Bu LLM/bench/test_spatial.py
./build-kit run python3 -Bu LLM/bench/structure_latency.py
```
