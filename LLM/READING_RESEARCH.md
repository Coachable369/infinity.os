# CPU language and unfamiliar-story experiment

This optional host reader preserves the 0.13.0 reader and the previous
[story projections](STORY_RESEARCH.md). It only offers a new choice on an
abstention. The native chatbot, specialist bank and release registry remain
unchanged. The trained artifact contains no executable model code.

## What a decision means

- Explicit premise and claim requests use a supervised binary classifier.
  It estimates support for a claim. A negative decision includes both
  contradiction and insufficient support. Hashed features capture alignment,
  polarity, argument order and new terms. The classifier has 131,072 weights
  and one calibration temperature. Estimates within 0.15 of 0.5 abstain.
- Short stories track participants, transfers, time and possible locations in
  a request-local state. The reader can also check relative positions on a
  unit grid. It rejects incomplete time axes and many ambiguous references.
  The parser assumes discrete moves, closed inventories and simple clauses.
  These restrictions limit its use on open-ended prose.
- Membership requests use positive noun ancestry in the pinned WordNet
  archive. A missing edge supplies no negative evidence. Multiple senses can
  still cause false associations.
- The local CLI uses the full chain on binary choices. Standalone questions
  inspect the new reasoning operations directly. Neither mode updates user
  memory. A null result means no supported decision.

## Reproducibility

Run from the project root on a research checkout with its registered readers,
CPU workers and immutable historical run directories. All run directories are
private and created by the build kit. Substitute the printed directories for
FORM, FIT, COMPARE and HISTORY after their respective commands. The CLI
requires only the runtime assets and output projections, with no benchmark
questions or keys. Use one question per line.

Inputs include the original English bAbI archive at
`build/orbit/r26/corpus.tar.gz`, WordNet at `build/orbit/wordnet.zip`,
the pinned Parquet files in `bench/language12.py` and the
[Stanford NLI test split](https://huggingface.co/datasets/stanfordnlp/snli/tree/cdb5c3d5eed6ead6e5a341c8e56e669bb666725b/plain_text)
at `build/orbit/snli-test.parquet`. Put the MGKT, FSIQ 0.1 and VIQT zip
archives from [OpenPsychometrics](https://openpsychometrics.org/_rawdata/)
in `build/orbit/human/`. Checksums are enforced before use. No model or
dataset is fetched at inference time.

```sh
umask 077
export OMP_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 VECLIB_MAXIMUM_THREADS=1
./build-kit run python3 -Bu LLM/bench/qa29_freeze.py
./build-kit run python3 -Bu tools/ogci/run.py "$FORM/inputs.json" "$FORM/Hermes.json" Hermes --gguf model-cache/Hermes-3-Llama-3.2-3B.Q4_K_M.gguf --cpu build/orbit/ogci/cpu-f32 --width 32 --threads 4
./build-kit run python3 -Bu LLM/bench/qa29_train.py
PIN=$(shasum -a 256 "$FIT/language.bin" | cut -d' ' -f1)
./build-kit run python3 -Bu LLM/bench/qa29_run.py compare "$FORM" "$FIT/language.bin" "$PIN"
./build-kit run python3 -Bu LLM/bench/qa29_run.py history "$FORM" "$FIT/language.bin" "$PIN"
./build-kit run python3 -Bu LLM/bench/qa29_retention.py "$FIT/language.bin" "$PIN"
./build-kit run python3 -Bu LLM/bench/qa29_difficulty.py "$HISTORY"
./build-kit run python3 -Bu -m unittest discover -s LLM -p 'test_reading*.py'
./build-kit run python3 -Bu -m unittest discover -s LLM/bench -p 'test_reading*.py'
./build-kit run python3 -Bu -m unittest discover -s LLM/bench -p 'test_qa29.py'
printf '%s\n' 'Jo entered Cove. Jo sailed to Bay. Where is Jo? A) Bay B) Cove Answer A or B.' | ./build-kit run python3 -Bu LLM/reading_cli.py "$FIT/language.bin" "$COMPARE/projections.json"
```

## Interpretation and gates

The evaluation freezes a balanced binary entailment form with 160 unique
premises outside train and validation, and 160 stories sampled across 20
families after removing normalized training and prior story matches. Both
answer orders must be correct. The analysis resamples premises or whole
story families and applies Holm adjustment to three comparisons per panel.
Items are held out, but the domains and some linguistic templates are familiar.
Public task exposure in Hermes pretraining is unknown. Compare raw decisions
and abstentions as well as paired accuracy.

The harder knowledge form selects half of the 32 categories using one quarter
of human records and ranks net credit on the other three quarters. The
archive awards +1 for a correct selection, −1 for an incorrect selection and
zero for omission. Models see individual binary prompts. Humans could see
the list. Modality differences and self-selection limit interpretation.
Secondary difficult subsets use the original exclusions, fresh respondent
partitions and previously seen questions. Keep all three cohorts separate.
The 165 resolution diagnostic evaluates the most optimistic lower Wilson
bound at the target percentile. It never extrapolates IQ from benchmark scores.

The historical replay checks every signed margin against the promoted reader.
Its inherited gain field compares with 0.12.0. Measure this experiment's
increment separately against 0.13.0. The wider retention replay rejects
changes to prior answers, newly wrong choices and unscored changes. Keep the
experimental reader separate until gains transfer to broader problems and
all promotion criteria pass.
