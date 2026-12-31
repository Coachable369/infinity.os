# Adaptive Cognitive Fabric · research protocol 1

## Integration map before implementation

Inspected at eb4625a3. The registry selects 0.11.0. The experimental reader
from 0.12 is external and cannot publish. Neither is a new training target.

* `src/orbit.rs` owns three transformer layers, width 128 and 112 positions.
  `Model::step_with` exposes a normalized answer state after prefill. Its
  tokenizer can reject unfamiliar inputs. A failed encoding must stay visible.
* `src/specialist.rs` authenticates a paired bank and backbone. The selector
  compares 512 centroids and applies one Q4 128 → 3808 → 128 residual. The
  original adaptive confidence guard and text projection stay untouched.
  A feature-gated host probe can separately read a first answer state and
  apply a selected expert to a bounded intermediate state without changing KV.
* `Core::begin` already checks structured, perceptual, compositional and lexical
  paths before general decoding. The delayed memory probe clears state.
  Do not send retrieved text into the tokenizer as instructions.
* `verbal.py` exposes distinct 96 and 200 channel lexical planes. The CPU
  study uses the latter. Train mappings for distinct spaces, never infer
  equivalence from vector length. `experimental12.py` and `activation.py`
  provide independent frozen controls. No Hermes weights enter the fabric.
* `versions.py` gates publication. No fabric or profile API may register,
  overwrite, or promote a checkpoint. Preserve ordinary CLI and dialogue.
* Start with opt-in local development tooling. No kernel, installed system,
  UI surface or audio changes. Diagnostic traversal uses terminal text only.

## Sequence

1. Typed sparse links, quotas and counters.
2. Concept activation, real expert probes and bounded recurrence.
3. Separately fitted representation, analogy and event bridges.
4. Goal-anchored search, contradictory evidence, alternatives and stopping.
5. Explicitly authorized personal profiles with proposed updates and tests.
6. Contextual plasticity, retention, consolidation and safe portability.
7. Freeze everything before new evaluation. Compare on identical inputs.
   Keep negative results and record failures without editing the test keys.
