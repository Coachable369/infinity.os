# Ariaes Horizon · CPU conversation and reasoning

Horizon is an opt-in macOS experiment under `LLM/`. It adds a trained language
router, a learned decimal operation and bounded conversation state to the existing
General checkpoint. The base transformer, specialist bank, default CLI, installed
OS and audio pipeline are unchanged.

## Try it

Run these from the repository root. The compact mode uses checked-in weights.
Core needs the local [General expert bank](GENERAL.md). The launcher routes
compilation and benchmarking through the build kit.

```sh
./LLM/ariaes --horizon --stats
./LLM/ariaes --horizon-core --stats
./LLM/ariaes bench --faculties --hermes
./LLM/ariaes bench --horizon --quality --hermes
./build-kit run python3 -u LLM/bench/fresh.py --hermes
./build-kit run python3 LLM/bench/review.py LLM/bench/results/horizon/faculties
```

Use `/reset` to forget a session, `/quit` to exit. For the two benchmark
commands, omit `--hermes` to skip the local Hermes GGUF and use
`--dense-only` to skip the bank. The fresh dialogue probe needs both banks'
runners built first when comparing with Hermes. No cloud service is used.

## What changed

* A 69-way signed-byte classifier on hashed 3–5 character spans learns dialogue
  roles from 396 examples. Subjects and numeric inputs are separated from the
  wording. Context masks irrelevant dialogue continuations. The Rust decoder
  receives a familiar training **question** for a recognized role and generates
  the answer. A declined exchange gets one alternate input form. This constrains
  the range of possible replies. A misclassified prompt can elicit fluent but
  unrelated text.
* A 26 → 96 → 30 network learns all 900 single-column transitions for addition,
  subtraction and twice the second operand minus the first. The recurrent state
  is a carry or borrow. Rust chooses the task, handles signs and checks each
  proposed rule against every term. Doubling and summing the previous two terms
  require at least four observations. Constant differences require three.
  The supported numeric interface accepts unsigned decimal operands of up to 64
  digits and can emit negative results. This is specialized assistance. It
  does not establish general mathematical reasoning.
* The session retains 16 prior turns in RAM, selects an applicable subject,
  entity correction or placement, and can repeat the last reply. A reset drops
  this state. The transformer's own context window is unchanged. English ASCII
  inputs are limited to 512 bytes. Entity grammar and vocabulary are limited.
* `./build-kit run python3 -u LLM/horizon.py` trains on CPU with two threads
  and stages weights in a new run directory. Review and promote the four files
  listed in [the artifact directory](artifacts/horizon/) together. The trainer
  never reads benchmark answers. The two parameter arrays occupy 304,632 bytes.
  The [training record](artifacts/horizon/training.json) includes hashes and seed.

## Eight faculties

Four independent probes per category. Each item starts with cleared conversation
state. The benchmark gives each engine just the question. A single assistant
reviewer assessed the actual generated answers with model identities visible.
One point for a correct final answer or equivalent concept, even when further
explanation was cut short. No credit for an unstated answer or a decline.
The questions were fixed before inference. Some sequence families and routing
were subsequently improved against observed failures, so this is a development
suite. It cannot measure IQ, prove novel reasoning or establish a population ranking.

| Faculty | General Core | Horizon Core | Hermes 3B |
|---|---:|---:|---:|
| Fluid reasoning | 0 | 0 | 0 |
| Verbal comprehension | 0 | 0 | 3 |
| Visual-spatial, text descriptions only | 0 | 0 | 1 |
| Quantitative reasoning | 0 | 2 | 4 |
| Pattern recognition | 0 | 3 | 2 |
| Abstract reasoning | 0 | 0 | 4 |
| Deductive and inductive reasoning | 0 | 0 | 3 |
| Logic and code tracing | 0 | 0 | 2 |
| **Total of 32** | **0** | **5** | **19** |
| Correct and completed | 0 | 5 | 9 |
| Declined | 27 | 26 | 0 |
| Truncated | 0 | 0 | 19 |

Hermes used the existing single-thread, greedy ChatML runner with a 40-token
output cap. Ariaes has a different tokenizer and decoder budget. This materially
limits the comparison. For instance, Hermes correctly continued a doubling
sequence while giving a wrong explanation. Horizon answered a quarter of 348
with 52. There is no image input or code execution in this suite.

[Questions and targets](bench/faculties.json) · [Replies](bench/results/horizon/faculties/)
· [Decisions and rationale](bench/results/horizon/faculties/review.json)
· [Scores](bench/results/horizon/faculties/scores.json)

For a new review, record the zero-based correct case numbers and SHA-256 of
each new response file in a new review.json alongside it. Run the review command
above with that directory. It rejects mismatched prompts, stale reply hashes,
duplicate IDs and credit for missing replies. It aggregates independent decisions
without treating a text match as proof.

## Focused development checks

| Measure | General Core | Horizon Core | Compact Horizon |
|---|---:|---:|---:|
| Wide addition and subtraction | 0/320 | 320/320 | 320/320 |
| Constant step, doubling and pair sums | 0/640 | 640/640 | 640/640 |
| Larger quantities in familiar word problems | 15/110 | 110/110 | 110/110 |
| Color correction recall | 56/224 | 224/224 | 224/224 |
| Prior development suite | 2,170/2,352 | 2,348/2,352 | 2,345/2,352 |
| Replies returned in 16 turns | 7 | 16 | 16 |
| Median returned reply, ms | 1.04 | 1.12 | 0.76 |
| Peak resident memory, MiB | 249.23 | 249.66 | 3.39 |

The generated numeric probes vary initial operand sizes from 3 to 48 digits
and use fixed prompt families. The 224 recall cases vary eight colors in
ordered pairs for one door with 0, 4, 9 or 14 intervening turns. They measure
retention under interference for one fact type. The prior suite includes
familiar templates. Most of these tasks need no large expert. All 16 Horizon
Core turns used zero expert calls, with ten routed replies, four decimal calls
and two acknowledgments. The compact version is a useful control.

[Comparison and raw responses](bench/results/horizon/) include an identical
16-turn Hermes run from this phase, replayed after validating prompt order.
Both Hermes and Horizon gave all four requested numbers on review. The stricter
automated complete-answer parser credited two Hermes responses. Hermes reverted
to green after the door was corrected to silver. It returned 16 replies, ten
truncated, with median 9,092 ms and peak 1,983 MiB. These single-run latencies
include different amounts of generation and different answer coverage. They
cannot establish an equivalent-quality speedup. Hermes did not run the 1,070
generated numeric probes or the 224 recall trials.

## Fresh conversational phrasing

After freezing the router, I wrote [five new sessions](bench/fresh.json)
covering gravity, density, a queue, a looming deadline and a shift from
acceleration to friction. The [actual replies](bench/results/horizon/fresh/)
come from run `20261230T222217300441Z-74446`. No changes were made to the
models after observing these prompts. In a single review I counted whether the
visible reply addressed the request and referred to the appropriate topic.
This measures topical relevance, independently of accuracy or completeness.

| Engine | Relevant turns | Declines | Truncated |
|---|---:|---:|---:|
| General Core | 1/12 | 9 | 0 |
| Horizon Core | 5/12 | 4 | 0 |
| Hermes | 12/12 | 0 | 12 |

General matched only the initial acceleration turn. Horizon handled both queue
turns and all three turns of the subject switch.
It declined the gravity exchange, misread density, and suggested a guessing game
during deadline pressure. Hermes stayed on topic but its last example stopped
before explaining the role of friction. No model earned full conversation
acceptance. Future rounds need fresh prompt families, longer generation budgets
and separate checks for relevance, factual accuracy and completion.
