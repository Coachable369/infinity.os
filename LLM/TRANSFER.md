# Ariaes CPU reasoning comparison

**The 145 target remains open.** Ariaes improved on structured questions. Its weakest areas are interpreting shaded images, unfamiliar mathematical prose and verbal relationships. These measurements do not establish human IQ.

## What changed

The opt-in host CLI modes `--relations` and `--relations-core` now use a 77,472-word WordNet index, up from 48,207. It includes up to five senses per part of speech and additional derivational links. The [training record](artifacts/relations/training.json) identifies the source and weights. The role classifier was trained again on the same 780 examples. The 500M specialist bank and decoder stayed unchanged.

The new Rust code compares unordered 3D coordinates by oriented projections, follows directed paths through cycles, performs Cartesian transforms and counts exposed faces of rectangular solids. An explicit list of up to 64 short items lasts in RAM until replacement, deletion, reset or exit. Try these turns with `./LLM/ariaes --relations-core`.

~~~text
Remember this list: cedar maple birch
Swap items 1 and 3.
What is item 1 in the list?
Forget the list.
~~~

## Evidence

| Evaluation | Prior Ariaes | Current Ariaes | Hermes 3B |
|---|---:|---:|---:|
| [Development questions](bench/results/transfer_cpu/metrics.json) | 973/1600 | 1233/1600 | 658/1600 |
| [Separate phrasing set](bench/results/transfer_cpu/novel.json) | 66/120 | 76/120 | 65/120 |
| Verbal subset | 11/40 | 16/40 | 33/40 |
| Abstract subset | 15/40 | 20/40 | 21/40 |
| Deduction subset | 40/40 | 40/40 | 11/40 |
| Delayed recognition | 0/48 | 48/48 | 25/48 |
| Reordered lists | 0/48 | 48/48 | 14/48 |
| Directed reachability | 0/48 | 48/48 | 28/48 |
| 3D point sets | 0/48 | 48/48 | 25/48 |
| Contest questions correct | 0/25 | 1/25 | 5/25 |

[Baseline](bench/results/transfer_cpu/baseline.json) and [current decisions](bench/results/transfer_cpu/transfer.json) share a prompt digest. The 217 new cases use a fresh [Hermes CPU run](bench/results/transfer_cpu/hermes.json) with 17,355 tokens and 108.57 seconds elapsed. Other comparisons reuse prior Hermes logits on matching inputs. Hermes ranks the allowed answer tokens. Ariaes can abstain. The list is absent from the final question but present in prior turns. Hermes receives those turns as ChatML with fixed OK acknowledgements. Ariaes retains an explicit list. The two list tests share stimuli. All four generated families were visible during development and use restricted grammars. A perfect result there does not imply general reasoning or visual perception.

On the 1,600 development questions, 983 correct answers came through the relations code and 250 through the digit route. None came from free-form generation. Peak Ariaes process memory was 255.3 MiB versus 252.7 MiB previously. Median in-process time including declines was 0.037 ms versus 0.021 ms. These timings do not measure conversation latency.

## Human comparisons

| [Adapted study](bench/results/transfer_cpu/human.json) on a 100/15 scale | Prior Ariaes | Current Ariaes | Hermes |
|---|---:|---:|---:|
| Vocabulary | 96.59 | 104.25 | 116.47 |
| Shaded rotation | 69.81 | 69.81 | 82.30 |
| Visible sequence | 135.93 | 135.93 | 68.76 |
| Combined | 90.39 | 92.41 | 83.43 |
| Without visible sequence | 82.61 | 84.68 | 93.35 |
| Separate word pairs | 70.93 | 78.24 | 89.69 |

Ariaes still skipped every shaded rotation. Hermes selected all candidates. The [original study limitations](HUMAN.md) apply. The combined improvement came from two additional vocabulary points. The delayed trials are separate from these ranks.

The [2019 Waterloo Fermat contest](https://cemc.uwaterloo.ca/sites/default/files/documents/2019/2019FermatContest.html) provides a harder, domain-specific comparison. The [published results](https://cemc.uwaterloo.ca/sites/default/files/documents/2019/2019FermatResults.pdf) on pages 13–15 give the key and ranks. Subtracting successive occupied ranks yields [aggregate counts](bench/fermat2019.json) for 17,047 entrants, mean 93.91/150. Six scored 150. The conservative lower percentile at 150 is 99.9232%, above the target percentile. This cohort can resolve that tail for contest math alone. It cannot calibrate general intelligence.

Ariaes earned 5 points plus 20 blank credits for 25/150. Hermes earned 32/150, with five correct at the random-choice expectation. The remainder operation was implemented after viewing the contest, so this is a development score. The parser uses available alternative text. Two images lacked descriptions and one question exceeded Ariaes's 512-byte limit. All 25 items remain in the denominator. No participant records or contest text are committed.

## Reproduce

Use the local [General bank](GENERAL.md), host dependencies in requirements.txt and the [Relations prerequisites](RELATIONS.md). Initial downloads require network access. Inference is local and CPU-only. Add `--hermes` to the first three benchmarks for fresh inference.

~~~sh
./LLM/ariaes bench --reasoning --fetch
./LLM/ariaes bench --human --fetch
./LLM/ariaes bench --expanded
./build-kit run python3 LLM/bench/novel.py --recorded
./build-kit run python3 LLM/bench/test_human.py
./build-kit run python3 LLM/bench/verify_relations.py LLM/runs/<expanded-run-id>
~~~

These are host experiments. They do not change the installed assistant, voice stack or installer.
