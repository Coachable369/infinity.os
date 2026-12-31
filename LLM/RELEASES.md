# Orbit Core releases

The local cognitive model is selected by [the registry](artifacts/versions.json).
Use `./LLM/orbit --promoted --stats` or `./LLM/orbit --recall` to run it,
`./LLM/orbit versions` for history, and `./LLM/orbit --version 0.1.0` to
inspect the previous version without switching the default. Plain chat,
Hermes and the installed OS remain separate. Model files and optimizer state
live locally under `LLM/runs/<build>`. Git contains the implementations,
digests and evaluations. A checkout alone cannot load these weights.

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
./build-kit run cargo build --release --offline --manifest-path LLM/Cargo.toml --bin assess --bin orbit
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
