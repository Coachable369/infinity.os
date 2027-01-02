# Ariaes versus Hermes on CPU

**The broad target remains open.** The operational target is at most one Ariaes error for every ten Hermes errors on the same questions. It must hold for each development faculty, the separate language and numerical sets, the open questions and the contest independently. Abstentions count as errors. A perfect tie gives no evidence of an advantage. This is a comparison of observed errors, with no conversion to an intelligence multiplier.

| Comparison | Ariaes correct | Hermes correct | Ariaes needed | Status |
|---|---:|---:|---:|---|
| [Development](bench/results/tenfold/metrics.json) | 1,533/1,600 | 658/1,600 | 1,506 | Aggregate passes, verbal and abstract miss |
| [Separate language and reasoning](bench/results/tenfold/novel.json) | 76/120 | 65/120 | 115 | Open |
| [New numerical forms](bench/results/tenfold/generalization.json) | 60/120 | 37/120 | 112 | Open |
| [Open answers](bench/results/tenfold/relations-core.json) | 10/32 | 19/32 | 31 | Open |
| [Fermat math](bench/results/tenfold/transfer.json) | 1/25 | 5/25 | 23 | Open |

The new numerical questions were written after implementing the quantity and sequence changes. The same six categories each have ten prompts of each form. Ariaes solved all 60 familiar forms and none of the other 60. Hermes got 19 and 18 respectively. Ariaes also got 60/120 with options removed. These are correlated templates. Reusing these prompts for tuning would turn them into development data.

The [prior cycle](TRANSFER.md) scored 1,233/1,600. The additional 300 correct answers come from bounded Rust quantity calculations, rate and unit conversion, indexing and periodic increments. The 1,533 correct responses used relation code 1,233 times and the digit path 300 times. The 500M model weights did not change. The CPU process peaked at 255.3 MiB. The adapted [human comparison](bench/results/tenfold/human.json) remains at 92.41 with no certified IQ. Improving the 67 remaining development errors alone cannot address the gap in open conversation.

The 120 new Hermes decisions use [fresh local logits](bench/results/tenfold/reference.json) from the pinned 3B Q4_K_M model. Other Hermes comparisons use the previously recorded matched prompts. The [open review](bench/results/tenfold/review.json) uses the same single-reviewer rubric as the [Hermes review](bench/results/horizon/faculties/review.json), including a correct answer before truncation. Of those 19 Hermes answers, nine were complete. Ariaes declined 22 questions.

## Reproduction

Use the local General bank and development dependencies described in [the preceding phase](TRANSFER.md). Run the following from the project root. Add `--hermes` to the first two commands to regenerate their reference logits. The final command summarizes the committed evidence.

~~~sh
./LLM/ariaes bench --generalization
./LLM/ariaes bench --expanded
./build-kit run python3 LLM/bench/verify_relations.py LLM/runs/<expanded-run-id>
./build-kit run python3 LLM/bench/tenfold.py
~~~

The next evaluation should reserve independently authored prompt families before fitting a learned semantic parser. Measure unassisted, open-answer and hybrid results separately. A new benchmark should also include conversation, long-context corrections and executable coding tasks before making any broad comparison.
