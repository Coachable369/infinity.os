# Orbit Core releases

The local cognitive model is selected by [the registry](artifacts/versions.json).
Use `./LLM/orbit --promoted --stats` or `./LLM/orbit --recall` to run it,
`./LLM/orbit versions` for history, and `./LLM/orbit --version 0.1.0` to
inspect the previous version without switching the default. Plain chat,
Hermes and the installed OS remain separate. Model files and optimizer state
live locally under `LLM/runs/<build>`. Git contains the implementations,
digests and evaluations. A checkout alone cannot load these weights.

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

For the next pass from the project root, use the build IDs emitted by each step.

```sh
./build-kit run python3 -u LLM/reason_align.py
./build-kit run python3 -u LLM/reason_bank.py ENCODER_BUILD
./build-kit run cargo build --release --offline --manifest-path LLM/Cargo.toml --bin assess --bin orbit
./build-kit run python3 -u LLM/bench/reason_gate.py BANK_BUILD 0.3.0
```

The first two steps resume the active encoder and retain the paired bank and
router. The final step assigns a candidate number and runs live comparisons.
An older version, tie, any tracked loss, slower median, or fewer completed or
correct generations blocks promotion. Each form must improve at least one
unassisted cognitive measure by four raw points. This engineering threshold
does not establish statistical significance. Rejected versions cannot be
selected from the release history. The serialized release action verifies the
current parent before atomically replacing the pointer. Never reuse a version.
