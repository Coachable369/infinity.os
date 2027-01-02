# Ariaes Core 500M · cognitive assessment

**No measured human IQ is available.** A score of 145 is the research target
(about the 99.865th percentile under a normal 100/15 scale). There is no
representative, same-form human sample for this new battery. The older
[matched volunteer panel](MATCHED.md) is retained as a separate regression
test. Its experimental index remains 72.56 unassisted, 85.35 assisted and
84.12 for Hermes. Its tasks and scores cannot be merged with the new forms.

## Results

Each cell shows points on the [locked form](bench/results/standard/augmented.json)
followed by points on the [post-training form](bench/results/standard/replication.json).
All unanswered trials count as misses. Values are raw counts.

| Measure | Maximum per form | Ariaes alone | Ariaes + Relations | Ariaes + Relations + operators | Hermes 3B |
|---|---:|---:|---:|---:|---:|
| Similar meanings | 64 | 46 / 43 | 51 / 45 | 60 / 47 | 58 / 55 |
| Concept categories | 64 | 25 / 4 | 25 / 4 | 29 / 6 | 34 / 36 |
| Symbol transformations | 64 | 32 / 30 | 32 / 30 | 64 / 64 | 31 / 32 |
| Pixel rotations | 64 | 32 / 0 | 32 / 0 | 64 / 64 | 32 / 32 |
| Ordered sequences | 24 | 0 / 0 | 0 / 0 | 24 / 24 | 0 / 0 |
| Digits in position | 132 | 20 / 12 | 20 / 12 | 132 / 132 | 12 / 14 |
| Timed coding | 133 | 9 / 17 | 9 / 17 | 133 / 133 | 6 / 7 |

- The unassisted path is native quantized inference. Assisted uses the same
  checkpoint with local Relations evidence. The additional research arm adds
  [structured parsing](structured.py) and [learned operators](facility.py).
  These components handle specific input formats and task families. They do
  not demonstrate equivalent improvements in free conversation or in the
  underlying transformer. The default assistant remains unchanged.
- Both base paths failed to answer all 64 reworded rotation trials and 50
  of 64 category trials on form two. The small vocabulary and handling of
  unknown tokens limit generalization. The operators improved category
  accuracy for the subset recognized, but still left 50 unanswered.
- [CPU training](bench/results/standard/core.json) updated both projections
  in all 512 sparse experts (499,122,176 parameters), retaining the 1,223,552
  parameter backbone and existing routing. Replay included 7,225 new lexical,
  permutation, ordinal, substitution and grid examples. It took 137.53 s
  with four CPU threads and about 1.62 GiB peak resident memory. There was
  no gain on the assessment from that step alone. Calibration token
  loss fell from 0.09070 to 0.08200. That set also selected the gain, so
  it cannot establish generalization. See [before](bench/results/standard/before.json)
  and [after](bench/results/standard/after.json). Large banks remain local
  under LLM/runs. The additional 62,396 learned parameters use 276,447 bytes
  on disk. They were trained separately with one CPU thread for 800 steps.
- No regression means no loss in **any** of seven new measures, six older
  raw scores and nine prior transfer groups (individual and paired accuracy),
  within a mode on the same form. The extended arm compares against Relations.
  The time gate uses correct answers before the deadline. It does not certify
  microsecond latency parity under changing host load. Passing on a tie
  leaves the previous default in place. A verified record only applies to
  the files and two forms that passed.

## Method and limits

The [form generator](bench/form.py) is independent of the trainers. All
models receive the same item order and content with native tokenization and
no scoring keys. The evaluator checks 1,520 unique prompts and nine unique
speed mappings per form against the replayed Ariaes training and calibration
corpus after normalization. The speed test intentionally repeats lookups.
Vocabulary and semantic facts can overlap with training. No claim of
decontamination is possible for Hermes pretraining. The first form is now
public. The second was drawn with a new random seed after model hashes were
fixed, with a different word list and altered phrasing. This is a held-out
replication within familiar task families. There was no independent human
examiner or externally blinded validation.

1. Verbal items contrast synonyms and category membership. Fluid items
   require transferring a permutation to unrelated symbols. Binary blocks
   contain 32 matched positive/negative pairs each. Paired items are related,
   so 64 observations do not imply 64 independent underlying problems.
2. The generator saves and decodes actual PNGs. Each 6×6 source silhouette
   is asymmetric under reflection and has four distinct rotations. Text
   models receive a lossless row encoding. The visual operator consumes pixel
   tensors, pools quarter-turn views, and estimates similarity with learned
   weights. It trained on random textures. This is bounded 2D rotation,
   without evidence for 3D reasoning or an end-to-end multimodal LLM.
3. After a study sequence and letter distractor, the native decoder wipes
   study tokens and excludes their keys and values. Hermes masks those
   positions from every query layer. Position probes share no previous
   answers. The operator instead stores a fixed 16×16 latent array and
   ignores the passive distractor. It trained on lists with duplicates.
   Exact ordered recall requires every digit correct. This does not test
   human distraction under a concurrent secondary task.
4. All timed workers receive three practice prompts then a 120-second,
   133-item limit. One question is outstanding at a time, including IPC,
   tokenization and inference. A random nine-letter table stays fixed
   within each form. Hermes attempted 22 and 22 trials. Ariaes attempted
   all 133 on both forms. This measures execution and accuracy together on
   this host. Different worker implementations and hardware matter.

## Human reference data

The [weighted reference distributions](bench/results/standard/reference.json)
come from CDC NHANES digit-symbol testing of US adults age 60 and older.
The [earlier survey](https://wwwn.cdc.gov/Nchs/Data/Nhanes/Public/2001/DataFiles/CFQ_B.htm)
provided 2,975 scored respondents in 1999–2002 (weighted mean 46.265).
The [later survey](https://wwwn.cdc.gov/Nchs/Data/Nhanes/Public/2011/DataFiles/CFQ_G.htm)
provided 3,014 in 2011–2014 (51.833). The cohorts use interview and examination
weights respectively. The distributions are descriptive of scored respondents.
They are separate from the model results because motor demands, stimuli,
administration and populations differ. Neither survey establishes model IQ.

[Matched cohort ingestion](bench/cohort.py) requires the exact primary form
digest, a defined population, independent protocol and sampling review
references, and a stratified simple random sample. Use JSON with fields
`form`, `population`, `design` (stratified-srs), `protocol_review`,
`sampling_review`, `population_shares` (stratum to fraction), and
`participants` (anonymous unique id, stratum, raw). The raw record has the
same shape as the retained raw decisions, including cumulative timing.
Keep private participants outside Git. Each stratum needs at least 30
records. The 10,000 effective-sample floor is a project safeguard. It
cannot establish representativeness. Registration and review remain human
responsibilities. A research index uses a population-weighted midrank with
equal weight for each faculty and exact sequence credit for memory. Separate
Wilson bounds account for ties with a Bonferroni adjustment across strata.
No extrapolation beyond the observed range is permitted. The lower bound
must reach the target, and human_iq stays null even then. This comparison
requires a new human study and validation of cross-format equivalence.

## Reproduction from repository root

Use [host requirements](requirements.txt), the [existing Hermes GGUF setup](RELATIONS.md),
the pinned WordNet archive and the [prior sparse bank](MATCHED.md).
Keep all outputs in the checkout. The CLI delegates builds and invocations
to the build kit. The live Hermes command writes a separate record rather
than replacing the pinned reference.

```sh
./LLM/ariaes bench --standard --fetch
./LLM/ariaes bench --standard --hermes
./build-kit run python3 -u LLM/cognitive_bank.py ../artifacts/recall --consolidate
./build-kit run python3 -u LLM/facility.py train
./LLM/ariaes bench --standard --bank 20261231T035820984579Z-88426 --operators
./build-kit run python3 -u LLM/bench/confirm.py 1201666040792225698
./build-kit run python3 LLM/bench/test_standard.py
./build-kit run python3 LLM/bench/release_gate.py
```

For a new candidate, supply its own build ID in the fifth command. The
operator training command records an independent candidate under LLM/runs.
The evaluator loads the pinned operator file. The replication and final
verification refer to the recorded bank ID and hashes. Omit the seed for a
new draw. Results are host research artifacts only.
