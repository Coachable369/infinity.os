# Ariaes Core cognitive continuation

Run an independent prompt locally with the new CPU checkpoint.

```sh
./LLM/ariaes --cognitive --stats 'Facing north turn left which way do I face?'
./LLM/ariaes --cognitive-dense --stats 'Another word for swift'
```

Both modes use neural generation alone. Each prompt starts with an empty cache.
The dense option uses only the shared transformer. The sparse option requires the
[paired specialist bank](artifacts/cognition/core.json) and refuses mismatched
weights. Neither mode changes the installed assistant or the default chat command.

## Training

The [backbone](artifacts/cognition/training.json) continues the project's
compressed General model. Rows shared between token dictionaries are copied by
spelling. All transformer layers, embeddings and output heads receive updates.
The first pass samples earlier tasks with probability 32%. The second pass
reserves 20% for replay and another 10% for ordering. New examples pair
each true claim with a changed false claim. A cosine loss pulls together the
adjacent members of 40 short word chains. The model sees first-to-middle and
middle-to-last relationships. The benchmark asks about the endpoints.

The second pass adds one- and two-step turns with varied clause boundaries,
object and name sequences and lengths up to 15. It continues the archived
[first backbone](bench/results/cognition/first/training.json), using a smaller
learning rate. The first 336 trials became development data once they informed
the second curriculum. A separate 304-question set checks transfer.

Each pass decompresses one parent expert at a time, updates both matrices
and checks that the packed bytes of each matrix changed. Centroids start
at their previous positions. Six iterations use only training states. The global
residual gain minimizes next-token loss on a reserved calibration sample. Earlier
generations of the backbone saw the old replay portion of that sample. The
calibration figures are teacher-forced and cannot establish transfer.

The two passes total 5,600 backbone steps with 4,011,283 token presentations.
The resulting model has 1,204,352 shared parameters, 65,536 router coordinates
and 499,122,176 specialist weights. At most one expert is read per token. The
runtime skips that read for confident predictions. A 1,959-token vocabulary
and a 112-position context still limit everyday language and image descriptions.

## Reproduction

Set `FIRST_BACKBONE_ID`, `FIRST_BANK_ID` and `BACKBONE_ID` to the run IDs
printed by the preceding training command at the corresponding steps.
Use the host dependencies in [requirements.txt](requirements.txt). Every training
step runs on four CPU threads. The checkpoint files persist on disk. Inference
and training use RAM without a GPU, cloud service or offloaded inference.

```sh
./build-kit run python3 -u LLM/cognition.py --first
./build-kit run python3 -u LLM/cognitive_bank.py "$FIRST_BACKBONE_ID" --first
export ARIAES_FIRST_BANK="$PWD/LLM/runs/${FIRST_BANK_ID}/core.bin"
./build-kit run python3 -u LLM/cognition.py
./build-kit run python3 -u LLM/cognitive_bank.py "$BACKBONE_ID"
./build-kit run cargo build --offline --release --manifest-path LLM/Cargo.toml --bin ariaes
./build-kit run cargo build --offline --release --manifest-path LLM/bench/Cargo.toml
./build-kit run python3 -u LLM/bench/cognitive.py
./build-kit run python3 -u LLM/bench/cognitive.py --fresh --live
./build-kit run python3 LLM/bench/test_cognitive.py
```

Each training command stages a separate run. Reproduce the intermediate bank
first or set `ARIAES_FIRST_BANK` to a verified existing copy. The CLI uses the
pinned backbone in
`artifacts/cognition` and looks under `LLM/runs/<bank.id>/core.bin` for the
large local bank. Set `ARIAES_COGNITIVE_BANK` to point at a reproduced bank with
the same digest. For a new checkpoint, publish its new ariaes.bin, training.json,
core.sha256, core.json and bank.id together before compiling. The General bank
is selected by `artifacts/general/core.json` or `ARIAES_GENERAL_BANK`. To rebuild
that prerequisite see [General](GENERAL.md). Large banks are excluded from Git.

The live benchmark requires the pinned Hermes GGUF, local GGUF reader and the
two [public study archives](HUMAN.md). Without `--live` the same comparison uses
the archived Hermes logits. Both options run Ariaes locally, verify the challenge
prompt digest and independently replay the existing human comparison.

## Results

The [first pass](bench/results/cognition/first/metrics.json) tied Hermes at
199/336 on the [development questions](bench/results/cognition/metrics.json).
The second pass scored 231/336. Both stages used exactly the same stored Hermes
decisions for this comparison. The [fresh comparison](bench/results/cognition/fresh/metrics.json)
uses [new local Hermes 3B Q4_K_M predictions](bench/results/cognition/fresh/hermes.json)
on identical questions with no system prompts or conversation history.
Both sets of native Ariaes margins reproduced exactly when the fresh comparison
was replayed with the archived Hermes reference.

| Fresh binary questions | Ariaes 500M | Hermes 3B |
|---|---:|---:|
| Related words in reverse order | 55/80 | 64/80 |
| One turn in new wording | 23/32 | 21/32 |
| Three successive turns | 34/64 | 38/64 |
| Lists of 16–19 letters | 33/64 | 32/64 |
| Item position with different nouns | 31/64 | 38/64 |
| Overall | 176/304 | 193/304 |
| Both answers in a contrasting pair correct | 41/152 | 47/152 |

The fresh set uses familiar concepts in new combinations. The wording, word
chains and shared stems make these correlated synthetic trials. Binary scores
compare the logits of A and B only. The unassisted dense and sparse checkpoints
made identical binary choices. Chance performance is 50%. The single-turn result
does not establish an overall spatial advantage.

In normal generation, the sparse model emitted the correct single-token class on
77/304 fresh binary prompts, with 194 abstentions. The old General model had no
capital B token and no binary instruction training, so comparing it by forced
A/B choice is undefined. On open prompts without answer options, General scored
0/40 on reference synonyms, 0/16 on right turns and 0/64 on two-turn directions.
The continued model scored 40/40, 16/16 and 31/64 respectively. The dense model
got 28/64 on two turns. These prompts reuse trained vocabulary and count only
the expected token. The original ordering, location and correction checks scored
461/462 before training, 454/462 after pass one and 462/462 after pass two.
The sparse CLI peaked at 249.4 MiB on the fresh benchmark. Its 0.41 ms median
includes declines and measures short trials only.

## Human reference

The [filtered study](bench/results/cognition/fresh/human.json) removes the
entire question if any candidate prompt also appeared in training or calibration.
Four overlaps removed two vocabulary questions and one independent word-pair
question. Scores for both models and each participant use the retained items.
The full-study histogram was independently reproduced before using the subset.
The Hermes study logits were replayed from the original checksum-matched run.

| Retained tasks | Ariaes 500M | Hermes 3B |
|---|---:|---:|
| Vocabulary, net points | −1/21 | 18/21 |
| Rotation, net points | 0/26 | 4/26 |
| Visible sequence membership, net points | 6/26 | 10/26 |
| Combined net points | 5/73 | 32/73 |
| Experimental normal score | 55.20 | 84.12 |
| Separate word-pair study | −1.40/44 | 23.30/44 |

Ariaes produced evidence for 16/40 vocabulary, 0/48 raster rotation and 48/48
sequence candidates. Vocabulary gaps and the short input format severely limit
coverage. There is no evidence of successful raster rotation. These are adapted
comparisons with 3,194 volunteers. The separate word-pair study has 12,173
respondents. Neither provides a clinical IQ. The target of 145 remains open.
Even the highest observed combined subtotal has a lower confidence bound below
the required percentile. The previous assisted score of 92.41 used Rust tools
and a different set of items, so it is not a baseline for neural training.
