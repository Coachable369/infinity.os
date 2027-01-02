# Ariaes Relations · CPU reasoning benchmark

Ariaes gained two correct answers on the original 32 open questions. The clearest
transfer was on longer chains and exclusion proofs. Changing the wording of
verbal and abstract problems exposed large gaps. This is an opt-in host experiment.
The 500M specialist bank, base decoder, installed OS and voice pipeline are unchanged.

## Comparison

Each cell in the first three columns is a count out of four on the same
[original prompts](bench/faculties.json). The last two counts use **200 new
questions per row**. The index is 100 × Ariaes correct / Hermes correct on the new
set. For example, 150 means 1.5 times as many correct choices. A zero denominator
gives no index. This is a relative benchmark with no human norm sample, IQ
calibration, or claim that two faculties have equal difficulty.

| Faculty | Horizon open | Relations open | Hermes open | Relations /200 | Hermes /200 | Index, Hermes = 100 |
|---|---:|---:|---:|---:|---:|---:|
| Fluid reasoning | 0 | 1 | 0 | 100 | 53 | 188.7 |
| Verbal comprehension | 0 | 0 | 3 | 159 | 167 | 95.2 |
| Visual-spatial, text only | 0 | 0 | 1 | 0 | 50 | 0.0 |
| Quantitative | 2 | 2 | 4 | 100 | 54 | 185.2 |
| Pattern recognition | 3 | 3 | 2 | 150 | 57 | 263.2 |
| Abstract reasoning | 0 | 0 | 4 | 163 | 115 | 141.7 |
| Deduction and induction | 0 | 0 | 3 | 151 | 101 | 149.5 |
| Logic and code tracing | 0 | 1 | 2 | 150 | 61 | 245.9 |
| **Total** | **5/32** | **7/32** | **19/32** | **973/1,600** | **658/1,600** | **147.9** |

The open set uses the [prior review](bench/results/horizon/faculties/review.json)
and a [new review](bench/results/relations/review.json) under the same rubric.
One reviewer knew the model names. Hermes hit the 40-token limit on 19 replies,
including 10 credited answers. Ariaes declined 24, returned one wrong value and
solved seven. The two new answers were an affine transformation and a Python trace.

The [expanded set](bench/battery.py) uses independent sessions, 1,600 distinct
prompts and four balanced answer positions per faculty. Each faculty has four
generator families of 50 trials, with shared language and operations. The families
were visible during development. Questions are correlated and some patterns admit
other continuations. Keys encode the intended continuation. This is a development
benchmark, with no basis for a human IQ estimate or a general model ranking.

The engines receive the same text. Hermes must choose its highest scoring A–D
token. Random choice averages 25%. Ariaes returns a candidate value or label.
The scorer requires an unambiguous exact match after case and space normalization.
Of 611 unscorable Ariaes responses, 544 were explicit declines. All count as misses.
Horizon lacks the four-choice interface and scored zero when given the envelope.
On the question stems alone it solved 250. That control can only work on
self-contained stems. Comparing those figures directly would exaggerate progress.

## Transfer check

After freezing the model, [120 more probes](bench/novel.py) changed the wording,
semantic categories and proof structure. Each group has 40 questions. These
results stay outside the development score. No fitting followed this check.

| Changed task | Ariaes | Hermes | Ariaes misses |
|---|---:|---:|---|
| Verbal | 11/40 | 33/40 | Declined 29, including every “contrary in meaning” question |
| Abstract | 15/40 | 21/40 | Declined all outlier and matching-pair paraphrases |
| Deductive | 40/40 | 11/40 | None on mixed directions, 5–9 entities and multi-hop exclusions |
| **Total** | **66/120** | **65/120** | **One answer separates the systems** |

The main deduction/induction result includes 150/150 order and exclusion
questions but only 1/50 tentative classifications. The transfer group checks
deduction alone. It does not establish inductive reasoning. The spatial group
uses written descriptions of rotations, reflections, displacement and painted
blocks. Ariaes did not select any spatial answer.

## Implementation and evidence

- A 32 KiB quantized classifier trained on 780 CPU examples selects a relationship
  operation. A 48,207-word index stores lexical links and noun ancestors from
  [WordNet 3.0](https://wordnet.princeton.edu/license-and-commercial-use).
  Preserve the [license](artifacts/relations/LICENSE) with the derived assets.
  Polysemy and missing word senses can produce wrong rankings.
- The optional Rust adapter also handles transitive comparisons, disjoint sets,
  integral affine rules, permutations and bounded integer expressions. It never
  executes user code. Of 973 correct answers, 723 used the adapter and 250 the
  existing decimal route. None came from free-form transformer generation.
- Ariaes Core used 252.7 MiB peak RSS and 0.021 ms median in-process time per
  trial, including declines. Hermes ran in CPU batches of up to 32 independent
  prompts using four Torch threads and the local Q4_K_M weights expanded one
  layer at a time. It took 352 seconds including launch for 67,500 input tokens.
  Those timings measure different workloads and cannot establish a chat speedup.
- The native runner verifies the Hermes file digest and supplies ChatML token IDs.
  The [native control](bench/results/relations/qualification.json) matched all
  eight preselected top choices, one per faculty. A repeat after the other seven
  gave identical native logits. This is a sample, not full numerical equivalence.
- [Metrics](bench/results/relations/metrics.json), [trials](bench/results/relations/trials.json),
  [transfer](bench/results/relations/novel.json), [open answers](bench/results/relations/relations-core.json)
  and [training provenance](artifacts/relations/training.json) preserve the measured data.
  Hermes prefill used build 20261230T225355964763Z-75417. The replay used
  20261230T230544679490Z-76344 and verified every main-set decision.

## Reproduction

From the repository root, the compact mode uses checked-in assets. Core benchmarks
require the [General bank](GENERAL.md) or its matching ARIAES_GENERAL_BANK path.
The default expanded command recomputes Ariaes and reuses recorded Hermes logits.
Use the last command to compare the generated trial IDs and scores with this revision.

```sh
./LLM/ariaes --relations --stats
./LLM/ariaes --relations-core --stats
./LLM/ariaes bench --expanded
./build-kit run python3 LLM/bench/verify_relations.py LLM/runs/<replay-build-id>
```

For fresh local Hermes inference, provide model-cache/Hermes-3-Llama-3.2-3B.Q4_K_M.gguf,
CPU Torch, NumPy and gguf-py via GGUF_PY or the existing local checkout. The
recorded run used Torch 2.10.0 and gguf-py from revision
ba8becbe83fc7026ead9775f9f9696b576f64417. The standalone control consumes
the two cache files produced by battery.py and hermes_matrix.py.

```sh
./LLM/ariaes bench --expanded --hermes
./build-kit run python3 -u LLM/bench/novel.py
./build-kit run python3 LLM/bench/battery.py
./build-kit run python3 -u LLM/bench/hermes_matrix.py build/ariaes/questions.txt build/ariaes/hermes.json
./build-kit run python3 LLM/bench/check_relations.py
```

To regenerate the adapter, save [the WordNet archive](https://raw.githubusercontent.com/nltk/nltk_data/gh-pages/packages/corpora/wordnet.zip)
at build/ariaes/wordnet.zip and run `./build-kit run python3 LLM/relations.py`.
The trainer checks the archive SHA-256 and emits new artifacts under LLM/runs.
It never reads the benchmark or overwrites the active checkpoint.
