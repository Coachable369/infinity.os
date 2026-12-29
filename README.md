# InfinityOS

InfinityOS is a freestanding, multi-architecture operating-system foundation.
Milestone 2 boots through the existing driver and cinematic display path into a
bounded startup selector, interactive Infinity Console, and typed Intent Runtime.

## Application SDK

Every installed system exposes the shared, read-only `/InfinitySDK` package to
all signed-in users. Start with its README and APIKit guide; copy examples into
your Documents folder to edit and run them. UIKit uses the OS's authoritative
Eclipse Precision assets and renderer. AIKit documents local-LLM action
integration through the native application interaction API.

Package an external copy with `./build-kit sdk-package`; verify it with
`./build-kit sdk-tests`. The archive is `builds/InfinitySDK.tar.gz`, with a SHA-256
sidecar. See [SDK guide](sdk/distribution/README.md) and the versioned source
catalog at `sdk/distribution/package.json`.

## Build and test

On macOS with Homebrew:

```sh
brew install rust llvm lld nasm mtools xorriso qemu
./build.sh
make test
```

`build.sh` is the only ISO publication authority. Every full or focused invocation
prints its complete command list before execution, verifies the complete native
model bundle from the emitted artifact, and writes release artifacts and checksums
to `builds/`:

- `build/test-media/InfinityOS-x86.bootmedia` — internal 32-bit BIOS smoke-test media;
- `InfinityOS-x86_64.iso` — x86_64 UEFI for Intel/AMD hosts;
- `InfinityOS-aarch64.iso` — ARM64 UEFI for VirtualBox on Apple Silicon.

Use `./build.sh --target aarch64` or `./build.sh --target x86_64` for a focused
release. Make targets emit internal `.bootmedia` only and cannot publish an ISO.

### VirtualBox on this Mac

Create a new VM with type `Other/Unknown (ARM 64-bit)`. The core boot path remains
usable at 512 MB, while the reference AI workstation profile uses 8 GB memory,
6 virtual CPUs, and a 16 GB dynamically allocated disk. Configure EFI firmware,
VMSVGA graphics, xHCI, and a USB Tablet. Attach
`builds/InfinityOS-aarch64.iso` as the VirtioSCSI optical disk. Put the writable
virtual hard disk on a separate NVMe controller: VirtualBox ARM currently marks
multi-target VirtioSCSI boot support as unimplemented, so a hard disk beside the
DVD on the same controller may not be published to UEFI Block I/O. This setup
has been booted, input-tested, and disk-discovery-tested locally with VirtualBox
7.2.16 on Apple M2 Max.

VirtualBox currently defaults a new ARM64 guest to a PS/2 mouse and keyboard.
That combination does not deliver pointer motion on its ARM machine. With the
VM fully powered off, apply the required input profile before first boot:

```sh
builds/configure-virtualbox-arm64.sh "<VM name>"
```

The helper verifies `USB Tablet`, `USB Keyboard`, and `xHCI` rather than merely
assuming that VirtualBox accepted the settings.

For normal use, start the VM through the guarded launcher:

```sh
builds/start-virtualbox-arm64.sh "<VM name>"
```

It repairs a powered-off VM before launch and refuses to start an incompatible
running configuration. `build.sh` also audits every registered ARM64 VM already
attached to an InfinityOS ISO, so rebuilding cannot silently leave one on PS/2.

Apple Silicon cannot run the x86 or x86_64 images through hardware
virtualization. Those artifacts are provided for Intel/AMD machines.

## Milestone 1 input and display slice

The UEFI targets now render generated high-resolution eclipse and transparent
glass-light emblem assets with a 120-step kernel-animated reveal, traveling pulse,
three persistent star/orb streams with luminous trails that trace the infinity
ribbon at 60 Hz, a gray loading-status bar, and a seven-row interactive command
surface with a mouse-driven menu to its right.
Typing `hello` produces `Hello there!`. x86_64 uses bounded PS/2 input. AArch64
currently uses typed UEFI keyboard and pointer bridges; native xHCI ownership
remains the next driver step.

## Milestone 2 console and intent foundation

After drivers initialize, InfinityOS presents mouse-hoverable Console and
InfinityOS Installer cards to the right of the CLI. The console supports bounded editing, exact commands, a small built-in
natural-language resolver, typed operations, an explicit future policy boundary,
serial-mirrored output, and a provider-neutral future AI interface. The startup
prompt uses a framebuffer-drawn infinity mark followed by `->`.

## Milestone 3A installation and storage

The x86_64 QEMU target can discover a real ATA virtual disk, explain the Infinity
Device/Container/Pool/Space hierarchy, build a typed whole-disk plan, require the
exact confirmation `ERASE`, create verified GPT and EFI structures, initialize
versioned Infinity metadata, install the System kernel, and boot from that disk
without installation media. Its graphical controls support mouse hover/click,
visible focus, Tab/Shift+Tab, all four arrow keys, Enter, and Escape.

```sh
make reset-test-disk
make install-test
make boot-installed
```

See [docs/INSTALLER.md](docs/INSTALLER.md), [docs/STORAGE.md](docs/STORAGE.md),
and [docs/STORAGE_FORMAT.md](docs/STORAGE_FORMAT.md).

See [docs/CONSOLE.md](docs/CONSOLE.md),
[docs/INTENT_RUNTIME.md](docs/INTENT_RUNTIME.md), and [docs/AI.md](docs/AI.md).

Individual developer targets remain available as `make x86`, `make x86_64`,
and `make aarch64`. See [docs/BOOT.md](docs/BOOT.md) for the exact sequence and
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for the milestone boundary.

## Intel Lite installer

[Desktop widget acceptance](docs/lite-widget-acceptance-20261229.md) covers paired Hermes inference. [Earlier terminal acceptance](docs/lite-installed-acceptance-20261227.md) covers SSH chat. Desktop chat requires a full node built with the paired widget receiver (mainline `93337577` or newer). Installing Lite does not update the provider.

Build the third installer with `./build-kit lite-x86_64`. The output is
`builds/InfinityOS-Lite-x86_64.iso`. It targets a single-socket x86_64 UEFI
PC with 8 GiB RAM and a basic framebuffer. The release check installs from
the ISO to an empty 32 GiB virtual disk with one virtual CPU and standard
VGA, then boots with the installer detached.

Lite packages the desktop, browser, native applications, Fabric and Infinity
Pool. The local Hermes, Qwen Coder, Bonsai and SDXL weight bundles are omitted.
Offline desktop use does not require a provider. To share resources, follow
[Connect installed InfinityOS nodes](docs/fabric-connect-nodes.md).
A compute job reserves memory on the node executing it. Pool objects use
storage on participating nodes. Accelerator availability depends on the
provider's driver and workload implementation.

### Chat from the desktop

1. Pair the nodes and enable mesh membership. In **Settings → Nodes & Mesh**, select the peer on each node. Under **Policy**, set **AI** to **Allow** on both. Keep resource sharing enabled on the full node. Grant this only to nodes whose local users you trust to request inference.
2. In **AI & Voice** on Lite, choose **Prefer local**. New model-free accounts default to this. Existing **Local only** accounts keep their choice until changed.
3. With Hermes selected in the desktop widget, wait for **Hermes 3 | Paired node**. Type a question and press Enter or click Send. No Command Window, SSH server or provider password is needed. The microphone status describes voice input separately.

Only submitted text is shared for inference. The remote model cannot run commands through this route or access the provider's desktop conversation. A follow-up can reuse the same private conversation while the lease is retained. Switching users, losing the Fabric session or revoking access invalidates the route. An interrupted turn is never forwarded to another peer. Choose **Local only** on Lite or set **AI** to **Deny** for the peer to stop sharing.

### Optional terminal chat

For terminal chat, enable SSH on port 22 on the full node and open a Fabric
session with it. On Lite, enter `fabric chat USER@NODE_ID` in Command Window,
using the provider account and full node ID. Confirm the SSH fingerprint
against the provider's `ssh status` output and sign in. Enter `ai ask`
followed by your message. The full node runs its own model. Press Ctrl+]
to disconnect. This is a separate terminal session from the desktop widget.
