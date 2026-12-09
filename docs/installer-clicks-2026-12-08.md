# Installer USB mouse click recovery — December 8, 2026

Scope: repeated clicks in the ARM VirtualBox installer. No artwork, audio,
installer storage policy, or user VM changes.

## Input ownership

The loader now cancels a firmware interrupt reader before claiming a raw mouse
endpoint. Only a successful claim enables asynchronous native input. If ownership
cannot be established, the existing firmware path remains available instead of
installing a second competing reader. A synchronous fallback is permitted only
after the original reader has been removed or is absent.

This follows the UEFI single-transfer-per-endpoint contract in the
[USB I/O specification](https://uefi.org/specs/UEFI/2.11/17_Protocols_USB_Support.html).

The loader marks confirmed ownership in the existing reserved handoff field; the
kernel then retains that callback while the mouse is idle. Previously 64 polls
without a new report cancelled asynchronous capture, even for an idle, healthy
mouse. Older loader handoffs retain their previous fallback behavior. The
existing bounded press/release queue and installer action dispatch are reused.
Loader dependency tracking includes both pointer headers, so the packaged live
and installed loaders are rebuilt with the change.

## Behavioral evidence

Evidence root: `builds/validation/installer-click-dec08/`.

- The original ISO passed six spaced 80 ms clicks, but missed the second Continue
  with 15 ms press/release input (`baseline-quick-result.json`, manifest
  `20261209T011455174905Z-41137.json`). This reproduces dropped short clicks,
  rather than asserting every click always fails.
- The loader-only correction initially passed, then missed another short click
  after sustained movement (`candidate-repeat2-result.json`, manifest
  `20261209T011617362247Z-41192.json`). That candidate was not accepted.
- `tools/pointer-transport-test.c` exercises the production ownership helper with
  exclusive endpoint semantics, failed cancellation/registration, synchronous
  fallback, and preservation of actual queued press/release transitions.
- `tools/pointer-protocol-test.rs` exercises pointer parsing, ownership, queues,
  and the idle fallback policy for both old and confirmed-exclusive handoffs.
- `tools/installer-click-vbox-test.py` sends single press/release pairs through
  VirtualBox's USB mouse API. It verifies Welcome/Pool/Disk navigation against
  stable artwork pixels, excluding text, cursor, and animation. It does not retry
  a failed click. The disposable guest has only an optical medium and no writable
  disk; the user's VM remains untouched.

The final loader plus runtime correction passed all 18 single-click transitions
across three runs at 15 ms press duration, including consecutive clicks and
clicks immediately after sustained motion. Destination artwork error was zero
for every transition. Evidence: `exclusive{1,2,3}-result.json` and corresponding
screenshots; guest manifest `20261209T012247890700Z-41461.json`. The final Disk
Discovery screenshot was also reviewed visually. That page correctly reports no
disk because the disposable guest deliberately has none.

Focused C/Rust tests and ARM loader/kernel compilation passed under manifest
`20261209T012008486739Z-41290.json`. Candidate media assembly used manifest
`20261209T012234176269Z-41449.json`. No full-ISO byte comparisons were performed.

ARM delivery is pending.
No x86 runtime or installed-disk acceptance is claimed by this installer test.
