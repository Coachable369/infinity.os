# CPU language and unfamiliar-story experiment

This optional host reader preserves the 0.13.0 reader and the previous
[story projections](STORY_RESEARCH.md). It only offers a new choice on an
abstention. The native chatbot, specialist bank and release registry remain
unchanged. The trained artifact contains no executable model code.

## What a decision means

- Explicit premise and claim requests use a supervised binary classifier.
  It estimates support for a claim. A negative decision includes both
  contradiction and insufficient support. Hashed features capture alignment,
  polarity, argument order and new terms. The classifier has 131,072 weights
  and one calibration temperature. Estimates within 0.15 of 0.5 abstain.
- Short stories track participants, transfers, time and possible locations in
  a request-local state. The reader can also check relative positions on a
  unit grid. It rejects incomplete time axes and many ambiguous references.
  The parser assumes discrete moves, closed inventories and simple clauses.
  These restrictions limit its use on open-ended prose.
- Membership requests use positive noun ancestry in the pinned WordNet
  archive. A missing edge supplies no negative evidence. Multiple senses can
  still cause false associations.
- The local CLI uses the full chain on binary choices. Standalone questions
  inspect the new reasoning operations directly. Neither mode updates user
  memory. A null result means no supported decision.

## Reproducibility

Run from the project root on a research checkout with its registered readers,
CPU workers and immutable historical run directories. All run directories are
private and created by the build kit. Substitute the printed directories for
FORM, FIT, COMPARE and HISTORY after their respective commands. The CLI
requires only the runtime assets and output projections, with no benchmark
questions or keys. Use one question per line.

Inputs include the original English bAbI archive at
`build/ariaes/r26/corpus.tar.gz`, WordNet at `build/ariaes/wordnet.zip`,
the pinned Parquet files in `bench/language12.py` and the
[Stanford NLI test split](https://huggingface.co/datasets/stanfordnlp/snli/tree/cdb5c3d5eed6ead6e5a341c8e56e669bb666725b/plain_text)
at `build/ariaes/snli-test.parquet`. Put the MGKT, FSIQ 0.1 and VIQT zip
archives from [OpenPsychometrics](https://openpsychometrics.org/_rawdata/)
in `build/ariaes/human/`. Checksums are enforced before use. No model or
dataset is fetched at inference time.

```sh
umask 077
export OMP_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 VECLIB_MAXIMUM_THREADS=1
./build-kit run python3 -Bu LLM/bench/qa29_freeze.py
./build-kit run python3 -Bu tools/ogci/run.py "$FORM/inputs.json" "$FORM/Hermes.json" Hermes --gguf model-cache/Hermes-3-Llama-3.2-3B.Q4_K_M.gguf --cpu build/ariaes/ogci/cpu-f32 --width 32 --threads 4
./build-kit run python3 -Bu LLM/bench/qa29_train.py
PIN=$(shasum -a 256 "$FIT/language.bin" | cut -d' ' -f1)
./build-kit run python3 -Bu LLM/bench/qa29_run.py compare "$FORM" "$FIT/language.bin" "$PIN"
./build-kit run python3 -Bu LLM/bench/qa29_run.py history "$FORM" "$FIT/language.bin" "$PIN"
./build-kit run python3 -Bu LLM/bench/qa29_retention.py "$FIT/language.bin" "$PIN"
./build-kit run python3 -Bu LLM/bench/qa29_difficulty.py "$HISTORY"
./build-kit run python3 -Bu -m unittest discover -s LLM -p 'test_reading*.py'
./build-kit run python3 -Bu -m unittest discover -s LLM/bench -p 'test_reading*.py'
./build-kit run python3 -Bu -m unittest discover -s LLM/bench -p 'test_qa29.py'
printf '%s\n' 'Jo entered Cove. Jo sailed to Bay. Where is Jo? A) Bay B) Cove Answer A or B.' | ./build-kit run python3 -Bu LLM/reading_cli.py "$FIT/language.bin" "$COMPARE/projections.json"
```

## Interpretation and gates

The evaluation freezes a balanced binary entailment form with 160 unique
premises outside train and validation, and 160 stories sampled across 20
families after removing normalized training and prior story matches. Both
answer orders must be correct. The analysis resamples premises or whole
story families and applies Holm adjustment to three comparisons per panel.
Items are held out, but the domains and some linguistic templates are familiar.
Public task exposure in Hermes pretraining is unknown. Compare raw decisions
and abstentions as well as paired accuracy.

The harder knowledge form selects half of the 32 categories using one quarter
of human records and ranks net credit on the other three quarters. The
archive awards +1 for a correct selection, −1 for an incorrect selection and
zero for omission. Models see individual binary prompts. Humans could see
the list. Modality differences and self-selection limit interpretation.
Secondary difficult subsets use the original exclusions, fresh respondent
partitions and previously seen questions. Keep all three cohorts separate.
The 165 resolution diagnostic evaluates the most optimistic lower Wilson
bound at the target percentile. It never extrapolates IQ from benchmark scores.

The historical replay checks every signed margin against the promoted reader.
Its inherited gain field compares with 0.12.0. Measure this experiment's
increment separately against 0.13.0. The wider retention replay rejects
changes to prior answers, newly wrong choices and unscored changes. Keep the
experimental reader separate until gains transfer to broader problems and
all promotion criteria pass.

## Optional evidence reader

The next experiment adds two sparse rankers behind the existing abstention
and identity checks. The command-line switch is optional. With no switch,
the original reader is unchanged. Only two-choice requests use the rankers.
The model can compare two quoted spans of a supplied passage. It has no
external factual lookup. The arithmetic path ranks one or two operations on
two to five positive integers, then checks for a unique matching answer.
It does not handle general algebra, fractions, or implicit units. A ranking
margin measures preference, not proof. No request updates persistent memory.

Store these public source files in `build/ariaes/r30/` with their original
names, except for the last file. The scripts check their SHA-256 values.

- [SQuAD v1.1 train](https://rajpurkar.github.io/SQuAD-explorer/dataset/train-v1.1.json)
  and [development](https://rajpurkar.github.io/SQuAD-explorer/dataset/dev-v1.1.json)
- [SVAMP.json](https://raw.githubusercontent.com/arkilpatel/SVAMP/main/SVAMP.json)
- [GSM8K train](https://raw.githubusercontent.com/openai/grade-school-math/master/grade_school_math/data/train.jsonl)
  stored as `gsm-train.jsonl`

The passage development partition holds out training articles. Quantitative
training accepts checked, uniquely grounded GSM8K steps and generated
contrasts. The evaluation uses disjoint SQuAD articles and SVAMP questions.
Two spans drawn from different questions can occasionally both be plausible.
The arithmetic alternatives and the integer restriction affect difficulty.
Use only the frozen two-choice protocol for comparisons. Score both orders
and individual decisions. Group uncertainty by article or normalized body.
No result from this experiment enters the human-reference score.

Use the same environment and pinned historical runs as above. Set FORM30
and FIT30 to the paths printed by the freeze and train scripts. FIT and
COMPARE below still refer to the previous language and projection runs.

```sh
./build-kit run python3 -Bu LLM/bench/qa30_freeze.py
./build-kit run python3 -Bu tools/ogci/run.py "$FORM30/inputs.json" "$FORM30/Hermes.json" Hermes --gguf model-cache/Hermes-3-Llama-3.2-3B.Q4_K_M.gguf --cpu build/ariaes/ogci/cpu-f32 --width 32 --threads 4
./build-kit run python3 -Bu LLM/bench/qa30_train.py
PIN30=66df8d3facba6a2f4625254691800db5db283bf9e5eae8d78b4d47292a5c5b8d
./build-kit run python3 -Bu -m unittest discover -s LLM/bench -p test_evidence_reader.py
for mode in compare history retain
do
  ./build-kit run python3 -Bu LLM/bench/qa30_eval.py "$mode" "$FORM30" "$FIT30/evidence.bin" "$PIN30" || exit 1
done
printf '%s\n' 'Passage: Nia played chess. Leo cooked rice. Question: Who played chess? A) Nia B) Leo Answer A or B.' | ./build-kit run python3 -Bu LLM/reading_cli.py "$FIT/language.bin" "$COMPARE/projections.json" --evidence "$FIT30/evidence.bin"
```

The history check measures the inherited release gain against 0.12.0 and
requires exact alignment to the preceding reader. The retention check
requires every previous response to be unchanged. Neither check qualifies
a new promotion by itself.

## Experimental quantity selection

The optional quantity adapter fits a distribution over one- and two-step
integer programs. Each program binds distinct source positions. Local word
order, shared units and overlap with the question help select operands.
Subtraction uses the absolute difference and division requires an exact
larger-to-smaller ratio. This limits the supported problem types. The
highest scoring program for each value competes with the runner-up value.
A logit gap of at least log(2) admits a prediction. This gap is a ranking
heuristic and carries no guarantee of correctness.

The earlier reader has precedence. An earlier numerical prediction outside
both choices cannot trigger a search for a more convenient alternative.
The adapter has no persistent memory writes. It uses the existing 0.13.0
CPU reader, a separate 256 KiB weight file and no new tokenizer or worker.
The command-line flag is for research only. Without choices, a supported
question can return an experimental value, zero-based operand positions
and a calculation trace. Unsupported requests may abstain.

Use the same pinned datasets and earlier artifacts as above. The historical
research runs are local prerequisites. Set FORM31 and FIT31 to the new
freeze and training directories, then set HIST31 to the new history run.
The new assessment excludes normalized story bodies from the previous
arithmetic form. It remains a within-corpus transfer test. Training reads
only the GSM8K training source and generated examples. Keep each gate's exit
status separately. A failed gate bars promotion.

```sh
./build-kit run python3 -Bu LLM/bench/qa31_freeze.py
./build-kit run python3 -Bu tools/ogci/run.py "$FORM31/inputs.json" "$FORM31/Hermes.json" Hermes --gguf model-cache/Hermes-3-Llama-3.2-3B.Q4_K_M.gguf --cpu build/ariaes/ogci/cpu-f32 --width 32 --threads 4
./build-kit run python3 -Bu LLM/bench/qa31_train.py
./build-kit run python3 -Bu -m unittest discover -s LLM/bench -p test_quantity_reader.py
failed=0
for mode in history retain compare previous
do
  ./build-kit run python3 -Bu LLM/bench/qa31_eval.py "$mode" "$FORM31" "$FIT30/evidence.bin" "$FIT31/quantity.bin" || failed=1
done
test "$failed" = 0
```

Run the following diagnostics independently of eligibility for promotion.

```sh
./build-kit run python3 -Bu LLM/bench/qa31_ranks.py "$HIST31"
printf '%s\n' 'Ari has 31 gems and loses 7. How many gems remain?' | ./build-kit run python3 -Bu LLM/reading_cli.py "$FIT/language.bin" "$COMPARE/projections.json" --evidence "$FIT30/evidence.bin" --quantities "$FIT31/quantity.bin"
```

The sensitivity analysis selects harder items using a quarter of human
respondents and computes empirical ranks using the remainder. Each of 64
splits reuses the same population and item bank. The resulting distribution
measures dependence on item selection. It cannot supply independent new
norms or extend the range of the original experimental index.

## Verification and general language experiments

The opt-in host reader accepts `--verify` together with `--quantities`
and `--evidence`. It preserves the frozen evidence ranker. For subsequent
calculations it checks who owns each count, which dimension supplies a
rate denominator, and which event removes stock. Formulas are chosen before
examining the answer choices. A conflicting direction or fractional result
in a bound calculation leads to abstention. Coverage is limited to the
supported grammar and integer arithmetic. Other inputs can still reach the
previous ranker. Its learned guesses can be wrong.

For passages, the extra route addresses capitalization of function words
at sentence boundaries. Conflicting spellings of other words stay blocked.
Both answer spans must have a unique location and the trained ranking must
agree with stronger local evidence for the selected span. Additional
premise and claim phrasings reuse the earlier sentence classifier. The
restricted reader requires positive support with an aligned clause or a
conservative confidence cutoff and shared terms. The broader exploratory
classifier is retained for benchmark reproduction only. Check abstention
counts alongside accuracy and keep its errors in the run record.

Use the existing local inputs and pinned checkpoints from the earlier
experiments. Set FORM32, LANG32 and REPL32 to the directories printed by
the three form generators. Keep the input files and response files separate
from the scoring keys. Set CLOSED32 to the directory of the closed replay.

```sh
./build-kit run python3 -Bu LLM/bench/qa32_freeze.py
./build-kit run python3 -Bu LLM/bench/qa32_language.py
./build-kit run python3 -Bu LLM/bench/qa32_calibrate.py
./build-kit run python3 -Bu LLM/bench/qa32_replication.py
for form in "$FORM32" "$LANG32" "$REPL32"
do
  ./build-kit run python3 -Bu tools/ogci/run.py "$form/inputs.json" "$form/Hermes.json" Hermes --gguf model-cache/Hermes-3-Llama-3.2-3B.Q4_K_M.gguf --cpu build/ariaes/ogci/cpu-f32 --width 32 --threads 4 || exit 1
done
./build-kit run python3 -Bu -m unittest discover -s LLM/bench -p test_verified_reader.py
for mode in closed history wide compare
do
  ./build-kit run python3 -Bu LLM/bench/qa32_eval.py "$mode" "$FORM32" "$LANG32" "$FIT30/evidence.bin" "$FIT31/quantity.bin" || exit 1
done
./build-kit run python3 -Bu LLM/bench/qa32_cli.py "$CLOSED32"
./build-kit run python3 -Bu LLM/bench/qa32_replication.py --form "$REPL32" --pin 8c115594c7869985ad7b06ec256c970e731510176e52f8fb41e09851a917f80c
printf '%s\n' 'A printer made 63 pages in total in 7 hours. How many pages per hour?' | ./build-kit run python3 -Bu LLM/reading_cli.py "$FIT/language.bin" "$COMPARE/projections.json" --evidence "$FIT30/evidence.bin" --quantities "$FIT31/quantity.bin" --verify
```

The `exploratory` mode of qa32_eval.py reproduces the broader classifier.
It saves measurements before enforcing the same no-new-errors gate. A
nonzero exit is expected for that rejected variant. The wider gate requires
exact agreement with the preceding experimental reader and separately
reports differences from its predecessor. The original exact-equality
test remains available unchanged. The human-reference index is independent
of all three new forms. Successful retention alone cannot justify promotion.

## Opt-in rotation review

The verified CPU reader accepts an additional trusted local worker digest.
It compares four proper camera rolls only when one view fits and the other
lacks support. It requires repeated evidence before reversing a match.
The worker shares the sealed pose decoder. The build generates a local
copy of the seed search with bounded loss evaluation. It writes no model
state. Review the source and record the digest of the isolated executable
before running with that pin. A new toolchain or CPU may produce a different
digest. Omitting the flag preserves the existing reader.

```sh
./build-kit run cargo rustc --locked --offline --release --manifest-path LLM/roll_review/Cargo.toml --target-dir build/ariaes/roll-review -- -C target-cpu=native -C codegen-units=1
shasum -a 256 build/ariaes/roll-review/release/ariaes-roll-review
./build-kit run python3 -Bu LLM/reading_cli.py "$FIT/language.bin" "$COMPARE/projections.json" --evidence "$FIT30/evidence.bin" --quantities "$FIT31/quantity.bin" --verify --roll-sha256 "$PIN"
./build-kit run python3 -Bu LLM/bench/qa33_freeze.py
./build-kit run python3 -Bu LLM/bench/qa33_geometry.py 330287
./build-kit run python3 -Bu -m unittest discover -s LLM/bench -p test_roll_reader.py
for mode in compare closed wide history
do
  ./build-kit run python3 -Bu LLM/bench/qa33_eval.py "$PIN" "$mode" || exit 1
done
./build-kit run python3 -Bu LLM/bench/qa33_cli.py "$PIN" "$HISTORY_ID"
```

The replay requires the existing local run archive. It validates original
form hashes, model identities and predictions from matched CPU Hermes runs.
The two earlier synthetic draws are development checks. Seed 330287
is the reserved draw from the same renderer. Use fresh seeds for further
experiments. The historical job records results before enforcing the
unchanged score, retention, CPU throughput and latency gates. Its numeric
run suffix supplies HISTORY_ID even when a gate fails. The CLI audit
checks the three interventions for this study in both choice orders.

## Relational proof reader

Use `--verify --relations` with the same four reader artifacts. The camera
worker is optional for ordinary text. The research harness includes it
to match the previous candidate. Leaving out `--relations` keeps the
previous interpretation path. All new evidence is scoped to one request.

```sh
printf '%s\n' 'Sol is a ferryman. Every ferryman is a sailor. Only swimmers are sailors. Must Sol be a swimmer?' | ./build-kit run python3 -Bu LLM/reading_cli.py "$FIT/language.bin" "$COMPARE/projections.json" --evidence "$FIT30/evidence.bin" --quantities "$FIT31/quantity.bin" --verify --relations
./build-kit run python3 -Bu -m unittest discover -s LLM/bench -p test_relation_reader.py
./build-kit run python3 -Bu LLM/bench/qa34_cli.py
./build-kit run python3 -Bu LLM/bench/qa34_freeze.py
./build-kit run python3 -Bu LLM/bench/qa34_freeze.py --replicate
```

Set FORM34 and REPL34 to the two fresh output directories. The second
draw excludes the archived first draw. The archive holds the source
hashes, prior decisions, protected identities and registered worker pin.
Run these commands from the repository root with the original local
inputs. The comparator uses anonymous prompts with both answer orders.

```sh
for form in "$FORM34" "$REPL34"
do
  ./build-kit run python3 -Bu tools/ogci/run.py "$form/inputs.json" "$form/Hermes.json" Hermes --gguf model-cache/Hermes-3-Llama-3.2-3B.Q4_K_M.gguf --cpu build/ariaes/ogci/cpu-f32 --width 32 --threads 4 || exit 1
  ./build-kit run python3 -Bu LLM/bench/qa34_eval.py fresh "$form" || exit 1
done
for mode in wide closed history rotation
do
  ./build-kit run python3 -Bu LLM/bench/qa34_eval.py "$mode" || exit 1
done
```

The reader handles a bounded subset of English. It builds signed class
implications, checks their direction and tests a possible counterexample
for necessity questions. It also composes strict orders and follows
directions in a map with a unique path. A direction sequence is ordered,
unlike an inventory. Existing signed decisions stay fixed. A missing
proof alone cannot refute a factual statement. The new reader does not
train, write permanent facts or provide general conversational reasoning.

Score the public stories and generated probes separately. Each question
must be right in both orders for paired credit. Also inspect individual
accuracy and abstentions. The first draw is a development control following
a morphology correction. Replication changes examples within the same
families. Report family-level uncertainty alongside item-level comparisons.
The history job reuses the rotation study's original reference and also
checks exact equality to its final margins. Do not count an earlier index
gain again. The wider job rejects any changed nonzero commitment or new
wrong answer and retains the previous exact replay scripts unmodified.

## CPU composition reader

Add `--compose` to the verified relational reader for an experimental second
pass on unresolved choices. Omit the switch to reproduce the earlier reader.
Keep the same trained artifacts, rotation digest and native worker.

```sh
printf '%s\n' 'One Kesh buys 7 Tor. Each Tor buys 4 Nim. How many Nim for 3 Kesh?' | ./build-kit run python3 -Bu LLM/reading_cli.py "$FIT/language.bin" "$COMPARE/projections.json" --evidence "$FIT30/evidence.bin" --quantities "$FIT31/quantity.bin" --verify --relations --compose
```

The reader computes a value from the stem or, for nonunique completions,
constructs a constraint and checks each proposed witness separately. Multiple
compatible labels receive no vote. The request-local graph checks signed
displacements, ratios, strict orders and switch states. The finite grammar
also recognizes simple measurements, reported claims, spatial motion and
sequences. All operations use CPU, bounded inputs and no persistent writes.
A signed vote of magnitude one indicates a choice, not a probability.
Reported claims do not establish facts. Unsupported constructions can still
yield incorrect decisions, particularly under lexical or unit ambiguity.

For reproducibility, use the pinned local CPU research environment. Fetch
the four [BIG-Bench Hard](https://github.com/suzgunmirac/BIG-Bench-Hard/tree/main/bbh)
files listed in `bench/qa35_external.py` into `build/ariaes/r35/`. The generator
checks their SHA-256 identities. Preserve the original frozen research
directories. Each freeze below produces a separate directory. Run the CPU
Hermes command from the preceding section once per new directory, and pass
the numerical directory suffix to the evaluator in the original form order.
Use the same private research checkout with its original control directories.
The evaluator accepts regenerated draws only if their lock hashes match.

```sh
./build-kit run python3 -Bu LLM/bench/qa35_freeze.py
./build-kit run python3 -Bu LLM/bench/qa35_external.py
./build-kit run python3 -Bu LLM/bench/qa35_external.py --replicate
./build-kit run python3 -Bu LLM/bench/qa35_cli.py
for mode in ogci wide closed repeat history rotation 94111 94215 94605
do
  ./build-kit run python3 -Bu LLM/bench/qa35_eval.py "$mode" || exit 1
done
```

The numeric modes identify the frozen synthetic, public development and
disjoint public replication draws respectively. Each uses binary foils with
both option orders. These are adaptations, not official generative scores.
Separate both-order accuracy from individual presentations. Analyze paired
differences across families as well as across items. Four public families
provide little precision about unseen domains. The public model may have
seen original questions previously. The general cognitive form informed
development and cannot serve as independent validation.

`full` retains every prior nonzero margin. The diagnostic `trial` arm lets
closed Boolean and integer proofs challenge earlier votes. It is excluded
from the CLI and from preservation or promotion claims. Historical timing
and human-reference gains use the original replay reference. Always compare
the actual raw scores against the most recent reader separately.

### Current human-reference acceptance rule

For the composition cycle and subsequent comparisons, a tie on the same
human-reference scale passes the index criterion. Require a nonnegative score
change from the immediately preceding frozen reader and zero newly incorrect
decisions. Reject incompatible cohorts and out-of-range conversions. The
unchanged performance, safety, exact-history and broader evaluation requirements
still apply. The target of 165 remains a research objective. Retention alone
does not establish a gain. Prior studies retain their original five-point
criterion for reproducibility. In the composition history output, use
`pass_delta` and `retained` for this decision. The top-level `points` field
describes the cumulative comparison with the older rotation control.

### Experimental state verification

Add `--reason` to the existing `--verify --relations --compose` research CLI
to enable request-local verification. Without this flag the existing reader
keeps its original decision policy. The promoted reader and ordinary dialogue
runtime are unchanged.

A bounded verifier can supersede a signed guess only when it derives a result
from the stem and exactly one supplied label agrees. It supports closed typed
expressions, signed consistency graphs under binary truth-teller assumptions,
explicit exchanges of single possessions and anchored calendar offsets.
It checks all components of a signed graph for contradictions and does not
assign a polarity to an unanchored component. The calendar verifier rejects
invalid civil dates and ambiguous numeric dates without a format. These are
limited symbolic operations. The implementation adds no trained parameters.
Unsupported statements return to the existing reader, which may still guess.
The inspection trace retains the parent margin and proof supporting a change.

On the original research host, use the existing locked data directories.
The public source revision for the twelve new JSON files in
`build/ariaes/r37/` is
[BIG-Bench Hard 9ee07bd](https://github.com/suzgunmirac/BIG-Bench-Hard/tree/9ee07bd481feebf959a6b59d61ea57bdcf30964d/bbh).
Use the filenames in `qa37_freeze.FAMILIES` and retain the preceding four
files in `build/ariaes/r35/`. The freeze command checks a precommitted digest
for the normalized form, original corpus hashes and release identity.

```sh
export OMP_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 VECLIB_MAXIMUM_THREADS=1
./build-kit run python3 -Bu LLM/bench/qa37_freeze.py
# Set FORM to the output directory from the previous command.
./build-kit run python3 -Bu tools/ogci/run.py "$FORM/inputs.json" "$FORM/Hermes.json" Hermes --gguf model-cache/Hermes-3-Llama-3.2-3B.Q4_K_M.gguf --cpu build/ariaes/ogci/cpu-f32 --width 32 --threads 4
./build-kit run python3 -Bu tools/ogci/run.py "$FORM/inputs.json" "$FORM/Qwen.json" Qwen --gguf build/ariaes/ogci/qwen.gguf --cpu build/ariaes/ogci/cpu-f32 --width 32 --threads 4
./build-kit run python3 -Bu LLM/bench/qa37_reason.py "$FORM"
# Set TRIAL to the output directory from the preceding comparison.
./build-kit run python3 -Bu LLM/bench/qa37_score.py "$FORM" "$TRIAL"
./build-kit run python3 -Bu LLM/bench/qa37_cli.py
for mode in protected history ogci wide closed repeat rotation
do
  ./build-kit run python3 -Bu LLM/bench/qa37_reason.py "$mode" || exit 1
done
./build-kit run python3 -Bu LLM/bench/qa37_dialogue.py
```

The task adaptations compare both orders with the same binary alternatives.
Report original and reversed presentations jointly as one item. Score
omissions as failures and disclose coverage. Separate unseen families from
new instances of previously studied operations. Neither is an official
generative benchmark score. The dialogue script creates a private shuffled
review packet and separate key. It cannot establish a human preference by
itself. Keep the seeded development OGCI, experimental human-reference
scale and independently judged evidence separate.

## Experimental shared understanding workspace

The opt-in reader shares a bounded interpretation of observations, roles
and constraints between free response, dialogue and binary questions. In
batch mode it can fill eligible abstentions only. It computes a value from
the question before checking for one matching alternative. A batch-local
cache shares that proof between reordered choices. Specialist review can
order the search, but the proof must stand independently. The state and
table operations are deterministic. This experiment adds no trainable
weights or persistent writes to the specialist bank.

On a research host with the authenticated artifacts described above, run
from the repository root. Supply one observation or question per line.
Use `/reset` to clear the current dialogue. Omit `--chat` for independent
requests, or omit both new flags for the preceding reader.

```sh
printf '%s\n' 'Kito outpaces Sol. Sol outpaces Pip.' 'Who is fastest?' '/reset' |
  ./build-kit run python3 -Bu LLM/reading_cli.py "$LANGUAGE_BIN" "$PROJECTIONS_JSON" \
    --evidence "$EVIDENCE_BIN" --quantities "$QUANTITY_BIN" \
    --verify --relations --compose --reason --workspace --chat
```

The regression runner requires the original private run archive, pinned
workers and release. It does not download data or regenerate missing keys.

```sh
export OMP_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 VECLIB_MAXIMUM_THREADS=1
./build-kit run python3 -Bu LLM/bench/qa40_ogci.py || exit 1
for mode in integration external wide history protected repeat closed rotation
do
  ./build-kit run python3 -Bu LLM/bench/qa40_workspace.py "$mode" || exit 1
done
```

Compare full, literal and review-disabled predictions separately. A gain
that survives both interventions cannot establish a learned routing gain.
The reader supports a limited range of English constructions. Unresolved
requests fall back to the existing reader or remain unanswered. This
experiment leaves the registered release and its default entry point intact.

The original OGCI lock includes the scorer source from before the model
rename. The separate OGCI command reads those three pinned files from local
Git history into an isolated temporary directory, authenticates them before
import and runs the original lock checks. It requires revision `6caf0c1c`.

## Experimental event binding

Append `--events` to the workspace command above. Omit that flag to reproduce
the previous workspace. The event reader can distinguish a previous holder
from a recipient and track several objects through a sequence of handoffs.
It also resolves positions and properties in explicitly oriented lists.
For instance, enter these lines in chat mode.

```text
Niko holds a brass token.
The brass token was handed to Zed by Niko.
Zed passed it to Aro.
Who held the brass token immediately before Aro?
Who received the brass token?
After the first transfer, who holds the brass token?
/reset
```

The first and third questions identify Zed. The middle question requires
clarification because two transfers match. The reader uses the existing
authenticated training projections to admit transfer verbs, with explicit
rules for sentence structure, event replay and positional reasoning. Queries
are bounded to 1,536 ASCII characters and at most 25 event premises. This is
a limited English parser. It cannot infer arbitrary pronouns, dropped facts,
or unstated spatial directions. It adds no persistent learned state.

Run from the repository root with the same environment and private archive
as the preceding study. The two freeze commands reproduce the study input
hashes in new directories. Evaluation uses the original pinned runs 10419
and 10211 with CPU Hermes outputs. It does not automatically substitute a
regenerated form or another reference model.

```sh
./build-kit run python3 -Bu LLM/bench/qa41_freeze.py
./build-kit run python3 -Bu LLM/bench/qa41_freeze.py --stories
./build-kit run python3 -Bu LLM/bench/qa41_cli.py
./build-kit run python3 -Bu LLM/bench/qa40_ogci.py --events
for mode in integration development wide stories external fresh history protected closed rotation diagnose repeat
do
  ./build-kit run python3 -Bu LLM/bench/qa41_events.py "$mode" || exit 1
done
```

The development scenarios measure coverage of the implemented grammar.
The external and story comparisons require correct answers in both orders.
The no-alias control removes the transfer verb projections. The diagnostic
classifies changes against both archived forms. The repeat check first
reproduces the original workspace predictions exactly, then requires two
identical runs of the candidate. It counts a previously omitted response as
a gain only when the frozen key confirms it. A wrong addition, a changed
prior commitment or a missing prediction fails the check. The separate
historical and supplemental margin checks still require exact replay.

## Experimental prose comprehension

Append `--prose` to the event reader to try bounded English descriptions
of rankings, activity windows, calendar changes, object properties and
exchanges. Omit it for the previous reader. For example, using the same
local assets as above, run

```sh
printf '%s\n' 'Three racers: Nix, Sal and Jun.' 'Nix finished above Sal.' \
  'Jun finished last.' 'Who finished second?' '/reset' |
  ./build-kit run python3 -Bu LLM/reading_cli.py "$LANGUAGE_BIN" "$PROJECTIONS_JSON" \
    --evidence "$EVIDENCE_BIN" --quantities "$QUANTITY_BIN" \
    --verify --relations --compose --reason --workspace --events --prose --chat
```

The premises put Sal second. The ordering solver tracks feasible prefixes
for at most ten participants (1,024 subsets). A partial order can establish
a rank even when other positions remain uncertain. The reader checks the
assertion against the feasible orders. It leaves unsupported or ambiguous
cases unanswered. Time windows assume one day and treat observed activities
as unavailable intervals. Rows without a stated orientation use reading
order. These are explicit parsing and constraint rules. No weights, training
data or persistent memories change.

The new draw holds out instances from the same twelve public families.
Run the freeze step first. Set `d` to the **new** output directory to
reproduce the local CPU reference without replacing archived predictions.

```sh
./build-kit run python3 -Bu LLM/bench/qa42_freeze.py
./build-kit run python3 -Bu tools/ogci/run.py "${d:?}/inputs.json" "$d/Hermes.json" Hermes \
  --gguf model-cache/Hermes-3-Llama-3.2-3B.Q4_K_M.gguf \
  --cpu build/ariaes/ogci/cpu-f32 --width 32 --threads 4
```

As in the prior study, the evaluation uses the pinned archive (run 16119
for the new draw). Check regenerated inputs and reference predictions against
that archive separately. The primary result requires both answer orders
correct. Report individual correct responses and attempts alongside it,
since abstaining and choosing incorrectly both miss the primary endpoint.
Use paired family comparisons with correction for both reference systems.

```sh
for mode in integration confirm external fresh repeat wide history stories protected closed rotation
do
  ./build-kit run python3 -Bu LLM/bench/qa42_prose.py "$mode" || exit 1
done
./build-kit run python3 -Bu LLM/bench/qa40_ogci.py --prose
./build-kit run python3 -Bu LLM/bench/qa41_cli.py --prose
```
