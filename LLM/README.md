# Ariaes • local CPU model for InfinityOS

Start a local conversation with `./LLM/ariaes --promoted --conversation`. In the InfinityOS Command Window, use `ai ariaes help`. The host CLI, crate, benchmark executable and environment variables now use `ariaes`, `infinity-ariaes`, `ariaes-compare` and `ARIAES_*`.

Existing private memory journals reopen in place. Keep the journal and its SQLite sidecars together. If journals exist under multiple names, the reader refuses to merge them. Frozen checkpoint tokens, protocol identifiers and archived evidence retain their original encoding. The [source transition](ariaes-source-transition.json) binds historical source checks to the reviewed Ariaes files. New checkpoints use `ariaes.bin`.

For an existing local research checkout, use a relative `build/ariaes` link to the original build cache if the new location is absent. Within the pose and roll review release directories, link the corresponding `ariaes-*-review` name to its original pinned executable. Never replace a registered worker with a new build.

See [Ariaes Core releases](RELEASES.md) for the current CPU checkpoint, version history and promotion policy.

The [promoted 0.13.0 reader](RELEASES.md) handles local choice questions through `--promoted` on native Core 0.11.0. It adds semantic interpretation and [CPU pose review](POSE_REVIEW.md). See [distributed associative memory and pathway pretraining](DAM.md) for the CPU learning study.

Inspect the opt-in [Adaptive Cognitive Fabric and CPU ablations](ACF.md) with `./LLM/ariaes --acf "friction force" --inspect`. The research reader does not replace the promoted checkpoint.

Try [local evidence selection and CPU experiments](GROUNDING.md) with `./LLM/ariaes --grounded notes.txt "question"`. Research only.

See the [two-form CPU assessment, training results and no-regression gate](STANDARD.md).

Read [instructions, examples and permissions](INSTRUCTIONS.md) and the [assisted CPU reasoning comparison](TENFOLD.md).

See the [matched assisted, unassisted and Hermes comparison](MATCHED.md).
Try the latest sequence checkpoint with `./LLM/ariaes --recall --stats`.

Try the [previous 500M model](COGNITION.md) with `./LLM/ariaes --cognitive --stats`.
Use `--cognitive-dense` for the compact checkpoint without its specialist bank.

Run the [human reference benchmark](HUMAN.md) with `./LLM/ariaes bench --human --fetch`.
After the initial download, `./LLM/ariaes bench --human` works offline.
Use `--hermes` for fresh reference inference. These experimental rankings use
a 100/15 scale and cannot certify human IQ.

Try **Ariaes Relations** with `./LLM/ariaes --relations --stats`.
Run `./LLM/ariaes bench --expanded` to compare the local Core bank against recorded
Hermes decisions, or add `--hermes` for live CPU inference.
See the [eight-faculty benchmark and transfer results](RELATIONS.md).

Try the **CPU-only Horizon experiment** with `./LLM/ariaes --horizon --stats`.
Run `./LLM/ariaes bench --faculties --hermes` for the eight reasoning categories.
See [results, review rubric and limits](HORIZON.md).

For the latest **unassisted CPU conversation experiment**, run `./LLM/ariaes --general`.
See [training, comparisons and limits](GENERAL.md).

For the **macOS interactive CLI**, multi-turn model and comparisons with Hermes,
see [Ariaes dialogue](DIALOGUE.md). Run `./LLM/ariaes` for chat or
`./LLM/ariaes bench --quality` for a local benchmark.

The original Ariaes is an experimental, single-turn transformer trained from random weights on original
English examples and synthetic graphics. The same decoder runs in the development
driver and the kernel. It consumes a prompt and returns text or a small RGB raster.
It has no access to accounts, files, microphone, shell execution or the network.
The command adapter checks permissions and saves requested images separately.

For the experimental sparse model and matched CPU measurements, see [Ariaes Core 500M](CORE.md).

## Try it

From the repository root, using the checked-in compressed weights and the cached
Rust math dependency:

    ./build-kit run cargo build --offline --release --manifest-path LLM/Cargo.toml
    ./build-kit run build/cargo/release/infinity-ariaes "How do I open the terminal?"
    ./build-kit run build/cargo/release/infinity-ariaes "write a python function to multiply two numbers"
    ./build-kit run build/cargo/release/infinity-ariaes --draw build/tmp/ariaes-preview.png "a purple circle"

The preview file must be new and its parent must exist. Inside a build that includes
Ariaes, use the local Command Window:

    ai ariaes help
    ai ariaes how do I open the terminal?
    ai ariaes explain a function
    ai ariaes write a c function to add two numbers
    ai ariaes draw a purple circle

The alias is `llm ariaes`. Access requires an authorized local session with AI chat
enabled. Images also require Personal Space write permission and are saved as new
PNG objects under Documents. Generated source is displayed, never run. Normal
command history rules apply. Desktop chat, voice and default model selection are
unchanged. No other model is loaded or queried by Ariaes.

## Architecture and limits

- Three causal attention blocks, four heads, 128 hidden channels, 256 intermediate
  channels, pre-RMSNorm, learned positions and greedy decoding. The vocabulary is
  learned from the training split. Input is English ASCII, at most 512 bytes.
  The combined prompt, answer and delimiters fit in 112 tokens.
- The CPU-only trainer uses PyTorch on the development machine. The shared
  no_std Rust decoder uses signed 8-bit weights and activations, 32-bit integer
  dot products, float scales and a fixed attention cache. The binary artifact is
  compiled into the kernel. Inference needs neither Python nor an accelerator.
  The working set in results.json covers weights, index and mutable state. Allow
  extra stack for local arrays, encoding, and ordinary OS services.
- The guide covers 32 OS topics and 20 conversational topics. Code generation
  covers small C and Python functions, counting, printing and hello world. Basic
  arithmetic exercises use single digits. It can confidently answer outside its
  knowledge and make mistakes even on familiar requests. Review suggestions.
  It has no reliable general knowledge, multi-turn memory, live system data,
  planning or general application generation.
- The image head predicts 48 × 48 alpha values plus one foreground RGB color.
  The decoder composites them onto navy. Eight silhouettes and nine colors are
  supported. The training target generator stays on the development host.
  Modifiers such as size and brightness vary prompt wording only. Photo and
  scene generation are outside this model's scope.

## Train, evaluate and package

Use the host packages listed in requirements.txt and an available C compiler.
Training reads data/guide.tsv and corpus.py. It requires no external corpus,
pretrained checkpoint, user history or network connection.

    ./build-kit run python3 -u LLM/train.py --threads 4 --steps 6000

The build ID names a new directory under LLM/runs with float32.pt, ariaes.bin
and training.json. The latter records the seed, host package versions, source
hashes, device, counts, peak process RSS, loss and weight digest. Float weights
are development-only. To stage a candidate set RUN to that directory and run:

    cp "$RUN/ariaes.bin" "$RUN/training.json" LLM/artifacts/
    ./build-kit run cargo test --release --offline --manifest-path LLM/Cargo.toml
    ./build-kit run cargo build --release --offline --manifest-path LLM/Cargo.toml
    ./build-kit run python3 LLM/evaluate.py

Check the new run's results.json and manually review review.json. Keep the
candidate and its evaluation together only after review. The release decoder
must contain the staged weights. Tests exercise malformed inputs, isolation,
local command authorization, denial and PNG ownership with a mock store.
Evaluation compiles or evaluates only functions whose bytes exactly match
the trusted corpus functions. Two numeric probes check each function. No
arbitrary model-generated code runs. Images are independently decoded with
Pillow and scored for silhouette intersection over union and color error.
Latency measures warm decoder calls, including PNG encoding for image requests,
excluding process startup and OS scheduling.

The development split holds out wording for known topics, two counting limits
and nine color/shape pairings. The same single-digit operand pairs occur in
training. These are narrow regression measurements. New phrasings in the
separate probe group are reserved for manual inspection, including out-of-domain
requests. Avoid treating development loss or template accuracy as broad ability.

The kernel Make dependencies include the weights and decoder. The standard ISO
freshness check compares embedded bytes to the training record and checks the
actual live and installed kernel payloads. For a release use ./build-kit full.
Verify the commands on both targets from the live system and after installation
with media detached. Confirm the generated PNG opens in the signed-in user's
Documents and that a denied session cannot create an object.

## First CPU run

The original retained candidate has 870,784 learned parameters and a 656-token vocabulary.
Training took 489.86 seconds on this host with four CPU threads, 6,000 updates
and 5,400,673 token presentations, including repetitions. Peak trainer RSS was
448,397,312 bytes. The quantized model is 900,502 bytes. At that measurement its index and mutable
state add 17,032 and 352,920 bytes respectively on the 64-bit validation host.
Combined these use about 1.21 MiB before stack and OS overhead.

The final decoder declines prompts with multiple unknown words or a small gap
between the top two text predictions. This is a heuristic, not calibrated confidence.
See artifacts/results.json for timed measurements. The 18 function prompts
passed both behavioral probes each. Other code examples were not execution
scored. The 300 arithmetic prompts yielded 299 correct results and one decline.
Mean mask intersection over union was 99.59% on 90 image prompts covering nine
withheld color/shape pairs. See artifacts/sample.png for a generated example.

Manual development review of 52 guide paraphrases yielded 46 appropriate answers,
four declines and two errors. Ariaes confused starting image generation with
cancelling it, and mistook a question about where it runs for a Python question.
The development examples guided a second training pass and abstention tuning.
On ten extra exploratory prompts it answered five appropriately and declined
five. None of these counts establishes general conversational ability or guest
performance. This model should remain opt-in.
