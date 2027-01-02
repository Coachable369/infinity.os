# Ariaes semantic reader · CPU research profile

Use the opt-in host reader from the repository root.

```sh
./build-kit run LLM/ariaes --semantic --json 'Tara was preceded by Alys. Alys followed Yen. Did Yen precede Tara?'
./build-kit run LLM/ariaes --semantic --inspect 'Wood has 4 flasks. Each flask holds 12 drops. How many drops are there? A) 48 B) 12 Answer A or B.'
./build-kit run LLM/ariaes --semantic --conversation
```

Enter one statement or question per line in conversation mode. Use `/topic name` to isolate observations, `/reset` to clear them and `/quit` to exit. Use `--amhr` instead of `--semantic` to run the previous host profile. The promoted model, tokenizer and registered reader are unchanged.

## Decision contract

* On binary requests the reader retains every previous nonzero margin. For a zero margin it compiles the stem separately and matches the resulting value to exactly one option. Duplicate or absent matches receive no new vote. Look for `semantic.reason`, `kind`, `support`, `value` and `evidence` in the JSON record. A positive margin votes for A. An unchanged earlier decision may still be wrong.
* On open questions it tries a bounded scene first. A recognized conflict, missing premise or tie can request clarification. Unsupported cases fall back to the previous reader. Retention of binary margins does not imply identical open responses.
* Scoped names, explicit local definitions and authenticated ALI vocabulary preserve identities outside the native vocabulary. A local declaration cannot replace a verified meaning or persist to the journal. Scope is limited to the current request or topic. The new layer accepts ASCII text up to 1,536 characters, twelve fact clauses and eight relation edges. It abstains from unsupported compositions. No untrusted Python or expression evaluation occurs.
* Two sparse classifiers distinguish predicate direction and count changes. Their scores describe phrase classification, not final correctness. ARD closes typed paths. Additional symbolic operations cover finite implications with explicit exceptions, projections, movement and possession, quantity conversions, reversible affine chains and list edits. This is a limited grammar. There is no general knowledge acquisition or unconstrained pronoun resolution.

## Verification and replication

```sh
./build-kit run python3 -Bu -m unittest discover -s LLM -p test_semantic_reader.py
./build-kit run python3 -Bu LLM/bench/qa26_fit.py
./build-kit run python3 -Bu LLM/bench/qa26_history.py
```

Training emits an isolated data file under the build ID. It never installs results. The reader requires the pinned SHA-256 in `semantic_roles.py`. The historical audit requires the retained private model and assessment runs. Compare new margins, retention, timing and `perf_gate` separately. Inspect the full report before considering promotion.

For a frozen [OGCI](../tools/ogci/README.md) directory, supply the same inputs to both modes with fresh output filenames. Run its original scorer with the original commitment and all matched model response files.

```sh
./build-kit run python3 -Bu tools/ogci/observe.py "$FORM/inputs.json" "$FORM/Candidate.json" Candidate --ariaes semantic
./build-kit run python3 -Bu tools/ogci/observe.py "$FORM/inputs.json" "$FORM/Literal.json" Literal --ariaes semantic-literal
```

The literal comparison disables the two new learned projections and retains the original reader and symbolic operations. The decision counters cover binary inputs across the supplied file, including any validation and reversal rows. Use the scorer for final-only accuracy and report abstentions. Counts of operations using learned features do not measure causal improvements.
