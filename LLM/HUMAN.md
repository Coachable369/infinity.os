# Ariaes · Human reference benchmark

**The target of 145 remains open.** These are empirical comparisons with
volunteers who took experimental tests. They do not establish either model's
IQ. The previous [eight-faculty development index](RELATIONS.md) used Hermes as
100 and is unrelated to this scale.

## Recorded CPU results

| Adapted task | Ariaes points | Hermes points | Ariaes score | Hermes score |
|---|---:|---:|---:|---:|
| Vocabulary | 17/29 | 22/29 | 96.59 | 116.47 |
| Mental rotation | 0/26 | 4/26 | 69.81 | 82.30 |
| Visible sequence membership | 26/26 | 10/26 | 135.93 | 68.76 |
| **Combined** | **43/81** | **36/81** | **90.39** | **83.43** |
| Combined without sequence | 17/55 | 26/55 | 82.61 | 93.35 |
| Independent word pairs | 10/45 | 24.30/45 | 70.93 | 89.69 |

The combined scores rank at percentiles 26.10 and 13.46 of 3,194 respondents.
Excluding the sequence task reverses the ranking. Neither model demonstrated
rotation discrimination. Ariaes selected no candidates and Hermes selected all
48, gaining four net points. The independent 12,173-person vocabulary study
produced 10 correct and 35 skips for Ariaes, versus 25 correct, two wrong and
18 skips for Hermes. The data support a vocabulary gap and a need for a better
visual representation. They do not show a general intelligence advantage.

## What was measured

The source is the [Open-Source Psychometrics Project research archive](https://openpsychometrics.org/_rawdata/).
Use the archived [FSIQ alpha](https://openpsychometrics.org/_rawdata/FSIQ_0.1_data.zip)
and [VIQT](https://openpsychometrics.org/_rawdata/VIQT_data.zip) releases. The
[current demonstration](https://openpsychometrics.org/tests/FSIQ/) differs
from that three-section alpha. The study archives and participant data stay out
of Git. Checksum validation occurs before parsing. The loader reads static data
and never executes downloaded JavaScript.

- The primary benchmark sums the 19 item scores within each participant.
  Each selected correct option earns one point, each selected incorrect option
  costs one, and unselected options earn zero. The loader reconstructs each
  key from positive-only selections and checks all 60,686 human item scores.
  The memory-excluded comparison recomputes each participant's subtotal.
- The independent 45-item study awards one point for the correct word pair,
  deducts 0.35 for a wrong answer and permits an explicit skip. The full score
  in the archive also penalizes missing responses. We verified every published
  total. The two cohorts are never pooled.
- The benchmark passes text alone to both systems, without labels, scores or
  participant data. It decomposes each multi-select question into eight
  independent yes/no decisions and each word-pair question into ten. These
  **602 probes are 64 scored questions**. A fixed seed permutes candidates.
  A positive margin selects an option. The pair test requires a unique positive
  maximum. Model state resets between probes.
- The Relations Core system uses lexical links, shared synonyms, literal
  sequence lookup and its prior fallback. The base model was not retrained.
  Hermes 3B Q4_K_M uses the difference between A and B logits from the same
  local CPU [reference runner](bench/hermes_matrix.py). Four native
  [spot checks](bench/results/human/native.json) agreed, and a repeat was
  deterministic. The two paths have different computational costs.
- Rotation images become lossy 12 by 12 character grids. Randomized symbols
  replace icons and the entire sequence remains visible. Human respondents saw
  transient images. Ariaes's exact list lookup therefore provides no evidence
  of unaided recall. The tests are public, exposure in pretraining is unknown,
  and the online samples are self-selected. The comparison is experimental.

## How to read the 145 gate

For each raw score, the percentile fraction is (number below + half tied) / N.
The displayed score is 100 + 15 times the inverse standard normal CDF of that
fraction. No numeric extrapolation is given outside the observed sample.
This is our rank conversion, not the publisher's scoring algorithm. The
combined score is a rank of total points, never an average of normalized values.

145 corresponds to the 99.865th percentile. The report distinguishes the point
estimate from a conservative gate. Its rank band spans the lower 95% Wilson
bound on the fraction strictly below and the upper bound on the fraction at
or below. It describes sample rank uncertainty and ties only. It cannot correct
selection bias, task changes, or test exposure. Passing requires an observed
range score, a lower bound meeting the target, and no constant-response section.

The highest observed total was 79. Its lower bound is 99.823%, below the
required 99.865%. The CLI therefore flags this reference as insufficient to
certify 145. The separate vocabulary test also has a ceiling, with 235 perfect
scores. A defensible high-end claim needs a larger representative reference
sample, harder items, an equivalent test administration and independent
validation. This benchmark alone cannot certify that claim.

## Reproduce

Use the local [General Core bank](GENERAL.md), Python with Pillow and the
repository build kit. Fetch downloads only missing research archives. Afterward
the default command operates offline and checks the complete prompt fingerprint
before reusing the saved Hermes decisions. Add --hermes for new CPU inference
with the local requirements in [Relations](RELATIONS.md).

```sh
./LLM/ariaes bench --human --fetch
./LLM/ariaes bench --human
./LLM/ariaes bench --human --hermes
./build-kit run python3 LLM/bench/test_human.py
./build-kit run python3 LLM/bench/human_native.py
```

[Measured results](bench/results/human/human.json) include the raw points,
response counts, ranks, uncertainty bands, thresholds and all model decisions.
[Hermes evidence](bench/results/human/hermes.json) came from a new local
run 20261230T233059201501Z-77512. The scoring run reused those logits and
recomputed Ariaes. Changing only the keys in a test left both systems' choices
unchanged. This is a host-side experiment with no installer or voice changes.
