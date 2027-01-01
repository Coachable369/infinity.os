# Orbit • Adaptive Metacognition and Hypothesis Refinement

The experimental local CPU reader is opt-in. The default reader, the registered
model and the underlying tokenizer stay unchanged. The study runs on the host
with the existing pinned workers and research assets.

```sh
./build-kit run LLM/orbit --amhr --inspect 'Sand follows Clay. Clay follows Rain. What is the order?'
./build-kit run LLM/orbit --amhr --json 'Sand follows Clay. Clay follows Rain. What is the order? A) Clay Sand Rain B) Rain Clay Sand Answer A or B.'
./build-kit run LLM/orbit --amhr --conversation
```

Use `/topic name` to select a topic, `/reset` to clear the session and `/quit` to
exit. For the preceding interpreter use `--aca` instead of `--amhr`. The
inherited `--legacy` flag selects the older semantic reader.

## Decision contract

1. Separate the stem from both choices. Keep unknown spellings and offsets for
   this request only. A bounded parser attempts an order graph, implication
   system, directed correspondence, planar transformation, affine iteration or
   binary transition model. Unrecognized problems retain the previous path.
2. Construct a local hypothesis. Use a pinned development estimate of initial
   reliability, likely improvement and conditional verification accuracy.
   Missing proof requires composition even with adverse feedback. Counterfactual
   branches can identify sensitivity but can never authorize a vote.
3. Check the result and require exactly one matching choice. An unresolved
   typed problem can request clarification. Advisory ACF review uses anonymous
   nodes and edges. Identical advisory calls share at most 128 entries within
   one batch. The proof and choice comparison always run separately.
4. The `amhr` trace records scope, proof, hypotheses, uncertainty, review work,
   parent margin and final intervention when applicable. A margin is a signed
   decision score, not a probability. Inspector output may contain user input.
   Keep it private.

## Learning and scope

The reader has read-only access to an explicitly authorized DAM profile.
A verifier must establish actual improvement against an independent outcome
before signing a proposed procedural update. The reader cannot sign its own
output. The context contains the operation and local evidence state, excluding
names and answers. Reopen the reader after any profile revision. Fit and
benchmark scripts write separate research runs and do not replace the pinned
policy or register a new model.

The grammar handles a bounded subset of ASCII prose. Unknown identifiers are
usable as variables. New predicate meanings, arbitrary causal explanations and
open-ended analogies remain research work. The calibrated values apply to the
generated development distribution. Fixed-rule controls can solve the same
typed tasks. Review performance on unrelated language before relying on them.
