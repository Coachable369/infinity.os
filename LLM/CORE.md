# Ariaes Core 500M

Experimental CPU research model for InfinityOS. The development driver runs locally.
The installed command still uses the original Ariaes. Hermes remains independent.
No training prompt comes from user history, Hermes, the network or a private account.

## Design

The original 870,784-parameter transformer was trained from random weights.
Core freezes it and learns 512 spherical centroids over its final normalized
answer states. Each centroid selects an independent 128 → 3,808 → 128 ReLU
residual network. All 512 receive gradient updates. A zero output projection
gives each expert the backbone's initial function. One optimizer is resident
at a time. The 499,122,176 new neural weights, 65,536 centroid coordinates
and existing backbone total 500,058,496 parameters including the unchanged
image head. This is sparse capacity. The transformer still has three layers,
128 channels, 112 positions, 656 vocabulary items and a 48×48 image head.
The specialists cannot teach the attention cache to retain more information.

[Switch Transformers](https://arxiv.org/abs/2101.03961) motivates single-expert routing,
[Sparse Upcycling](https://arxiv.org/abs/2212.05055) motivates preserving a trained
backbone, and [Memory Layers at Scale](https://arxiv.org/abs/2412.09764) motivates
separating capacity from active compute. Ariaes's experiment places the correction
after attention and outside the KV cache. A greedy confidence guard keeps a
confident original decision intact and caps each logit change at 1.5. The adaptive
decoder therefore skips the entire router and expert on confident predictions.
This optimization relies on greedy selection. It would change sampling probabilities.

The model bank uses signed four-bit weights, one float scale per output row,
little-endian fields and a digest binding to the original model. A trusted
external SHA-256 is required to load it. Keep training.json with core.bin.
The caller supplies the resident bytes. Rust inference allocates no heap,
runs on a single CPU thread and makes no file, network or GPU calls. The host
driver reads and verifies the bank once at startup. The optional guide index
stores only training prompt forms and term weights. It may reformulate simple,
unambiguous prompts to canonical wording. It does not store answers or run commands.

## Reproduce

Run from the project root with the versions in requirements.txt and Python 3.11+
for training. The paired comparison requires the local Hermes GGUF whose digest
is pinned in bench/main.rs. The standalone Core driver does not load Hermes.

    ./build-kit run python3 -u LLM/core_train.py --threads 2 --epochs 3

Set RUN to the new LLM/runs/<build-id> directory printed by the trainer.
Use the reported digest from that trusted run. Build and exercise the bank.

    export ARIAES_CORE="$PWD/$RUN/core.bin"
    export ARIAES_SHA256="$(python3 -c 'import json,sys;print(json.load(open(sys.argv[1]))["sha256"])' "$RUN/training.json")"
    ./build-kit run cargo test --offline --release --manifest-path LLM/Cargo.toml -- --include-ignored
    ./build-kit run python3 -u LLM/bench/validate.py "$RUN"
    ./build-kit run python3 -u LLM/bench/compare.py --core "$RUN" --rounds 3
    ./build-kit run cargo build --offline --release --manifest-path LLM/Cargo.toml
    ./build-kit run build/cargo/release/infinity-ariaes --core 'stop an image job'
    printf '%s\n' 'explain infinityos' '7 * 8' | ./build-kit run build/cargo/release/infinity-ariaes --core

Large generated banks remain local under ignored LLM/runs. Training writes
a temporary bank and publishes it only after writing its manifest. The
--clean-only option reproduces the first experiment without prompt corruption.
The default adds masked-word examples, excluding collisions, and chooses a gain
on calibration prompts withheld from expert optimization. The frozen backbone
already saw the clean training pool. The validation split holds out phrasing,
not independent facts. Calibration losses use teacher forcing and decoded weights.
The native driver also quantizes activations, applies the guard and feeds back
its own predictions. Use the native measurements for decisions.

## First measurements on Apple M2 Max

The [training record](bench/results/training.json) covers 14,525 examples,
362,777 answer positions per epoch and three epochs on two CPU threads.
Training the experts took 110.8 seconds and peaked at 751 MiB RSS, excluding the
earlier backbone training. All 512 were trained, with 12 to 3,145 positions per
expert per pass. The bank and base occupy 258,784,718 bytes together.
This is a small specialization experiment, far short of foundation-model pretraining.

[Native validation](bench/results/validation.json) used 432 prompts and the full
112-position context. OS, chat and code columns count completions only. Arithmetic
uses numeric evaluation. The 18 reviewed C and Python functions each ran on two
test cases. Arbitrary generated code was never executed.

| Decoder | OS /32 | Chat /20 | Code /80 | Arithmetic correct /300 | Functions passed /18 |
|---|---:|---:|---:|---:|---:|
| Original | 30 | 18 | 75 | 299 | 18 |
| Core, guarded | 31 | 19 | 77 | 299 | 18 |
| Original + guide | 32 | 20 | 75 | 299 | 18 |
| Core + guide, adaptive | 32 | 20 | 77 | 299 | 18 |

The [unguarded run](bench/results/ungated.json) regressed to 291 correct arithmetic
answers and 61 code completions. Guarded Core alone still gave compiler advice
for an image cancellation. Manual review found the guide fixed that error,
image creation and the question about running locally. With the same guide,
Core added just two completions, Python counting and C printing. One arithmetic
and three counting requests still abstained. These are development examples
used during iteration. They cannot establish performance on novel tasks.

[Paired comparison](bench/results/comparison.json) used one thread, no system
guidance, fresh context, greedy generation, a 40-token cap per tokenizer, eight
prompts repeated three times, and rotating order. The timed region starts after
weight verification. The machine was shared with a running VM. Tokenizers and
reply lengths differ. Results are specific to this harness. Peak RSS includes the
process. Raw records are under bench/results, with identical later replies omitted.

| Engine | Returned text /24 | Peak RSS | Median first generated piece on returned replies |
|---|---:|---:|---:|
| Original | 15 | 2.6 MiB | 0.19 ms |
| Core, always route | 15 | 249.2 MiB | 0.35 ms |
| Hermes 3 Llama 3.2 3B Q4_K_M | 24 | 1,950.3 MiB | 2,069 ms |

The summary's first_ms also counts partial predictions subsequently discarded.
The table excludes those. Timing is internal inference time. The standalone
command buffers until completion. Six of eight Hermes replies hit the cap each
round. Hermes offered answers for the conversational and word-problem probes
Ariaes declined, but assumed other operating systems for file and memory questions.
Both Ariaes variants also declined the file paraphrase. The separate adaptive +
guide pass returned the same five responses per round with a 0.93 ms median
generation time on returned replies, compared with 4.84 ms for always routing.
Its timing was collected separately. No installed, voice or general parity claim
is supported. Keep Hermes as the default.

The next useful experiment is to expand the shared language vocabulary, context,
training diversity and reasoning coverage before increasing expert count. Lock a
new unseen evaluation set before tuning. Measure guide-only performance and
require an improvement over that control before shipping a larger bank.
