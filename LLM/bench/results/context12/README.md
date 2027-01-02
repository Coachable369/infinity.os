# Ariaes 0.12.0 experimental reader

**Keep 0.11.0 promoted.** The research reader passed the ten-point development
threshold and four historical quality checks. It uses external CPU specialists
over a frozen 0.11.0 model. The native 500M checkpoint, expert bank, optimizer,
ordinary chat and installed system have not changed. Publication rejects
assessments marked experimental. Native weight isolation and generation performance
remain unproved. No inference or training uses a GPU.

## What changed the development score

| Adapted panel | 0.11.0 | Reader | Hermes 3 3B Q4 |
|---|---:|---:|---:|
| Vocabulary, net /21 | 18 | 19 | 18 |
| Shaded mental rotation, net /26 | 17 | 20 | 4 |
| Visible recognition, net /26 | 26 | 26 | 10 |
| Index | 124.00 | 135.63 | 84.12 |
| Earlier verbal contrasts /192 | 131 | 164 | 145 |
| Earlier semantic contrasts /96 | 59 | 85 | 74 |

[Replay](scores.json) and [matched historical comparison](../releases/0.11.0/comparison.json).
The +11.63 comes from one net vocabulary point and three net rotation points.
It gives no evidence that event propagation improves IQ. The four forms reuse
one development panel of 3,194 volunteers, including visible recognition.
The score excluding that section rose from 114.02 to 124.46. Auxiliary word
pairs stayed at 34.65. These are adapted research measures without a clinical
IQ interpretation. The 145 target remains open.

Correct counts and coverage were preserved across each historical form and
eight extensions. All three modes use external assistance here. The historical
label `unassisted` only means no additional Relations lookup. Ties count as
failures. Hermes used the same prompts with its own CPU scoring path. The
assessments measure restricted decisions rather than open-ended generation.

## Sentence understanding and transfer

Two 120,545-parameter heads share input features from Ariaes lexical vectors,
including unmatched words, direction, word order, quantities and negation.
[Training](fit.json) used 50,642 entailment and 12,291 event examples. The
minimum source development losses were 0.3713 at epoch 6 and 0.6248 at epoch
2 respectively. Normalized validation premises were excluded from fitting.
[Removing or shifting the premise](language.json) reduced the entailment score
from 161 to 103 or 108. That is evidence of context use on this task.

| Diagnostic | Reader | Hermes |
|---|---:|---:|
| SNLI entailment | 161/192 | 160/192 |
| RTE entailment | 112/192 | 155/192 |
| e-CARE causes and consequences | 128/192 | 138/192 |
| COPA causal alternatives | 55/100 | 91/100 |
| Original physical goals | 105/192 | 133/192 |
| Additional physical goals | 104/192 | 143/192 |
| Replication physical goals | 92/192 | 144/192 |

The native parent abstained on most of these formats. The reader retained
the previous solution scorer after the new event model failed on physical
tasks. Its decisions on these panels informed routing, so these are development
results. No training data from PIQA were used. Prior training exposure of
Hermes and the lexical vectors is unknown.

## Activation experiment

A [directed graph](story.json) contains 908,889 repeated word transitions from
78,521 stories. A premise seeds at most 32 words. Each of two rounds can
follow up to 24 links per word. Frequency adjustment, weak-signal filtering,
a 32-word frontier and exclusion of visited words limit activity. Cause queries
reverse the direction. [Offline feedback](activation.json) from 7,442 correct
training examples strengthened 29,281 links and weakened 22,962. Inference
does not change any weights. A linear head learns to combine graph evidence
and sentence features using COPA training data. This prototype uses text
features at its boundaries. Generative transformer input and output integration
remains open.

[Grouped cross-validation](activation.json) scored 228/400 with recurrence,
222 direct, 226 one hop, 216 without inhibition and 221 without reinforcement.
[Standalone transfer](ablation.json) was mixed. Capping the adjustment at
0.10 logit [changed 12 of 292 answers](influence.json) versus the neural head
alone, with seven wins and five losses. Against a similarly capped direct
scorer the graph won twice and lost three times. A temporal word association
alone cannot establish a cause.

## Frozen comparison after selection

[Fresh results](frozen.json) use 288 additional balanced questions, excluding
each previously tested normalized premise and COPA training premises. The
reader, graph, fitted heads and prompts were locked before this comparison.
This is a new sample from known datasets. It is not a new human reference panel.

| 96 questions each | Reader | Hermes |
|---|---:|---:|
| SNLI entailment | 78 | 85 |
| e-CARE cause and effect | 63 | 69 |
| PIQA physical problem solving | 45 | 71 |
| **Total /288** | **186** | **225** |

The reader answered 286/288. The promoted checkpoint answered only three
of these formats and got two right. The full event scorer improved four
decisions and lost one versus the neural head alone (60/96, paired p = 0.375).
Against direct scoring without recurrence (63/96), it won one and lost one.
This fails to establish an advantage for spreading activation. The clearest
remaining weakness is choosing actions that satisfy real physical constraints.

## CPU latency

[Serial](serial.json) joint reconstruction missed the latency gate. Each
view then ran concurrently with the other on [two CPU workers](latency.json).
The two views exchanged their strongest three shape hypotheses on disagreement.
On 48 resident comparisons with one warmup, median wall time fell from 62.71 to
51.45 ms and p95 from 187.41 to 138.97 ms versus the default mode in the same
binary. All 48 joint margins matched serial. This measures wall time on this
host, without a claim about total CPU work or ordinary conversation latency.
The default build remains serial.

## Local replay

Start with [previous requirements](../candidate12/README.md), Python 3.11+,
NumPy, PyArrow, CPU PyTorch, the pinned run artifacts under LLM/runs and local
Hermes tools. Additional Parquet inputs go under build/ariaes. Use train and
validation for [SNLI](https://huggingface.co/datasets/stanfordnlp/snli) and
[e-CARE](https://huggingface.co/datasets/12ml/e-CARE) as snli-{split}.parquet
and ecare-{split}.parquet, [RTE](https://huggingface.co/datasets/aps/super_glue)
validation as rte.parquet and [ROCStories](https://huggingface.co/datasets/mintujupally/ROCStories)
train as stories.parquet. See fit.json and story.json for input hashes.
Weights, raw datasets and the GGUF remain local.

```sh
./build-kit run cargo build --offline --release --manifest-path LLM/Cargo.toml --bin assess --features parallel-views
./build-kit run python3 -Bu LLM/bench/test_context12.py -v
./build-kit run python3 -Bu LLM/bench/replay12.py
./build-kit run python3 -Bu LLM/bench/influence12.py
./build-kit run python3 -Bu LLM/bench/joint12.py
./build-kit run python3 -Bu LLM/bench/frozen12.py
./build-kit run LLM/ariaes --experimental-context effect 'It started raining.' 'She opened an umbrella.' 'She baked bread.'
```

For a separate training experiment run language12.py reference, fit_language12.py,
score_language12.py and story12.py (both take the fit run ID), replicate12.py,
then activation12.py through the same build kit. These scripts pin the original
reference, story and fit IDs. Register new IDs in a separate experiment before
using new artifacts. The existing reader verifies its own weights and source
hashes. Do not overwrite the locked results.
