# Ariaes • Adaptive Metacognition and Hypothesis Refinement

The experimental local CPU reader is opt-in. The default reader, the registered
model and the underlying tokenizer stay unchanged. The study runs on the host
with the existing pinned workers and research assets.

```sh
./build-kit run LLM/ariaes --amhr --inspect 'Sand follows Clay. Clay follows Rain. What is the order?'
./build-kit run LLM/ariaes --amhr --json 'Sand follows Clay. Clay follows Rain. What is the order? A) Clay Sand Rain B) Rain Clay Sand Answer A or B.'
./build-kit run LLM/ariaes --amhr --conversation
```

Use `/topic name` to select a topic, `/reset` to clear the session and `/quit` to
exit. Use `--amhr-v1` to replay the first unpromoted Milestone 7 reader,
or `--aca` for Milestone 6. The
inherited `--legacy` flag selects the older semantic reader.

## Experimental continuation

```sh
./build-kit run LLM/ariaes --amhr --json --inspect 'Pim is powered by Nel. Is it established that Nel feeds Pim? A) Yes B) No Answer A or B.'
```

The continuation checks source spans for distinct unknowns before matching
choices. It can retry an unbound question once with explicit units normalized.
For scoped evidence questions about named entities a separate sparse classifier
proposes a predicate and direction. Verified private vocabulary takes priority.
A dispute prevents that reader from certifying a meaning. Only a supported
direction with no competing reverse proof authorizes a binary intervention.
Unmatched or duplicate labels cannot receive a proof vote. A rejected proposal
can still leave a prior reader's answer in place. Inspect `revision.claim`,
`revision.prior` and `revision.changed` separately. An input risk flag
signals a need for verification and is not a prediction that the answer is wrong.

In conversation the continuation can hold up to eight simple named statements
per topic for follow-up evidence questions. These premises expire with the
session and do not update the authenticated vocabulary. The conversational
reader and batch proof engine are host experiments. Their existence does not
change the OS runtime, registered reader, or model.

The development fit in `bench/qa23_fit.py` writes a new run. It cannot replace
the pinned artifact. The comparison tools require the local frozen research
runs. Run each through `./build-kit run python3 -Bu LLM/bench/<script>`.
`qa23_eval.py` compares matched choices and proof stability,
`qa23_history.py` checks the previous candidate row by row, and
`qa23_learning.py` tests verified vocabulary in a disposable profile.
`qa23_decision.py` consumes the history, evaluation, learning, CLI, regression
and suite run IDs in that order. It records vetoes without release authority.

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
