# Automatic restart after a validated app update

User-requested app updates now include a launch dependency. Completion requires a native launch receipt; saving and validation alone cannot finish the plan. This supersedes the manual-relaunch behavior documented in `app-update-ready-2026-12-08.md`.

Python keeps the original app running during generation and isolated validation. Before replacing it, the controller checks the initiating session, editor revision, source object/version, request, task ID and application instance. It checkpoints durable app data before publishing the new source, then cancels and reclaims only the captured process through the ordinary native lifecycle. A bounded pending restart checks authorization again and launches the exact saved candidate with fresh process and application identities. Validation failure leaves the old app running. Failed cleanup, changed authority or changed source prevents launch and produces a failure rather than success.

Native C updates use the same launch policy and pin replacement to the captured application instance, source path and session. Automatic runtime-error repair remains validation-only; it does not replay an application.

No inference, audio pipeline, driver, or installer policy changes are included. Existing Studio and other unrelated edits remain uncommitted.

## Validation

- Editor staging, cancellation, source binding, continuation and runtime-repair checks passed. The initial aggregate command ended with an invalid additional Make target after its editor checks completed; that command is not a passing overall manifest.
- Focused native plan checks require validation and launch receipts in order. Source-intent checks reject stale goal/wrong-owner receipts and keep the updated plan executing until launch. Host debug source-intent tests run on a dedicated 64 MiB test thread because the macOS main-thread stack overflowed; this changes only the test harness.
- Final focused host checks passed: `builds/manifests/20261210T223614939397Z-69852.json`.
- Installed ARM acceptance passed: `builds/manifests/20261210T222825109448Z-69745.json`; details in `builds/validation/coder-installed/restart10/result.json`.
- Exact sequence: create a simple Python terminal calculator, then submit `Update the application. Implement a UI.`. No separate launch command was sent. The same object advanced from version 2 to 3; app instance 1 was replaced by instance 2. Both plan tasks completed only after native launch. Update generation, validation and restart took 142.4 seconds in this run; this change does not claim an inference speedup.
- Pointer interactions produced 12, 6, 42, 4 and 3.75 for independent addition, subtraction, multiplication, division and decimal cases. Division-by-zero followed by clear recovered to a correct result of 12. The rendered UI was reviewed in `builds/validation/coder-installed/restart10/node-1/updated-calculator-arithmetic.png`.
- Ctrl+C detached the replacement application and returned all 65,536 process pages. The isolated validator reclaimed its own pages separately. The original source was not modified during generation.
- This is a private disk-only QEMU ARM installation with refreshed current coding payload and no installer ISO attached. The preserved baseline and user's VirtualBox VM were not changed. No VirtualBox-specific, x86 runtime, audio regression, or new fresh-install claim is made. The C path compiled in the ARM kernel and shares the tested policy, but its restart was not exercised in this installed calculator run.

## ARM delivery

- Command: `./build-kit incremental --build-only --target aarch64`.
- Result: passed; manifest `builds/manifests/20261210T223748735189Z-69932.json`.
- Source commit: `6e29e50aa78eb43c1fd83cac450f81f077cdfadd` (pushed to mainline).
- ISO: `/opt/codebase/infinity.os/builds/InfinityOS-aarch64.iso`.
- Size: 30,300,063,744 bytes (28.219 GiB).
- Written: December 10, 2026 at 4:49:58 PM America/Chicago (22:49:58 UTC).
- Incremental ARM-only build; release tests and ISO checksums were skipped. Focused behavioral and installed-runtime checks above ran before packaging. The current user Studio edits were packaged but remain outside this commit.
- The superseded ARM ISO was removed to provide packaging space; receipt `builds/validation/auto-restart-package-space.json`. No user VM or VM disk was modified. Building this ISO does not update the existing VM installation.
