# CPU story induction experiment

This opt-in research adapter sits after the registered 0.13.0 choice reader.
It learns from the English bAbI training split. It has no runtime dependency on
Hermes, a GPU or the evaluation keys. Native chat and the release registry stay
unchanged.

For a supervised question, the trainer replaces the requested value and terms
shared between the question and its supporting facts with variables. A second
supporting fact must introduce an intermediate binding. Repeated copies of the
same observation count once. Retained rules require four distinct assignments
and at least three values for each variable. The artifact contains patterns and
support counts. Some literal words remain, so the training data must be public.

At inference the adapter considers only previously unbound binary questions.
It matches the question and one or two supporting facts before looking at the
choices. Conflicting solutions, uncertain language, later updates involving a
bound entity, and duplicate or missing options receive no new vote. Limits
include 512 projections, 12 facts and 1,024 attempted fact assignments per
question. Literal wording and exact variable identity limit transfer. A novel
name in a familiar sentence does not demonstrate a new reasoning ability.

## Reproduction

Run at repository root with the original private research artifacts available.
The pinned training archive lives at `build/ariaes/r26/corpus.tar.gz`. The prior
external inputs are required only to remove earlier test stems. Use the new
directory printed by the form preparation command as FORM. The scorer checks
the frozen input hash, answer order, Hermes model and CPU worker identities.

```sh
umask 077
export OMP_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 VECLIB_MAXIMUM_THREADS=1
./build-kit run python3 -Bu LLM/bench/index_resolution.py
./build-kit run python3 -Bu -m unittest discover -s LLM -p test_story_induction.py
./build-kit run python3 -Bu -m unittest discover -s LLM/bench -p test_qa28.py
./build-kit run python3 -Bu LLM/bench/qa28_compare.py LLM/runs/*-76537/external/inputs.json
# Set FORM to the directory printed above before running the following commands.
./build-kit run python3 -Bu tools/ogci/run.py "${FORM:?}/inputs.json" "$FORM/Hermes.json" Hermes --gguf model-cache/Hermes-3-Llama-3.2-3B.Q4_K_M.gguf --cpu build/ariaes/ogci/cpu-f32 --width 32 --threads 4
./build-kit run python3 -Bu LLM/bench/qa28_compare.py "$FORM" --hermes "$FORM/Hermes.json"
```

Each of 20 tasks contributes 20 distinct test stories of at most 460 characters,
excluding exact matches with training and earlier external stems. A different
answer from the same task supplies the distractor. Present each pair in both
orders, shuffled. Count one success only if both are right. Report raw accuracy,
coverage, single-support ablation, paired differences by task, bootstrap
intervals and Holm-adjusted sign-flip tests. These are adapted research probes.
Similar templates occur across splits, and the two readers have different
abstention policies. Whole-process peak RSS counters are cumulative within the
Ariaes run. Use isolated measurements for resource claims. The legacy
human-reference index and its scoring rules are independent of these outcomes.
