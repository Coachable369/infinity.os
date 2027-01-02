# Ariaes CPU pose review

Reader 0.13.0 extends the semantic reader for binary comparisons of shaded
12 by 12 views. Use `./LLM/ariaes --promoted --choice` for registered inference.
It needs the existing local Ariaes research artifacts and pinned CPU workers.
The development commands below build and run the research adapter directly.
Rebuilding can replace the local worker. The promoted selector will reject
an unverified binary digest.

```sh
./build-kit run cargo rustc --locked --offline --release --manifest-path LLM/pose_review/Cargo.toml --target-dir build/ariaes/pose-review -- -C target-cpu=native -C codegen-units=1
./build-kit run python3 -B LLM/pose_reader.py --inspect --json
```

The second command accepts one question per line. For geometry use a direct
same-object rotation question, two whitespace-separated grids separated by
`vs`, a question mark and `A) Yes B) No.` or the reverse. Each grid has 12 rows
separated by slashes and 12 samples per row. A period means empty and x, y, z
encode increasing brightness. Other tasks follow the existing reader. The
experimental reader handles binary choices only on this path. Keep the worker
local to the machine on which it was compiled.

## Decision

The worker imports the sealed structure module into its own build directory
to reuse private camera and reconstruction routines without editing the
registered binary. For each supported image pair it computes the original
joint log overlap first. Positive decisions and mismatches at least one log
prior below zero keep their original margin. A weaker negative prompts a
half turn of both images. Only if weighted overlap exceeds one half does the
worker try the two perpendicular views. At least one must also exceed one half.
The new evidence is the weaker of the half turn and strongest perpendicular
fit. These transformed views are correlated. This is a confirmation heuristic,
not a calibrated posterior probability.

The cache holds only single-image costs and per-shape refits within a worker
invocation. Pair-dependent evidence is recomputed independently. The worker
accepts at most 16,384 pairs, prepares 32 at a time, and uses at most two CPU
lanes. Unsupported images return to the original reader. The trace reports
amortized batch cost. Measure end-to-end latency separately for individual
requests.

## Verification

```sh
./build-kit run python3 -B -m unittest discover -s LLM -p test_pose_reader.py
./build-kit run python3 -B LLM/bench/qa27_history.py
```

The second command requires the archived local study. It uses the unchanged
scorer, verifies each original fit, checks every historical and supplemental
decision and fails on a lost option even if the total rises. The incremental
score gate is separate from the original confidence and promotion gates.
Fresh forms are necessary to assess transfer beyond the development panel.
