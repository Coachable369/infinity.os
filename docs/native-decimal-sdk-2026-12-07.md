# Native decimal SDK support

The C generation path previously required each model to invent decimal parsing,
formatting and overflow handling. The shared `infinity/decimal.h` API supplies
those operations with six-place fixed-point values, checked wide arithmetic,
bounded formatting and unchanged outputs on failure. It has no allocation,
floating-point dependency or runtime imports. The compiler input map and canonical
SDK package include the same header; the SDK package also includes its API guide.

## Evidence

- Build-kit `20261207T235228665098Z-4002.json`: decimal checks passed 2,009
  parse/format round trips and 30,405 arithmetic cases, including range boundaries,
  zero division, precision loss and output preservation. Both architecture objects
  compiled without undefined imports. SDK catalog payload checks passed. The
  unrelated candidate C behavior still failed clear; Qwen logit comparison failed.
- `20261208T000010614595Z-4597.json`: native ARM Clang compiled the extended
  SDK fixture in isolated hardware user mode and reclaimed its memory.
- `20261208T000234355587Z-4872.json`: native ARM LLD linked that object and the
  resulting application executed with the expected exit status 54, exercising
  decimal parsing, arithmetic, formatting and error atomicity. Memory was reclaimed.

These are focused SDK and disposable-guest checks, not installed desktop or new
ISO acceptance. No coding-model default, image backend or speech behavior changes
are included in this SDK change. Candidate quality and native inference agreement
remain separate open acceptance items.
