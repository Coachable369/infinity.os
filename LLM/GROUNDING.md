# Ariaes research • Local evidence selection

**Decision.** Keep sentence retrieval opt-in for research. Keep BM25 for longer documents. Reject automatic answer generation from these results. The experiment runs locally on the development CPU. No installer, account, chat default, audio or deployed model changed.

## Try it

Use one UTF-8 source file with one passage per line. For example, save these two lines in `inventory.txt`.

    North inventory: 3.75 kg
    South inventory: 1.5 kg

    ./LLM/ariaes --grounded inventory.txt "North inventory"
    ./LLM/ariaes --grounded inventory.txt --json "sum: North inventory | South inventory"

Without a question, submit one query per line and use `/quit` to end. The local Python 3.10+ wrapper uses the standard library and a native Rust int8 worker. Each invocation indexes a single chosen file in RAM. The wrapper does not follow links mentioned in documents, execute content or send queries to a service. JSON includes one-based line numbers, original quotations and the SHA-256 of the snapshot. A match is a search result and leaves `answer` null. Addition requires two to eight distinct, uniquely labeled decimal values with one matching unit and returns a decimal string. It cannot infer units or convert them.

Limits are 2 MiB, 8,192 nonempty lines, 4,096 characters and fewer than 256 tokens per line. Format or control characters that could manipulate terminal output are rejected. The CLI requires 60% term coverage and rejects near ties. The neural path requires all rows to fit 28 words, the query to fit 14, and at most 256 eligible candidates. Otherwise it uses BM25. These conservative routing thresholds are heuristics. The compact vocabulary aliases unfamiliar words, so collisions and lost distinctions remain possible. This is an extractive research tool, with no claim of reliable entailment.

## What changed and why

| Evidence | Hypothesis and test | Decision |
|---|---|---|
| [SmolLM2](https://huggingface.co/papers/2502.02737) and [Hugging Face retrieval](https://huggingface.co/learn/cookbook/en/advanced_rag) | Large training budgets and careful data selection matter. Can a smaller local specialist use supplied facts without embedding them in the general weights? | Test evidence selection independently from general intelligence. |
| [LoRA](https://huggingface.co/docs/peft/en/developer_guides/lora), [hard negatives](https://huggingface.co/blog/train-reranker), [DPO](https://huggingface.co/docs/trl/en/dpo_trainer) | Fit query and evidence together. Compare binary supervision, adding a reference-relative pair preference loss, and adding Hermes soft targets on top. | Select supervised fusion. The pairwise loss is a binary adaptation, not a full generative DPO or RLHF run. |
| [GEPA](https://huggingface.co/papers/2507.19457) | Does prompt and score selection transfer? Use a finite search, with identical prompts per arm and validation-only selection. | Three templates and 240 model/weight combinations. No self-modifying prompts or benchmark answers at inference. |
| [RankEvolve](https://arxiv.org/html/2602.16932v1), a human-led study of AI-evolved rank functions | Adapt its weighted coverage factor to BM25. Test our own 32-term co-occurrence extension separately on unseen target papers. | Both lost on the paper-disjoint holdout. Retain as experiments. We did not replicate their full algorithm. |
| [AI Scientist-v2](https://sakana.ai/ai-scientist-first-publication/) and [PaperBench](https://arxiv.org/abs/2504.01848) | AI-generated hypotheses and paper reviews can produce useful leads. Independent reproduction, baselines and negative outcomes matter. | Record decisions and failures. Workshop review alone cannot establish a benefit to Ariaes. |
| [KV cache](https://huggingface.co/docs/transformers/en/kv_cache) | Reuse only exact shared token prefixes within a private candidate group. Bound the neural contribution to skip provably losing rows. | Native single-call early exit passed. Small external batches regressed. |

## Evidence and controls

[WikiQA](https://huggingface.co/datasets/microsoft/wiki_qa) supplies human relevance labels for candidate sentences within an article. The [training run](bench/results/grounding/training.json) froze the 1,223,552-parameter Recall backbone, trained 18,432 parameters across rank-eight attention updates, merged them and re-quantized each alternative. The 499M specialist bank was not retrained. Two epochs per arm, four CPU threads, 857 training questions, 2,038 pairs, 272 available teacher labels, 37.8 seconds total, about 481 MiB peak process RSS on the development Mac. The selected binary occupies 1,274,359 bytes. Direct semantic weight selected zero. Sparse WordNet cosine still enters the prompt along with coverage, bigram and shared-term counts.

The [locked selection](artifacts/grounding/selection.json) scored 72/126 on validation. Exclude Q2940 because its normalized question occurred earlier. The [answerable evaluation](bench/results/grounding/report.json) uses all remaining 242 answerable questions with 2,346 candidates. MRR is the mean reciprocal rank of the first correct result. Training never used the test targets. Public data may overlap earlier model training, especially for Hermes. These results do not constitute externally blind evaluation.

| Ranker | First correct / 242 | MRR | Same 40 questions |
|---|---:|---:|---:|
| Original compact Ariaes | 51 | .408 | 9 |
| Supervised adapter | 94 | .574 | 21 |
| With preference loss | 92 | .570 | 18 |
| Plus teacher distillation | 94 | .568 | 21 |
| BM25 | 104 | .612 | 17 |
| BM25 with coverage and order | 104 | .610 | 17 |
| Selected fusion | 114 | .646 | 22 |
| Hermes 3 Llama 3.2 3B Q4_K_M | — | — | 29 |

The random matched sample requires 2–12 candidates with both labels. Hermes used CPU prefill with full question and candidate text, Ariaes used compressed features. Neither received a gold label. Fusion gained 33 and lost 23 relative to BM25. The paired question bootstrap 95% interval for the difference is −2.07 to +10.33 percentage points. The estimate is promising but inconclusive.

[Actual source policy](bench/results/grounding/policy.json) includes all 390 questions without an answer. It returned 282 quotations, 72 labeled correct and 140 on unsupported questions. Two input files with unsupported controls counted as no result. BM25 with the same filtering returned 284 with 70 correct. A separate [logistic verifier](bench/results/grounding/confidence.json) fit 1,018 training results. No validation cutoff met the predeclared 80% precision on at least 20 matches. The exploratory 0.5 cutoff kept 19 correct of 46 test matches. Keep it out of the runtime. These later diagnostics reuse the test split and need independent replication.

[Scientific transfer](bench/results/grounding/transfer.json) uses [BEIR SciFact](https://huggingface.co/datasets/BeIR/scifact) and its [relevance judgments](https://huggingface.co/datasets/BeIR/scifact-qrels). Search 5,183 titles and abstracts truncated to 4,096 characters and 256 tokens, then rerank the top ten for 300 claims. The sentence model fell from BM25's 165 to 121 correct, MRR@10 .630 to .518. In a [separate experiment](bench/results/grounding/documents.json), remove evaluation targets and normalized duplicates, split the remaining training queries by cited paper, and drop crossing groups. Select on 255, freeze, evaluate on 248. The coverage and span extension scored 149 vs 148 in development and 144 vs 145 on holdout. No promotion. This measures document relevance, never the truth of a scientific claim.

## Native inference

Sort candidates by their non-neural score. With coefficient w, the contribution w × tanh(margin / 2) cannot exceed |w|. Stop when the next upper bound is strictly below the best score minus an ambiguity margin. Keep ties, preserve original row ordering, and allow rounding headroom. The cache is cleared on success and error. Only the two requested vocabulary rows are projected. No cross-user caching.

* The [prefix comparison](bench/results/grounding/report.json) saved 20,244 token positions per pass with identical scores, reducing measured worker time by 5.9% over two paired runs.
* The [first batched version](bench/results/grounding/batched.json) scored fewer candidates but took 15% longer. Moving the decision into the worker [reduced time by 17.7%](bench/results/grounding/pruning.json) against full cached scoring, 12.12 to 9.97 seconds summed across two passes each, with 4,460 vs 6,160 scored per pass. Every winner and tie decision agreed on 632 questions. These are short alternating runs including search and worker communication, excluding startup and indexing. The two speedups cannot be added or generalized to generation.
* [Fresh two-form replay](bench/results/grounding/replay.json) retained identical old scores and decisions in all three modes. Timing varied, including slower runs. No general latency improvement or IQ gain is established.

## Reproduce

Use the development dependencies in `requirements.txt`. Review the [WikiQA research terms](https://huggingface.co/datasets/microsoft/wiki_qa#licensing-information) before fetching. Research and technology development only for this experiment. The included checkpoint and score tables are results of adaptation on December 30, 2026. They do not contain the original dataset. Do not package these research artifacts for production. Re-train on a cleared corpus before considering product use.

    ./build-kit run cargo build --offline --release --manifest-path LLM/Cargo.toml --bin rank --bin assess --bin ariaes
    ./build-kit run python3 LLM/wikiqa.py fetch
    ./build-kit run python3 LLM/rank_train.py
    ./build-kit run python3 LLM/bench/grounding.py TRAINING_BUILD_ID
    ./build-kit run python3 LLM/bench/test_grounded.py
    ./build-kit run python3 LLM/bench/pruning.py
    ./build-kit run python3 LLM/bench/source_policy.py
    ./build-kit run python3 LLM/bench/confidence.py
    ./build-kit run python3 LLM/bench/transfer_search.py
    ./build-kit run python3 LLM/bench/document_search.py
    ./build-kit run python3 LLM/bench/replay_ariaes.py

Use the ID printed by training. Later probes use the committed selection. SciFact downloads pinned files on first use. The cognitive replay also needs the local paired bank from [the original assessment](STANDARD.md). To regenerate teacher scores, build `LLM/bench/Cargo.toml` through the kit, supply the local GGUF and gguf-py as in `bench/hermes_matrix.py`, and run `./build-kit run python3 LLM/wikiqa.py train 40` and the corresponding `test 40`. New runs go to `LLM/runs`. The trainer and comparator use the retained teacher tables for repeatability.

## Next falsifiable tests

1. Train the verifier on deliberately unanswerable and contradictory examples, with separate document families for training, threshold selection and confirmation. Track precision, coverage and unsupported returns together.
2. Compare an expanded tokenizer and an actual long-context backbone against the same retrieval candidates. Measure unassisted generation, factual support and multi-turn transfer separately. Keep an untouched replication set.
3. Benchmark speculative decoding only with a suitable draft model and target-token parity. Continuous batching and paged allocation need multi-session workload and isolation measurements. Neither is justified by a short, single-user ranker timing.
