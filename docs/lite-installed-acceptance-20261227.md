# InfinityOS Lite installed acceptance — 2026-12-28

Status: **final Lite ISO published; paired installed AI acceptance passed with its exact installed kernel**. Matching full ARM64 and x86_64 installers are also published. The broad clean-release suite did not finish; see Packaging below.

## Installed evidence

Manifest `builds/manifests/20261228T223045723900Z-36681.json` passed after both acceptance disks were updated to the cleanly rebuilt kernels:

- Installed-disk boot with installer media detached on both nodes.
- Persisted distinct identities, trusted pairing, enabled mesh membership and an established Fabric session.
- Eight native SSH host-key connections, then password authentication.
- Two consecutive real Hermes requests, with complete replies of 249 and 137 bytes received and displayed on Lite.
- The provider remained at its locked login screen during both requests.
- Clean operator disconnect.

Evidence directory: `builds/validation/lite-paired/20261227T190756280002Z-95282/`. `result.json` separates automated checks from manual visual review and records `accepted: true`. Reviewed images are `1/node-1/paired-ai-response-2.png` and `2/node-2/locked-provider-after-remote-reply.png`. This is verification of terminal replies and provider lock state, not whole-desktop visual fidelity.

Tested kernels:

- Lite x86_64: `7ed6617439cd3942c525a70bdb10d28caf1b84511aabf3eb831af86b79d702dc` (1,375,310,976 bytes).
- Full ARM64 QEMU provider: `89c7394ecc132f2881d76548c3b2ba6b1e7d64934249e3573daa700cdc3528b3` (1,411,748,112 bytes).

Artifact comparison manifest `20261228T222929925943Z-36646.json` identified changed hashes after the clean rebuild, so the earlier paired pass was not carried forward. Disk update manifests `20261228T223005284083Z-36656.json` and `20261228T223016921541Z-36663.json` verified the written ranges; the final harness independently verified both installed kernels before boot. Prior accepted kernels and results are retained separately.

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

Published on 2026-12-28 through build-kit profiles invoking the repository build authority:

| Installer | Build manifest | SHA-256 |
| --- | --- | --- |
| `builds/InfinityOS-Lite-x86_64.iso` | `20261228T215231468781Z-71083.json` | `5b2fd409b00d614a373cfa26feb42fd917e6fea27e54de91d452c1db33eebd29` |
| `builds/InfinityOS-aarch64.iso` | `20261228T213343960981Z-67207.json` | `e7f12624c68265df6517f488dd1df5f96390259d7afae73ba6cf9fb312e0aca0` |
| `builds/InfinityOS-x86_64.iso` | `20261228T224800292669Z-36816.json` | `6e5934c2d7041dafcd23bbff8c59fbdad7559fe6058f11ec8255e553fc9a1c3a` |

The final Lite profile passed kernel freshness, payload parity, Python and audio packaging parity, checksum verification, fresh blank-disk installation and detached-media boot. Its installed test disk is retained under `builds/validation/lite-x86_64/20261228T215231468781Z-71083/node-1/installed.raw`. Full installers passed their complete bundle, kernel freshness, UI/SDK/compiler/audio packaging parity and checksum gates. ARM was published before full x86_64 packaging.

`./build-kit full` was attempted in `20261228T203701036637Z-10874.json`. It passed preflight checks and built ARM bootstrap media, then stopped at the packaging space guard (37,096 MiB required, 12,237 MiB available). Consumed staging, compiler caches and obsolete generated installer copies were removed; no installed VM disks or recovery snapshots were deleted. Packaging resumed through `package-aarch64`, `lite-x86_64`, and `package-x86_64`. **The complete broad regression suite remains deferred; these are verified packaged installers, not a successful clean-release-suite claim.**

## Boundaries and diagnostics

Remote AI is explicit Command Window chat through `fabric chat USER@NODE_ID`, then `ai ask ...`; automatic desktop-widget routing is not claimed. Authenticated SSH sessions retain their documented five-minute absolute lifetime. One test received and rendered both replies before expiry during its final paint wait; expiry is now recorded separately from delivery and operator disconnect. No security deadline was increased.

`INFINITY_PAIRED_CHAT_SNAPSHOT` records only admission clock and peer/trust/reachability/membership/session/link flags. `INFINITY_REMOTE_ADVICE_SNAPSHOT` records coherent content-free phase, generation state, token/output counts, terminal reason, model ID and desktop cancellation call-site. Neither exports credentials or conversation content.

Original user disks, identities, recovery artifacts and Bluetooth evidence are preserved. Acceptance writes are confined to isolated clones. Direct audio implementation and inputs were not changed. Prior failed attempts and their manifests remain available in the evidence directory.

## Original VM restoration

`infinityos-4` was restarted under the repaired GUI runtime, with VM UUID `e218a05f-3f1e-4f7f-a855-8c57c6c60d5d` and attached VDI UUID `3085101a-55f3-454a-bcae-af003d8df89c` unchanged. Manifest `20261229T022826590618Z-42680.json` records the detached host launch; a subsequent independent query confirmed `running` and `GUI/Qt`. This restores the existing installation; rebuilding the ISO does not upgrade that installed disk.

The first launch exposed a missing serial-log directory after clean-build scratch cleanup (`VERR_FILE_NOT_FOUND`). The host launcher now recreates configured file-mode UART parent directories without truncating existing traces. Executable fixture regression `20261229T020448307841Z-42269.json` passed missing-directory, paths-with-spaces, existing-trace preservation, repaired-runtime and explicit-stock cases. The updated helper was copied beside the installers in `20261229T020506464235Z-42562.json`; it is a host helper, not a guest kernel or audio-pipeline change. A detached host session is used for agent launches so the VM survives completion of the command session.
