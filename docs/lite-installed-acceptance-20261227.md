# InfinityOS Lite installed acceptance — 2026-12-28

Status: **paired installed AI acceptance passed**. Final release packaging is in progress; the currently published Lite ISO predates the final admission correction.

## Installed evidence

Manifest `builds/manifests/20261228T202000932287Z-10698.json` passed:

- Installed-disk boot with installer media detached on both nodes.
- Persisted distinct identities, trusted pairing, enabled mesh membership and an established Fabric session.
- Eight native SSH host-key connections, then password authentication.
- Two consecutive real Hermes requests, with complete replies of 249 and 137 bytes received and displayed on Lite.
- The provider remained at its locked login screen during both requests.
- Clean operator disconnect.

Evidence directory: `builds/validation/lite-paired/20261227T190756280002Z-95282/`. `result.json` separates automated checks from manual visual review and records `accepted: true`. Reviewed images are `1/node-1/paired-ai-response-2.png` and `2/node-2/locked-provider-after-remote-reply.png`. This is verification of terminal replies and provider lock state, not whole-desktop visual fidelity.

Tested kernels:

- Lite x86_64: `694fb11ae45bcc215db1da59dc953aee0d5af14a4d9739f94517f1cda3652a5e`.
- Full ARM64 QEMU provider: `8be36c0587792be1346a57943952dee86f7f0d00358e29917c12be718fad54ef`.

Lite used one x86_64 vCPU, 8 GiB RAM and a 32 GiB disk. The full provider used four ARM64 vCPUs, 20 GiB RAM and a 64 GiB disk. These are tested allocations, not measured physical hardware minimums. Native guest networking, SSH and inference were used; no host inference service substitutes for the full node.

## Confirmed causes and fixes

1. **Password test input:** the original keyboard burst did not deliver the complete masked password. Four-character acknowledged batches and a separate Enter corrected the harness. Native password client/server interoperability also passed (`20261228T163922066389Z-99430.json`). Credentials do not enter transcripts or diagnostics.
2. **Remote generation cancelled by desktop locking:** the trace captured `cancel_chat` from `kernel/core/console.rs:4478` rolling back an active remote classifier. Desktop cancellation now leaves independently authorized remote leases intact. Exact remote cancellation, credential revocation and ordinary local cancellation remain enforced. Commit `a3819193`.
3. **Intermittent provider unavailable:** manifest `20261228T200651338613Z-9070.json` recorded admission `[magic,1,205,1,4,4,1,1,1]`: Trusted peer, discovery Offline, enabled membership, live session and native link. Only the discovery presentation hint rejected it. `NodeRuntime::paired_chat_session` now uses the exact trusted peer, membership and unexpired established session. A native link and normal SSH authentication are still required. Commit `32a0abac`.

Focused behavioral regressions passed:

- `20261228T180251140489Z-4887.json`: two real model replies despite desktop cancellation, plus unchanged local cancellation.
- `20261228T180415048627Z-4915.json`: separate-user isolation, local logout, exact remote cancellation and credential revocation.
- `20261228T201537842800Z-9244.json`: real discovery expiry preserves session admission; revoked/restricted trust, disabled membership, closed/missing sessions, wrong peer and expiry deny it.

Earlier installed manifest `20261228T183534642665Z-5797.json` additionally exercised the desktop transitioning into Locked during the second active request, with cancellation call-site 4478 observed and both replies completed. The final run started its AI requests with the provider already locked.

## Packaging

Final clean ARM64/full x86_64 release build and final Lite publication are pending. Do not treat the older full-node ISOs as containing the remote-ownership fix.

The preceding trace-bearing Lite ISO passed packaging, payload parity, checksum verification, fresh blank-disk installation and detached-media boot in `20261228T195144033223Z-8694.json`. Its SHA-256 is `cc17c746d7772a81a02b7bf925de729abb0325f94a9527f91cd8a3c2c22fe96c`; it predates commit `32a0abac` and is not the final delivery artifact.

## Boundaries and diagnostics

Remote AI is explicit Command Window chat through `fabric chat USER@NODE_ID`, then `ai ask ...`; automatic desktop-widget routing is not claimed. Authenticated SSH sessions retain their documented five-minute absolute lifetime. One test received and rendered both replies before expiry during its final paint wait; expiry is now recorded separately from delivery and operator disconnect. No security deadline was increased.

`INFINITY_PAIRED_CHAT_SNAPSHOT` records only admission clock and peer/trust/reachability/membership/session/link flags. `INFINITY_REMOTE_ADVICE_SNAPSHOT` records coherent content-free phase, generation state, token/output counts, terminal reason, model ID and desktop cancellation call-site. Neither exports credentials or conversation content.

Original user disks, identities, recovery artifacts and Bluetooth evidence are preserved. Acceptance writes are confined to isolated clones. Direct audio implementation and inputs were not changed. Prior failed attempts and their manifests remain available in the evidence directory.
