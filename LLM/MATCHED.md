# Ariaes Core 500M · matched CPU comparison

This experiment compares two modes of the **same** neural checkpoint with
Hermes 3 Llama 3.2 3B Q4_K_M. It leaves the OS assistant and the chat default
unchanged. The opt-in CLI is `./LLM/ariaes --recall --stats`. Run
`./LLM/ariaes --recall-dense` to omit the specialist bank.

## Assessment

[Before training](bench/results/matched/before.json) and
[after training](bench/results/matched/after.json) use the exact same 576
candidate prompts in the same order. The [question set](bench/matched.py)
retains the previous three whole-item exclusions (indices 0, 2 and 19).
It recomputes the volunteer distribution for the remaining items. Every
mode uses independent prompts and the same scoring rule. See the
[original cohorts and scoring](HUMAN.md). The separate word-pair study
does not contribute to the combined rank.

* Unassisted Ariaes scores each candidate using the native model's A minus B
  logits. Unsupported prompts contribute zero support. None are dropped.
* Assisted Ariaes uses signed support from the local Relations library when
  available. Otherwise it uses that exact neural margin. The library answers
  76 of the 576 probes, including all 48 sequence probes. The relative scale
  of tool and model margins can affect which word pair wins.
* [Hermes](bench/results/matched/hermes.json) ran locally on CPU before
  training. Its recorded logits are reused after checking the ordered prompt
  digest. Neither trainer imports assessment data, Hermes outputs or answer keys.

The rank is an experimental comparison with 3,194 volunteers, scaled to a mean
of 100 and standard deviation of 15. These were adapted from visual and timed
tasks into text with visible sequences. They cannot establish human IQ. Even
the highest observed volunteer total has a conservative lower rank bound below
the 145 threshold. Scores above the observed range are flagged rather than
extrapolated. A constant response on any primary section also fails the gate.

## Training and reproducibility

The [continued backbone](artifacts/recall/training.json) starts from the
[previous CPU checkpoint](COGNITION.md). It preserves existing token identities
by spelling, adds 75 entries and replays older tasks. Thirty new synonym
chains teach adjacent links. The model learns to compare symbols in lists
with repeated distractors, including 24,000 new binary examples. Two attention
heads receive auxiliary losses during training only. One learns to match the
query at each position. The other retrieves a matching position or attends to
the start marker when none exists. There is no sequence lookup in neural inference.

The [sparse bank](artifacts/recall/core.json) updates both matrices in all
512 experts and calibrates a single gain. These weights are sparse. At most
one branch runs per generated token. The large banks stay local in
`LLM/runs/<bank.id>/core.bin`. The repository stores their paired hashes,
small shared weights and manifests. Set `ARIAES_COGNITIVE_BANK` and
`ARIAES_RECALL_BANK` to the corresponding files if stored elsewhere.

With the original parent bank and the local study archives available, run
from the repository root. Substitute the printed backbone run ID in step two.

```sh
./build-kit run python3 -u LLM/cognition.py --recall
./build-kit run python3 -u LLM/cognitive_bank.py "$BACKBONE_ID" --recall
```

For a new checkpoint, copy its ariaes.bin and training.json and the bank's
bank.id, core.json and core.sha256 into LLM/artifacts/recall before rebuilding.
To reproduce the comparison on the recorded checkpoints, use the commands below.
Add `--live` to the baseline or transfer command to regenerate the corresponding
Hermes reference with the local GGUF, GGUF reader and ariaes-compare binary.
Results go to a new directory under LLM/runs on each invocation.

```sh
./build-kit run cargo build --offline --release --manifest-path LLM/Cargo.toml --bin ariaes
./build-kit run python3 -u LLM/bench/matched.py cognitive
./build-kit run python3 -u LLM/bench/matched.py recall
./build-kit run python3 -u LLM/bench/recall_transfer.py
./build-kit run python3 LLM/bench/test_matched.py
```

## Recorded results

| Mode | Verbal /21 | Rotation /26 | Visible sequence /26 | Total /73 | Scaled rank | Scaled without sequence | Word pairs /44 |
|---|---:|---:|---:|---:|---:|---:|---:|
| Ariaes before, unassisted | −1 | 0 | 6 | 5 | 55.20 | 55.20 | −1.40 |
| Ariaes after, unassisted | −2 | 0 | 25 | 23 | 72.56 | 54.06 | −0.05 |
| Ariaes before, assisted | 9 | 0 | 26 | 35 | 87.69 | 76.65 | 11.60 |
| Ariaes after, assisted | 7 | 0 | 26 | 33 | 85.35 | 72.07 | 12.95 |
| Hermes 3B | 18 | 4 | 10 | 32 | 84.12 | 95.66 | 23.30 |

These are net points. An incorrect selection costs a point on the main
assessment. In the independent study a wrong pair costs 0.35. The unassisted
checkpoint skipped 40 of the 44 pair questions, getting one right and three
wrong. Assisted Ariaes skipped 27, getting 14 right and three wrong. Hermes
skipped 18, getting 24 right and two wrong.

The improvement is concentrated in visible sequence membership. The assisted
path already solved those items, so its verbal regression lowers its overall
result. The one-point assisted lead over Hermes disappears when sequence
items are removed. Neither model discriminates rotations. Ariaes abstains on
all 48 raster probes and Hermes marks every candidate positive. The prior
checkpoint is retained. This panel informed the choice of training tasks and
is a development measure even though the prompts are excluded from training.

The 500,411,264 parameters comprise 1,223,552 shared weights, 65,536 router
coordinates and 499,122,176 specialist weights. Training used four CPU threads
for 2,800 shared steps (2,601,942 token presentations), then 715,865
supervised positions for specialist training. Peak resident memory as reported
by the two processes was approximately 632 MiB and 1,632 MiB respectively.

## Transfer checks

The [transfer report](bench/results/matched/transfer.json) scores both models
on the same contrasts. The [new Hermes run](bench/results/matched/transfer-hermes.json)
covers 252 new probes. The 304 older probes use their original verified Hermes
logits. All 1,132 prompts across the three assessments are distinct after
normalization and absent from training and calibration. The new tasks test
constructed variations within the curriculum. They do not sample general
knowledge or establish independence of underlying concepts.

| Test | Before neural | After neural | Before assisted | After assisted | Hermes |
|---|---:|---:|---:|---:|---:|
| New synonym endpoints /60 | 6 | 40 | 6 | 40 | 45 |
| Short repeated lists /64 | 35 | 64 | 64 | 64 | 33 |
| Longer lists, 26–32 items /64 | 33 | 62 | 64 | 64 | 32 |
| Alternate wording /64 | 30 | 40 | 30 | 40 | 33 |
| **New total /252** | **104** | **206** | **164** | **208** | **143** |
| Both sides correct /126 | 6 | 80 | 66 | 82 | 18 |
| **Previous total /304** | **176** | **205** | **176** | **205** | **193** |

On the previous set, unassisted Ariaes improved on reverse synonyms (55 to 60),
one-turn navigation (23 to 30) and longer sequences (33 to 55). Three-turn
navigation stayed at 34/64. Locating unfamiliar names fell from 31 to 26/64.
These are forced A/B decisions. When asked to actually finish generating an
answer, the native unassisted decoder returned the correct class on 184/252
new probes (previously 30) and 127/304 prior probes (previously 77).
Only one specialist call occurred per set in the new model's generation check.
Most of the observed ability therefore resides in the small shared network.
Hermes was evaluated on candidate logits only.
