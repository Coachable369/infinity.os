# Ariaes dialogue on macOS

Run from the InfinityOS repository root. The launcher builds the native Rust
binary through the repository build kit when needed. It uses the local Rust
toolchain and offline Cargo cache. No Python, cloud service, GPU or model
server is needed for chat. The model and session live in RAM after startup.

```sh
./LLM/ariaes
./LLM/ariaes --stats "What is a queue?"
printf '%s\n' 'What is a queue?' 'Show me an example.' 'What about a stack?' 'Tell me more.' | ./LLM/ariaes
./LLM/ariaes --dense "What is (18 + 6) * 7?"
```

One line is one turn. Use `/reset` between conversations and `/quit` to exit.
Separate invocations have independent sessions. Prefer interactive input for
personal details because shell history and process listings can retain arguments.
Chat writes no transcript. Benchmarking writes only its own synthetic cases.

Try a sequence such as “Call me Kai”, “My favorite color is green”, “Actually,
it is purple”, “What is my favorite color?”, “Forget my favorite color”.
The session retains up to 16 explicit personal facts, one recent topic, a prior
integer result, one color correction and the last reply. It can use short
references such as “Double it” after a calculation. A topic follow-up builds a
new model input from the topic and an example request. A corrected object
color passes both values to the decoder. The topic index contains nouns only.
These are bounded forms of conversation. There is no general dialogue history
window, long-term personal memory, microphone, file access or action dispatch.

## Which engine answered?

| Switch | Weights | Assistance |
|---|---|---|
| `--core` | Expanded int8 backbone and local Q4 bank | Session, topic normalization, guide, arithmetic and comparisons |
| `--dense` | Expanded int8 backbone | Same assistance, with no specialist bank |
| `--raw-core` | Expanded backbone and bank | Independent prompts, neural inference only |
| `--raw` | Expanded backbone | Independent prompts, neural inference only |
| `--original` | Original Ariaes | Independent prompts, original tokenizer rules |

With no switch, the local bank is preferred. A checkout without the bank announces
the compact fallback. An explicit bank, a corrupt bank or a digest mismatch fails
closed. Use `--stats` to see the route, elapsed time, generated tokens and actual
expert calls on stderr. A zero-token answer comes from a session operation or a
checked operator. The math helper handles signed 64-bit integers, exact division,
parentheses, operator precedence and a few counting templates. It never runs
source code. The model can still answer incorrectly, especially on unfamiliar
wording, multi-digit calculations and requests beyond its training domain.

## Measure quality and performance

```sh
./LLM/ariaes bench --rounds 3 --quality
./LLM/ariaes bench --hermes --quality
./LLM/ariaes bench --dense-only
./build-kit run python3 -u LLM/bench/retention.py
```

The first three use Python 3.10+ standard library and compiled local engines.
The Hermes option additionally needs the pinned local
`model-cache/Hermes-3-Llama-3.2-3B.Q4_K_M.gguf` and the native CPU harness.
The retention check needs the local Core bank, development Python dependencies
and a C compiler. It runs only previously reviewed functions through the existing
allowlist and checks numerical behavior. It also tests 132 separate four-turn
correction sessions and reset isolation. Inspect the saved natural language
replies for semantic regressions, including inappropriate confident answers.

Every benchmark prints a new directory under `LLM/runs`. See `metrics.json`
for startup, resident process peak, completed turns, median and p95 response
time, generated-turn latency, arithmetic value and strict answer format.
The per-engine JSON includes the actual prompts, replies, token counts and
timing for each turn. The optional `quality.json` scores integer values and
single-token class IDs on 1,030 Ariaes development prompts. A decline scores
zero. The assisted numeric subset has 700 prompts. Use the paired chat set
for Hermes. The large synthetic sweep is Ariaes-only.

Benchmark conversations use the same 22 prompts in 13 cases. Reset occurs
between cases. Engines run serially on one CPU thread each, and repeated rounds
rotate order. Ariaes buffers outputs, so its first-token metric is unavailable.
Hermes receives ChatML history with a fresh prefill per turn, 512 positions
and at most 40 new tokens. Ariaes has 112 total positions and much shorter
learned replies. Latency excludes loading and process startup. Generated-turn
medians exclude helper-only answers and unanswered requests. Neither speed nor
completion rate is an intelligence score. Check the transcripts before comparing
models. Outputs reaching the Hermes cap are flagged incomplete.

## Reproduce training

The data is original, synthetic and task-specific. The 47 concept pairs, prompt
variants and entity combinations use train-only vocabulary fitting. Validation
holds out phrasing, entity permutations and selected nouns. Repeated patterns,
shared answers and development-time use limit generalization claims. The
trainer starts from the project's own from-scratch checkpoint, remaps word rows
and replays earlier tasks. It never reads Hermes weights or user conversations.
Use Python 3.11+ and [the development dependencies](requirements.txt).

```sh
./build-kit run python3 -u LLM/dialogue.py --threads 4 --steps 2500
./build-kit run python3 -u LLM/core_train.py --dialogue LLM/artifacts/dialogue --threads 3 --epochs 3
```

The first command stages a candidate under a new build ID. The second builds
a compatible expert bank from the checked-in backbone. To experiment with a
different candidate, pass its run directory instead, promote its ariaes.bin and
training.json together and rebuild the CLI before using its bank. A sparse bank
must match the embedded backbone digest. For a local bank from a trusted run
set `ARIAES_BANK` to its absolute core.bin path and `ARIAES_BANK_SHA256` to
the sha256 recorded in that run's training.json. Keep the 246 MiB bank local.
The default bank is located under the run ID in [core.json](artifacts/dialogue/core.json).
The checked-in backbone is about 1 MiB and works by itself.

This experiment leaves the installed model selection and direct audio pipeline
unchanged. No installed-guest performance or general Hermes parity is implied.

## First dialogue checkpoint

[Backbone record](artifacts/dialogue/training.json) · [Expert record](artifacts/dialogue/core.json) · [Three-round Ariaes timings](bench/results/dialogue/ariaes-three-rounds.json)

The training corpus grew from 8,922 to 17,324 text examples. Vocabulary grew
from 656 to 1,081 entries, counting control tokens. The backbone has 979,584
parameters including the image head. With 512 sparse experts and routing
centers, the total is 500,167,296. A token can bypass every expert or use one
expert. On the development Mac, backbone continuation took 94.54 seconds with
four CPU threads and specialist training took 143.79 seconds with three.

[Native generation scores](bench/results/dialogue/quality.json) count correct
answers out of all requests. The two expanded neural runs received identical
inputs with the same confidence threshold and no session assistance.

| Task | Original | Expanded backbone | Expanded Core |
|---|---:|---:|---:|
| Single-digit arithmetic, 300 | 299 | 299 | 299 |
| Counting stories, 400 | 0 | 316 | 371 |
| Two-hop ordering, 198 | 0 | 127 | 137 |
| Latest color after correction, 132 | 0 | 132 | 132 |

The original tokenizer declined the three new task families. Of the 400
stories Core declined 25 and answered four incorrectly. For ordering, 56
declines and five wrong answers remain. All 132 corrections originally failed
because the same unseen noun occurred twice. The dialogue tokenizer now permits
one such repetition and rejects two distinct unknowns. This was tuned on the
development set. The separate conversational test uses a different noun and
four input lines, including an isolation check after reset.

The compact mode is a good choice for the current assisted examples. Across
three rounds, the assisted Core model never needed an expert on those 22 turns.
Both assisted modes generated seven replies per round with the neural model
and handled 15 through explicit operations. The median time for a generated
reply was 1.67 ms with the compact model and 1.69 ms with Core, with peak
process RSS of 2.7 and 249 MiB respectively. These are tiny, familiar tasks
on a shared host. The larger bank made a measurable difference on the
unassisted development set above.

## Paired run and retained skills

[Comparison](bench/results/dialogue/metrics.json) · [Core turns](bench/results/dialogue/core-0.json) · [Unassisted Core turns](bench/results/dialogue/raw-core-0.json) · [Hermes turns](bench/results/dialogue/hermes-0.json) · [Retention](bench/results/dialogue/retention.json)

In the one-round comparison on December 30, 2026, Hermes 3 Llama 3.2 3B
Q4_K_M produced text for all 22 prompts. Seven reached the 40-token cap.
Median first token was 3.68 seconds and median generation including prefill
was 7.72 seconds. Peak RSS was 1,985 MiB. This measures the serial host
harness with history replay, not optimized Hermes performance in the OS.
Hermes resolved the corrected name and favorite color, gave a supportive
response and generated a multiplication function. Its file instructions
assumed a Start menu. It answered six of eight numeric questions with the
right value but often included the reasoning. The final rubric recognizes
an answer after an equality or “is” and also reports strict formatting.
The stored replies were rescored using bench/rescore.py without modifying
the prompts, timings or generated outputs.

Assisted Core completed all 22 turns, including all eight numeric answers.
The raw neural Core completed 15 and got zero of these eight numeric questions
right. The earlier single-digit result does not generalize to these prompts.
This comparison supports using bounded arithmetic tools. It does not establish
that Ariaes can replace Hermes for general conversation.

Both assisted models passed 132 four-turn color corrections with reset isolation,
64 four-turn arithmetic sequences, 18 reviewed function probes and 60 printing
or counting prompts. Equivalent generated programs share a cached execution
result. Core returned responses to all 32 OS prompts, 20 chat prompts and
47 pairs of concept and example requests. These are coverage counts. Only the
numerical, class, isolation and code probes have behavioral scores.

Unassisted Core completed only 69/80 earlier coding prompts. Review uncovered a
missing closing brace in the original C loop training target and occasional
incorrect copied bounds. The current CLI uses a typed, range-checked emitter
for simple counting and printing requests in C and Python. It reports the
Code route. Programs run only inside the explicit retention check after
matching a reviewed allowlist. The corpus now includes the closing brace for
future training. The checked-in checkpoint predates this fix, so its raw
outputs remain experimental. For the exact original target data use the
corpus at 2d122ede. Training manifests retain their actual input digests.
