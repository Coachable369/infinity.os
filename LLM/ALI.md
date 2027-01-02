# Ariaes experimental language reader

Use this CPU-only research profile from the repository root with the existing local Ariaes assets and pinned CPU workers. The promoted profile and its weights stay separate.

```sh
./build-kit run LLM/ariaes --ali --conversation --json
./build-kit run LLM/ariaes --ali --choice 'Fia is faster than Tom. Is Tom faster than Fia? A) Yes B) No Answer A or B.'
./build-kit run LLM/ariaes --ali --legacy 'Fia is faster than Tom. Is Tom faster than Fia? A) Yes B) No Answer A or B.'
```

Enter one turn per line. Use `/topic travel` to switch or restore a named context, `/reset` to discard session state, and `/quit` to exit. Use `/sense glaven means faster` to inspect a provisional interpretation or `/compare fast quick` to inspect lexical evidence. An ordinary statement never authorizes a persistent update. Treat inspector results and diagnostic traces as user data.

The CLI loads no user data by default. A trusted caller can pass `--profile PRIVATE_DIRECTORY USER --key-fd FD --domain language` with an inherited descriptor above 2 containing the 32-byte private DAM grant. Never put keys in commands or transcripts. Use a directory owned by the user with mode 0700. The CLI requests only read rights on an existing authenticated namespace. Reopen after a revision change. The storage engine authenticates records and relies on local file permissions for confidentiality.

## Learning and verification

The host constructs data-only proposals with `ali_vocab.proposal`. The evidence verifier signs a bounded set of independently checked observations for the intended user and current revision using `dam_learning.attest`. The host commits through `Learner.learn` only with its own regression guard. Keep signing, sharing and storage keys independent. Use the existing `Learner.export`, `receive` and `rollback` methods for scoped transfer and recovery. The benchmark's synthetic verifier and size guard are fixtures only. Never enable them in a live user profile.

The overlay maps lexical expressions to a finite versioned inventory. An exact verified interpretation takes precedence over inflection. Contested meanings abstain. Each session owns its typed state. Explicit topics are bounded at eight, discourse at 32 turns, 64 entities and 96 relations or samples. Structured choice inputs use a prior margin when available. A trace lists attempted verification, any candidate and the final decision separately. A specialist or bridge call indicates execution only. The graph checks the conclusion independently. Plain chat can fall back to the native worker. Unsupported input or an ambiguous graph may require clarification.

## Reproduction

The experiment relies on local frozen model banks, dictionary, prior research runs, and private host-side evaluation artifacts. These are deliberately excluded from Git. The ALI binding head uses the pinned run in `ali_language.py`. Regenerate numerical replicas with `./build-kit run python3 -Bu LLM/bench/qa19_train.py` and verify the model digests before use. No command below registers or promotes a model.

Run each line separately. Substitute the numeric suffix of each matching run directory for the uppercase variables.

```sh
./build-kit run python3 -Bu LLM/bench/qa19_learn.py
./build-kit run python3 -Bu LLM/bench/qa19_eval.py --hermes
./build-kit run python3 -Bu LLM/bench/qa19_eval.py HERMES
./build-kit run python3 -Bu LLM/bench/qa19_cli.py
./build-kit run python3 -Bu LLM/bench/qa19_regression.py
./build-kit run python3 -Bu LLM/bench/qa19_summary.py EVALUATION REGRESSION LEARNING HERMES
./build-kit run python3 -Bu LLM/bench/qa19_sensitivity.py
./build-kit run python3 -Bu LLM/bench/qa19_oracle.py
```

The historical gate deliberately fails on any margin drift and on excessive single-request overhead. New assessments also require paired evidence across constructions and no regression. Keep exploratory variants separate from locked evaluations.
