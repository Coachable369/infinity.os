# Ariaes general conversation experiment

From the repository root on macOS, start the compact checkpoint with
`./LLM/ariaes --general --stats`. Use `./LLM/ariaes --general-core --stats`
for the paired 512-expert version on the training machine. Type one turn per
line. Try asking about inertia, then asking for an example. Use `/reset` when
changing topics and `/quit` to stop. To remove all history, use `--single`
or `--single-core`. The previous assisted CLI remains the default.

The four new modes generate with the neural decoder alone. No guide lookup,
calculator, comparison solver, fact store, teacher model or tool is invoked.
The conversational modes concatenate up to two **user** turns and the current
input, separated by “then”, as in training. They cannot quote their own prior
replies. The tokenizer drops the oldest context first when the input would be
too long or has incompatible unknown words. A rejected generation is never
retried to cherry-pick an answer. Chat state is local to one process. Input
is English ASCII, at most 512 bytes, with 112 positions for prompt and answer
together. The decoder can decline ambiguous predictions and still make
confident mistakes. It can also answer a new question as if the old topic
still applied.

## Training and storage

This is a continuation of the project's own randomly initialized Ariaes line.
No external model weights, private conversations or Hermes outputs are training
data. The previous vocabulary is remapped by token spelling. The CPU trainer
projects just the supervised positions into the vocabulary while preserving the
gradient through the prompt. It replays earlier tasks alongside 96 new concepts
and worked examples, conversational variations and synthetic reasoning tasks.
The second pass varies the requested end of the same ordered chain, increases
the number range, and varies how people start and continue conversations.
These are small, structured curricula with substantial repetition.

The first compressed checkpoint under `bench/results/general/first/` is an
active input to the contrast pass. Its training manifest records the original
first-run source hashes. The current trainer also supports a new first run.
Use the same Python environment as [dialogue training](DIALOGUE.md).

```sh
./build-kit run python3 -u LLM/dialogue.py --general --threads 4 --steps 5000
./build-kit run python3 -u LLM/dialogue.py --contrast --threads 4 --steps 3200
./build-kit run python3 -u LLM/core_train.py --dialogue LLM/artifacts/general --clean-only --threads 4 --epochs 3
```

Each command stages an independent `LLM/runs/<build-id>/` directory.
The contrast run uses the recorded first checkpoint. The last command rebuilds
the bank against the distributed final compact model. To pair with a different
training run, supply that run directory and install its corresponding
`ariaes.bin` and `training.json` under `artifacts/general/` before building
the CLI. The bank is kept locally. To use a regenerated bank, set
`ARIAES_GENERAL_BANK` to its absolute `core.bin` path and
`ARIAES_GENERAL_SHA256` to the trusted training manifest's `sha256` value.
The loader checks the bank size, digest and embedded backbone digest.
Neither training nor inference requires an accelerator. This experiment
does not change the installed OS model, speech or desktop defaults.

## Measurements

```sh
./LLM/ariaes bench --transfer --hermes --quality
./build-kit run python3 LLM/bench/split_check.py
./build-kit run python3 LLM/bench/dialogue_probe.py
./build-kit run python3 LLM/bench/contrast_probe.py
./build-kit run python3 LLM/bench/retention.py --general
```

The last three probes use local banks. For a checkout with just the compact
model and the saved local Hermes reference, run

```sh
./LLM/ariaes bench --transfer --dense-only --reference LLM/bench/results/general/hermes-0.json --quality
```

Reference replay verifies the scenario IDs, turn order, prompts and engine,
then records the input hash. It preserves original timings. The comparison
uses 13 synthetic conversations, 17 turns, serial greedy CPU inference and
resets between conversations. Hermes 3 Llama 3.2 3B Q4_K_M receives ChatML
history with 512 positions and a 40-new-token limit. Ariaes emits shorter
answers with its own tokenizer. Median returned latency excludes declines
and loading. Peak RSS is for the process. Compare the replies and truncation
flags alongside the numbers. Throughput, brevity and response counts alone
do not measure general intelligence.

The large sweep is Ariaes-only. Numeric questions require a complete integer
answer. Single-token classes are read from decoder state. The split audit
checks for encoded input collisions and independently checks the expected
labels against the development data. Familiar wording, entities and answers
can recur, including alternate phrasings of ordering problems. The 17-turn
comparison is exploratory and includes a previously trained multiplication
question. The first pass's 142-question addition report included six prior
examples. The audited final comparison excludes these for every engine.
The initial sequence, reverse-order and wider-count results informed training,
so they are development metrics. The separate contrast probe holds out inverse
queries for a second group of names, changes premise order, and checks pairs
beyond the trained counting range. Forward questions may be familiar.

For paired tests created after training the compact model and a rotating CPU
benchmark, run

```sh
./LLM/ariaes bench --paired --hermes
./build-kit run python3 -u LLM/bench/efficiency.py
```

Efficiency uses three resident runs per model with rotated execution order.
Matched latency covers exactly the questions all three answered correctly.
Correct answers per second uses **all** timed requests, including errors and
declines, excluding process initialization and benchmark IPC. This metric
must be read together with accuracy because early declines are inexpensive.
The benchmark checks that the correct set is identical across repetitions.

## Results on this Mac

The final checkpoint has 1,864 vocabulary entries, up from 1,081, and
48,675 text training rows with 48,674 unique encoded inputs. The compact
model uses 1,228,309 bytes. The sparse model has 500,367,744 total parameters,
including 499,122,176 expert weights and 65,536 centroid values. A token can
use zero or one specialist. Parameter count is a storage measure here.
The two backbone passes used 4,765,016 token presentations total, with
mixed replay. The final bank learned on 447,936 feature states. Details are
in the [backbone manifest](artifacts/general/training.json) and
[bank manifest](artifacts/general/core.json).

| Unassisted generation | Previous Core | New compact | New Core |
|---|---:|---:|---:|
| Arithmetic / 300 | 299 | 298 | 298 |
| Addition stories / 400 | 371 | 395 | 396 |
| Forward order / 198 | 137 | 197 | 197 |
| Corrections / 132 | 132 | 132 | 132 |
| Addition / 136 | 6 | 125 | 128 |
| Subtraction stories / 735 | 0 | 633 | 655 |
| Sequences / 99 | 0 | 18 | 19 |
| Moved objects / 132 | 0 | 132 | 132 |
| Wider counts / 100 | 0 | 90 | 94 |
| Reverse order / 120 | 0 | 116 | 119 |
| **Total / 2,352** | **945** | **2,136** | **2,170** |
| Wrong answers | 341 | 22 | 31 |
| Declines | 1,066 | 194 | 151 |

[Raw counts](bench/results/general/quality.json) and [split audit](bench/results/general/split.json).
The smaller checkpoint made fewer mistakes at the cost of more declines.
One more arithmetic question was declined than in the prior model. Of 18
reviewed function cases and 60 counting cases, the new Core passed 18 and 59
by execution, versus 18 and 26 for the prior unassisted Core. The previous
assisted CLI already passed all 78. OS question completion fell from 32 to 31
of 32, with no change in chat completion at 18 of 20. See
[retention](bench/results/general/retention.json).

The [separate paired reasoning test](bench/results/general/contrast.json)
requires both ends of the same comparison. Core improved from 0/480 to
476/480 pairs, split evenly across age and height. The compact version got
465/480. Outside the trained counting range both new versions solved only
3/100 pairs. This is strong evidence of limited numerical extrapolation.
The 100 pairs use adjacent counts, so some component questions repeat.

The [history control](bench/results/general/probe.json) scored 132/132 color
corrections and 132/132 moved-object recalls with history, versus 0/132 on
both without history, for each new model. The last question is identical
across each set. Reviewing the [96 Core example replies](bench/results/general/general-core-topics.json)
showed topic-appropriate examples, including the bus for inertia and the
thermostat for feedback. They closely reproduce the curriculum. They measure
selection of the right example from context and say little about invention.

On the [17-turn comparison](bench/results/general/metrics.json), the previous
unassisted Core returned 7 replies. [New Core](bench/results/general/general-core-0.json)
returned 15, with a 1.79 ms median after loading and 249.2 MiB peak RSS.
It followed the deadline conversation through three turns, but declined
the weather versus climate question and the programming follow-up.
[Local Hermes](bench/results/general/hermes-0.json) returned 17, with a
7,895 ms median and 1,973.4 MiB peak. Twelve reached its 40-token cap.
Both supplied the right value on all five numeric questions on manual
inspection. The automatic completed-answer metric excludes two Hermes
truncations. Hermes supplied a faulty explanation for the sequence despite
giving the correct next number. These are different response lengths and
native runtimes, so the comparison cannot establish equivalent quality or
a general speed multiplier.

The [three-round CPU measurements](bench/results/general/efficiency.json)
had 932 shared successes on the prior suite. On those questions the previous
Core median was 0.697 ms and p95 was 1.113 ms. New Core measured 0.690 ms
and 0.895 ms. Median correct answers per second across the full prior mix
rose from 1,381 to 1,563. The compact model reached 1,678 with a peak under
3 MiB. Run-to-run variance is substantial. Only five questions in the expanded
mix were correct across all three engines, too few to compare matched latency.

On the [fresh 10-turn comparison](bench/results/general/paired/metrics.json),
none of the prompts appeared in the training inputs.
[Ariaes](bench/results/general/paired/general-core-0.json) correctly chose Ben
as oldest and Gia as youngest. [Hermes](bench/results/general/paired/hermes-0.json)
chose Ben twice. Hermes answered both larger counts correctly, 72 and 73,
while Ariaes gave 32 and 63. Ariaes defined friction and momentum but declined
both “What would that look like in real life?” follow-ups and both turns
about time pressure. Hermes responded on all ten turns, with six cut short
by the benchmark limit. Ariaes's narrow wins do not imply broad parity.
Keep this checkpoint opt-in. Priorities for the next experiment are reliable
numerical extrapolation, unfamiliar wording, and context beyond two inputs.
