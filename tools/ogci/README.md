# Ariaes General Cognitive Index v1

OGCI measures performance under a fixed interface. It does not estimate IQ. This is an internally authored, reproducible holdout with a separate public diagnostic set. The baseline is the frozen Milestone 7 continuation. No registered model, tokenizer, prior score, solver or training code is edited. The public generator and keys make this a regression benchmark after disclosure. Reserve new families under independent custody for future claims.

## Design and scoring

The original lock is `ogci-v1.lock.json`, SHA-256 `dc22aaa78abfe0ac501e09c6074abefc7e1b890c9166eaa1841e07b2851f36ab`. It commits to the generator, scorer, segregation, keys, prompts, seed pair and external sources. Each faculty contributes 1/12. Four families per faculty, 50 items per family, 25 per seed and ten per difficulty tier. Positions balance within each family. OGCI equals 100 × total hits / 2,400. No penalty adjustment for guessing. Always report coverage, both-orders accuracy and a fixed-label baseline (50%) alongside this score. A reader that abstains frequently can fall far below chance. The first and last digits of the index have no psychometric significance.

| Faculty | Task families |
|---|---|
| Fluid | Machine composition, toggles, exchange, inversion |
| Verbal | Denial, quantifiers, corrections, role entailment |
| Abstract | Alternation, symmetry, slot permutations, difference matching |
| Quantitative | Remainders, discounts, rates, means |
| Spatial | Turns, offsets, reflections, painted cubes |
| Working memory | Visible list indexing, update, reversal, queue interleaving |
| Causal | Intervention, common causes, chains, necessary conditions |
| Physical | Leverage, buoyancy, heat, shadows |
| Associative | Role analogy, joins, common neighbors, link direction |
| Generalization | New codes, rule transfer, recurrence, modular conventions |
| Experiential | In-context definitions, corrections, exceptions, verified examples |
| Metacognitive | Missing evidence, contradictions, critique, uncertainty |

Only the 2,400 final rows contribute. The 120 protocol-development copies and 120 validation suffix tasks are distinct from final tasks but each uses one very narrow construction. Validation alone estimates accuracy by absolute binary margin (zero maps to zero, then bounds 0.25, 1, 3, infinity with Beta(1,1) smoothing). Final Brier and weighted absolute calibration error evaluate predicted **credit**, including abstentions. Their distribution is poorly matched to the calibration set. Score 240 reversed versions separately. A sign change under reversal preserves the choice. Report both-correct to rule out consistent wrong choices. Nominal difficulty weighting gives levels 1–5 linear weights. Increasing ranges, sequence length and distractors do not guarantee monotonic difficulty.

Public items are length-filtered diagnostic samples. WinoGrande, ARC-Challenge, HellaSwag and MMLU-Pro use 24 each with one distractor. GSM8K uses 12 exact numeric responses. ARC-AGI uses one serialized output grid. Open scoring strips surrounding whitespace, trailing periods and commas. Inspect raw outputs for formatting errors. These are not official full benchmark scores. Respect upstream terms and do not distribute downloaded data. Synthetic items use nonce words, multiple phrasings and distractors. Many share latent templates. Visible working memory and in-context learning do not establish delayed recall or persistent adaptation.

## Reproduce

From the project root use a new output directory for every run. Python 3.13, NumPy 2.2.6 and PyArrow 23.0.1 were used. Outside InfinityOS, the independent bank, freezer, comparator, observer and scorer need no Ariaes runtime. The Ariaes arm requires the private checkpoint, bank and research dependencies in their original locations. Use the repository build kit for every project invocation. The fetch command only obtains public inputs. Use its offline flag for existing files.

```sh
umask 077
export OMP_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 VECLIB_MAXIMUM_THREADS=1
D=build/ariaes/replication
T=tools/ogci
PIN=dc22aaa78abfe0ac501e09c6074abefc7e1b890c9166eaa1841e07b2851f36ab
./build-kit run python3 -B $T/sources.py $D/raw
./build-kit run python3 -B $T/freeze.py $D/form --public $D/raw
cmp $D/form/lock.json $T/ogci-v1.lock.json
./build-kit run python3 -B $T/test_protocol.py
./build-kit run python3 -B $T/observe.py $D/form/inputs.json $D/form/Ariaes.json Ariaes --ariaes learned
```

For an isolated GGUF build, use the CPU-only static libraries and headers of PrismML-Eng/llama.cpp, revision ba8becbe83fc7026ead9775f9f9696b576f64417. The example uses the repository's existing macOS reference build and Accelerate. Use the equivalent CPU libraries without OGCI_BLAS and Apple flags on Linux. The adapter deliberately rejects absent chat templates, multi-token labels, or oversized batches. Reduce width if the context would overflow. Do not truncate.

```sh
R=builds/.studio-work/bonsai-fast/reference; U=$R/upstream; B=$R/build/upstream
./build-kit run /usr/bin/c++ -std=c++17 -O3 -I$U/include -I$U/ggml/include -I$U/ggml/src -DOGCI_BLAS -DGGML_BLAS_USE_ACCELERATE -DACCELERATE_NEW_LAPACK $U/ggml/src/ggml-blas/ggml-blas.cpp tools/ogci/cpu.cpp $B/src/libllama.a $B/ggml/src/libggml.a $B/ggml/src/libggml-cpu.a $B/ggml/src/libggml-base.a -framework Accelerate -o $D/cpu
export VECLIB_MAXIMUM_THREADS=4
./build-kit run python3 -B $T/observe.py $D/form/inputs.json $D/form/Hermes.json Hermes --gguf model-cache/Hermes-3-Llama-3.2-3B.Q4_K_M.gguf --cpu $D/cpu --threads 4 --width 32
./build-kit run python3 -B $T/score.py $D/form $PIN $D/report $D/form/Ariaes.json $D/form/Hermes.json
```

Repeat the observer with any CPU GGUF and unique output/model name. Pass all response files together for multiplicity correction. Only the model named Ariaes is the reference. For an independent adapter consume only inputs.json, an ordered list of [message, open-token-budget]. Return a JSON object with model, inputs (SHA-256 of raw inputs.json), predictions (ordered finite signed A-minus-B margins for budget zero, strings otherwise) and resources (optional numeric cpu in seconds, model hash, settings and measurement notes). The scorer checks alignment and commitments. It cannot attest an outside adapter's honesty. Keep keys and all labels off the inference host for independent submissions.

The CPU adapter compares first-token A and B logits after the native chat template. Open probes decode greedily to a line break, EOS or the declared cap. Ariaes uses its native signed binary reader and reset conversation for open responses. No answer repair. Groups contain independent sequence IDs and the cache clears between groups. Multiple prompts per batch amortize startup. CPU includes parent and reaped workers during model use, excludes pre-run GGUF hashing, post-run JSON export and the independent 5 ms tree observer. Observer elapsed time includes startup and hashing. RSS can double-count shared pages and miss brief peaks. Cross-runtime throughput is descriptive. No inference about joules, unique active parameters or unseen API costs.

## Statistical and learning diagnostics

Report JSON, CSV and Markdown separately from the research notebook. Percentile intervals resample whole families 10,000 times. Paired tests flip signs of family differences 10,000 times with add-one correction and Holm over all Ariaes contrasts. Detectable difference in percentage points is the approximate two-sided 80%-power threshold 2.802 × SD(paired family differences) / √48 × 100 before multiplicity. Zero observed variance cannot establish equivalence. Family correlation, limited template diversity, shared seeds and four clusters per faculty limit external validity.

- `screen.py FORM REFERENCES.json` flags normalized exact and masked duplicates plus cosine ≥0.85 for IDF-weighted word and adjacent-word sets. Supply a dictionary of named prompt lists. This screen cannot exclude all semantic equivalence or third-party training exposure.
- `subset.py FORM PIN OUT` creates a cheaper first-item-per-seed panel with both orders. Rerun with response files appended to score it. It is deliberately tier 1 only.
- `learning.py OUT --sources CURVE LANGUAGE WORDS FUNCTIONAL` consumes fresh qa14_curve, qa14_experience, qa23_learning and qa14_functional artifacts. Reopen with `learning.py OUT --checkpoint 10 --item 24`. Pair within checkpoint across 32 procedure blocks. Holm correct 35 contrasts per checkpoint. Do not assume equal difficulty across checkpoints. Recorded junction-deletion interventions are capped at ten positive examples.
- `retrieval.py WORDS OUT` reconstructs the locked 128 definitions and 256 questions, first bare then with a matching glossary entry. Run the same observer on OUT/inputs.json, then append the observer response paths to the preparation command. Both label orders must succeed. Glossary evidence is inserted in the user message while a verified Ariaes profile uses its own lookup machinery. Report these as separate access modes.
