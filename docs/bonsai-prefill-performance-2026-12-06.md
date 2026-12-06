# Bonsai prompt prefill — December 6, 2026

## Scope

Reduce prompt processing time while keeping the pinned Bonsai model, 4096-token
context, token framing, quantization, numerical equations and output unchanged.
The direct audio pipeline, worker reservations and existing service pump remain
unchanged. ARM installer delivery and installed latency are separate acceptance.

## Implementation

Three nonpredictive prompt tokens now traverse each layer together. Attention
and recurrent operations retain their causal token order; gate, up and down
projections reuse each packed weight row across three independent Q8 activation
records. The final prompt token still performs normal vocabulary prediction.
Gate and up share their transformed, quantized input. MRoPE angles are computed
once per token and retained across layers.

Each activation record fits the existing worker mailbox: scale floats followed
by packed Q8 bytes. The batch adapter writes row-major triples, claims at most
eight weight rows (24 output values), and keeps the existing background/voice
reservation and cancellation protocol. Production batching is selected only
when ARM DotProd is available; other targets retain the existing single-token
path. The portable batch kernel remains an exact numerical reference.

The committed recurrent bank remains immutable throughout a batch. The existing
alternate bank stages final state; one extra per-layer scratch region holds
intermediate state. A batch advances history and committed progress only after
all layers finish. Cancellation or failure restores the original committed
position, and later single-token continuation overwrites speculative KV entries.
Additional engine scratch is 1,033,164 floats (4,132,656 bytes), within the existing
1280 MiB arena. No boot allocation, model payload or worker capacity was increased.

## Behavioral evidence

- Initial host manifest: `builds/manifests/20261206T182826028822Z-34982.json`.
- Full-model comparison checks every completed logit bit against sequential
  prefill, including a nonzero prefix, malformed-input admission, cancellation
  after later-layer state writes, single-token continuation and rewind replay.
- The real Service harness checks committed progress, absent premature output,
  cancellation/reset and first-token delivery (35 prompt tokens, 11 batches).
- Operator checks cover distinct activations, maximum width, odd row counts,
  byte-unaligned weights, row-major output and write boundaries.

The first native three-token implementation passed exact final-logit comparison
but improved a 30-token prompt only from 8.703 s to 7.826 s. This preliminary
single-pair result is not the final performance claim. The subsequent refinement
pre-deinterleaves Q8 bytes once per activation and uses hardware half conversion;
final alternating-order measurements are recorded below when complete.

## Final measured result

The refined native probe uses the freestanding ARM soft-float target, production
memory helpers and existing matrix workers in a private strict-alignment HVF
guest. It warms the engine, resets sequence state, then runs sequential, batched,
batched and sequential prompt evaluations. Every run has the same 30 tokens and
identical final logit bits; the model, context and arithmetic are unchanged.

| Thirty prompt tokens | Run 1 | Run 2 |
| --- | ---: | ---: |
| Sequential | 8.680 s | 8.613 s |
| Batched | 6.671 s | 6.565 s |

Across both runs, throughput rises **30.65%** and prompt-processing time falls
**23.46%**. This is engine-only prefill, not installed desktop time-to-first-token.

- Native manifest: `builds/manifests/20261206T183509668098Z-36578.json`.
- Binary receipts, parsed timings and source identities:
  `builds/validation/bonsai/native-arm-1796582115378820000/`.
- Refined full-model state and Service checks:
  `builds/manifests/20261206T183403713957Z-36285.json`.
- Matched host projection check:
  `builds/manifests/20261206T183458387178Z-36570.json`; 1000 three-projection
  iterations took 13.452 ms sequentially and 6.574 ms batched, with exact output
  equality. This isolates the weight-reuse kernel and excludes whole-model costs.

The final native sequence compares both paths in one executable and uses a
four-byte-aligned float arena plus byte-aligned tensor reads under strict
alignment checking. The engine adds no background work or priority changes.

The `--prefill-checks` host harness exercises fast batches on ARM DotProd. On an
unsupported ISA it instead verifies that batch admission leaves the sequence
unchanged and the existing single-token path reproduces every expected logit.
No x86 installed performance claim is made.

## Combined installed measurement

The same 564-token calculator prompt in the authenticated, disk-only private
QEMU/HVF fixture reached its first token in **162.267–162.486 seconds**, down
from **211.337–211.552 seconds**. This is approximately **49 seconds / 23.21%
less waiting**. Decode throughput was 2.463 tokens/second over 60 seconds,
essentially unchanged from 2.449. Initial generation remains excessively slow.

The real editor displayed live draft changes while its committed document
remained untouched. Editing cancelled generation, cleared progress, preserved
the edit and did not trigger compilation. Authentication remained valid.
The fixture used eight CPUs and 32 GiB; the user's VirtualBox VM was not changed.
This does not establish fresh-install acceptance or completed application quality.

- Result: `builds/validation/bonsai-installed/prefill-opt/result.json`.
- Manifest: `builds/manifests/20261206T184021320797Z-37252.json`.
- Combined kernel receipt:
  `builds/validation/desktop-repaint-dec06/ai-prefill-inputs/receipt.json`.
