# Lite desktop chat over Infinity Fabric

## Installed test

Mainline `93337577` adds the receiver on full nodes and the automatic client on Lite. Both peers must run compatible kernels. The December 28 full ISOs support the earlier SSH feature only. The [desktop setup steps](../README.md#chat-from-the-desktop) use the normal peer policy and the user's AI provider choice.

The installed test boots private copies of two already paired disks with both installer drives empty. It checks the kernels on disk, authenticates both desktops, waits for the existing trusted peers to reconnect, and grants AI access through Settings. The older Lite account starts in Local only and explicitly switches to Prefer local. The test never runs a terminal command in either guest. It dismisses any terminal restored from a previous desktop session.

| Check | Evidence |
| --- | --- |
| Model placement | Lite has no locally ready Hermes. The ARM64 provider has native Hermes ready. |
| Discovery | With bilateral AI permission, the widget enters the paired ready state without an SSH client session. |
| Enter | The first question asks for France's capital. The provider generated 7 tokens and the widget received 31 bytes. |
| Send button | A follow-up asks for a river in that city. The provider generated 20 tokens and the widget received 78 bytes. |
| Delivery | For each turn the harness compares the request and provider turn IDs, terminal inference state, byte count and FNV-1a fingerprint of the provider output and the actual assistant message. |
| Revoke | Denying the peer AI access on Lite clears paired readiness and disables submission. |

First run manifest `20261229T174722153370Z-49296` records the protocol checks. Settings remained visible over part of the widget on that run. The harness now closes it using the native window controls and checks window visibility during both replies. The separate host test `20261229T174704982803Z-50511` covers a preserved offline draft, Local only, mismatched user/session, SSH-origin sessions and desktop exit.

## Cold boot and visual review

**Passed** under manifest `20261229T181400997796Z-51975`. Both machines booted from installed disks with the saved permissions. Lite had already discovered the provider when the test reached the desktop. No change to a setting or terminal connection was needed. Both turns and revocation passed again. The provider's first observed inference activity through completion took approximately 32 and 43 seconds respectively on these VMs. These figures exclude keyboard input and startup.

Reviewed `1/node-1/paired-widget-1.png` and `1/node-1/paired-widget-2.png` under `builds/validation/lite-paired/20261229T175850734646Z-51235/`. Both questions and replies are visible. Hermes answered Paris, then identified the Seine in Paris without the city being named in the second question. Settings and Command Window are absent. The microphone strip reads “Unavailable” in this VM without audio input. The model line shows “Hermes 3 | Paired node”. The earlier two incomplete screenshot runs are retained in the same directory as prior reports.

## Build and reproduction

- Lite ISO manifest `20261229T172514858133Z-47333`. SHA-256 `f8778e6f1126b2fbcf20b64c671feedc807d9141dc101fe1e79b06cc53c693e3`. The packaging checks include a fresh installation to a blank 32 GiB disk and detached boot to onboarding. The paired test uses a separate existing account with the same installed kernel.
- Lite installed kernel SHA-256 `826e4df85ac0e88e134078b64e3a0f19880b6607307f67bd4e63cf12fa37990f`. The test VM used one x86_64 vCPU and 8 GiB RAM.
- ARM64 QEMU provider manifest `20261229T172135587280Z-45797`. Installed kernel SHA-256 `fc5bc6e0d6546ecf25fdc03c480d2fc3a73346230f9445317a9f6e01a5269e2e`. The provider used four vCPUs and 20 GiB RAM.
- The standard ARM64 installed kernel was built separately under manifest `20261229T174650761969Z-50340`. The kernel at `builds/lite-provider/93337577/installed-kernel-aarch64.elf` requires a full installation with Hermes. Manifest `20261229T182258630631Z-52366` verifies both its checksum and the published Lite ISO checksum. No existing personal VM was upgraded.

To repeat with an accepted, stopped test pair, set `pair` to its evidence directory. The harness makes private disk copies and verifies the updated installed kernels before boot.

```sh
pair=builds/validation/lite-paired/20261227T190756280002Z-95282
./build-kit run python3 tools/lite-paired-installed-test.py --widget \
  --paired-source "$pair" \
  --lite-disk "$pair/1/node-1/installed.raw" \
  --lite-kernel build/x86_64/installed-kernel.elf \
  --provider-disk "$pair/2/node-2/installed.raw" \
  --provider-kernel build/aarch64/installed-kernel-qemu.elf
```

Review the two captures under `builds/validation/lite-paired/<build-id>/1/node-1/` for visible, complete replies and context continuity. The automated result does not grade prose. This scope covers typed Hermes chat, not voice, remote app actions, image generation or general desktop visual parity.
