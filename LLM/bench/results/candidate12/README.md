# Ariaes 0.12.0 research comparison

**Promotion withheld.** The paired development index rose from 124.00 to
127.02 on a repeated volunteer panel. The required minimum is 134.00 and
the auxiliary pair score fell from 34.65 to 34.30 in both modes. This is
a diagnostic with Python assistance, including in the mode labeled
`unassisted` (meaning no additional Relations support). It does not establish
a human IQ. The full four-form promotion gate was not run after these failures.
0.11.0 remains active. No backbone, bank or optimizer was replaced.

| CPU trial | 0.11.0 | Experimental | Hermes 3 3B Q4 |
|---|---:|---:|---:|
| Verb similarity, clear contrasts | 536/768 | 675/768 | 525/768 |
| No direct lexical edge, subset | 217/353 | 310/353 | 278/353 |
| Both words new to readout training, subset | 123/178 | 153/178 | 123/178 |
| Closer verb contrasts | 107/192 | 134/192 | 103/192 |
| Older verbal forms | 131/192 | 164/192 | 145/192 |
| Older semantic forms | 59/96 | 85/96 | 74/96 |
| Conditional dependencies | 62/128 | 128/128 | 66/128 |
| Causal alternatives | 0/100 | 48/100 then 53/100 | 91/100 |
| Physical commonsense | 0/192 | 105/192 | 133/192 |

The first comparison is [locked](../simverb-v1.json). The nine-coefficient
readout in [head.json](head.json) uses frozen embeddings and dictionary
neighborhoods. Training used 261 of the original 262 eligible development
pairs after an audit found one pair shared with an older auxiliary panel.
[Study](study.json) contains the corrected results. Training exposure in
the underlying word vectors and Hermes is unknown. Related items can share
words, so paired p-values are descriptive. This is binary discrimination,
not free conversation.

[Transfer](transfer.json) includes two scenario labels with the same grammar.
A native parser combines learned intersection and symbolic propagation.
A second seed produced 128/128 in a replay test. This measures structural
transfer only. The parent returned zero non-tied answers on causal alternatives
and one on physical commonsense. Ties count as failures. The second causal
readout was selected by five-fold validation on 400 training items. Its
[physical transfer](physical.json) was measured without training on PIQA.
Neither result clearly beats chance. Abstention differences inflate gains.

[Visual timings](visual.json) compare 48 resident requests, one warmup and
identical scores across both 0.11.0 runtimes. Median fell from 130.05 to
63.67 ms, p95 from 435.15 to 190.82 ms. The older 0.10.0 median was 29.82 ms.
The session helper completed 13/16 existing turns and passed ten additional
scripted turns. Three open-ended prompts still failed. The simplification
helper uses phrase substitutions and example fallback. No human naturalness
study was performed.

## Replay

Run from repository root. The 0.11.0 checkpoint, CPU tools, SimLex, historical
panel archives and Python dependencies are required. Fetch the [SimVerb archive](https://api.repository.cam.ac.uk/server/api/core/bitstreams/8b6bfa68-4256-4e2d-9d06-628748b2daea/content)
(Gerz et al., 2016, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/),
adapted to binary contrasts), [COPA validation](https://huggingface.co/datasets/aps/super_glue/resolve/main/copa/validation-00000-of-00001.parquet),
[COPA train](https://huggingface.co/datasets/aps/super_glue/resolve/main/copa/train-00000-of-00001.parquet)
and [PIQA validation](https://huggingface.co/api/datasets/lighteval/piqa/parquet/plain_text/validation/0.parquet)
into build/ariaes as simverb.zip, copa.parquet, copa-train.parquet and piqa.parquet.
The runners check hashes. The latency comparison requires the pre-change
assess executable at build/ariaes/assess-011 from ce102273.

```sh
./build-kit run cargo build --offline --release --manifest-path LLM/Cargo.toml --bin ariaes --bin assess
./build-kit run python3 -Bu LLM/bench/test_candidate12.py -v
./build-kit run python3 -Bu LLM/bench/index12.py
./build-kit run python3 -Bu LLM/bench/visual12.py
./build-kit run LLM/ariaes --experimental-similarity speak talk
```

For a new full measurement, run simverb.py reference, then verbal_study.py
with the reference run ID. Run transfer12.py 10492242636207015294, then
measure12.py with that run ID and the verbal study ID. Run cross_domain.py
with the transfer12 reference ID. Use the Python build-kit prefix above for
each. The exact locks, run IDs and machine-readable results are preserved
alongside this file. A fresh seed is required for a future blind claim.
