# InfinityOS Lite installed acceptance — 2026-12-27

Status: **incomplete**. The updated installer is available; paired AI inference has not passed.

## Updated installer

- `builds/InfinityOS-Lite-x86_64.iso` (about 4.5 GiB).
- Build profile: `./build-kit lite-x86_64`.
- Manifest: `builds/manifests/20261227T184803764492Z-94445.json`.
- SHA-256: `6424a4577db27e1309aa90299c7a2b10eeb80269d460bb665e88fdeda0eb6550`.
- Built from mainline `7197dc24` with the shared working tree, including current saved Studio assets. This is not a clean-release claim.
- Packaging freshness, Lite parity, native Python parity, unchanged audio packaging parity, checksum verification and fresh installation passed.

## Tested configuration and scope

Lite: x86_64 UEFI, one virtual CPU, 8 GiB RAM, 32 GiB disk, standard VGA. These are tested allocations, not measured minimum hardware requirements. Local large LLM/image-model weights are omitted. Full-node AI uses the explicit `fabric chat USER@NODE_ID` terminal session described in README; automatic desktop-widget remote routing is not claimed.

Provider: isolated installed ARM64 clone, 20 GiB RAM, two virtual CPUs, native Hermes model. Provider kernel is the retained `coder-installed/ready09` fixture; this is not a newly installed provider acceptance.

## Passed installed gates

- Lite installs from the updated ISO and boots with installation media detached.
- Both isolated disks reach authenticated desktops, preserving distinct node identities across cold boot.
- Native network configuration and bidirectional discovery work.
- Both operators confirm matching pairing verification data; trust survives reboot.
- Fresh Fabric sessions and enabled mesh membership pass on both nodes.
- SSH host verification and password prompt are reached from Lite.

## Remaining failure

The SSH client returns to disconnected state instead of authenticating the provider. No AI request has completed. The last typed client snapshot was `(magic, 1, 0, 0, 0, 10, 0, 0)`: disconnected with no received/sent application bytes.

Initial harness failures involved optional-camera validation after successful network setup, obsolete dock coordinates, slow emulated input exhausting the pairing ceremony, and password typing exceeding the server handshake deadline. The harness now uses the native keyboard launcher, preserves completed setup/trust, batches native keyboard input, and distinguishes remote transmitted bytes from the local editor length. Authentication still failed after those corrections; the final root cause is **not confirmed**. Do not extend security deadlines or report this as a model failure without further evidence.

Final failed run manifest: `builds/manifests/20261227T201525185813Z-96764.json`.
Evidence: `builds/validation/lite-paired/20261227T190756280002Z-95282/result.json` and `1/node-1/ssh-final-failure.png`. Prior attempt results and screenshots remain in that directory. Retry work stopped at the repository correction-loop limit.

The new `tools/lite-paired-installed-test.py` is an acceptance harness under development, not a passing regression. Its intended remaining gates are provider authentication, two independent native-model requests with observable returned replies, and clean disconnect. Inspect response screenshots to reject error-only or empty replies even if command counters advance. No physical Intel performance or new desktop visual-fidelity claim is made.
