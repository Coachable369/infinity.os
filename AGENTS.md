# InfinityOS Repository Rules

## Reusable design kit first — no exceptions

Before drawing, generating, or implementing any UI element from scratch, inspect
the reusable Infinity UI Design Kit in `assets/ui-design-kit/`, including the
default kit's documentation, assets, and component states. This check is mandatory
for every UI task, without exceptions.

- Reuse suitable existing kit elements rather than recreating them.
- Only create a new element after confirming the kit has no suitable reusable
  element; record that gap and add the new reusable element to the kit.
- Preserve the kit's documented geometry, transparency, styling, and interaction
  states when integrating its elements.
- `assets/ui-design-kit/default/sapphire-controls-reference.png` and
  `assets/ui-design-kit/default/sapphire-desktop.md` define the current approved
  sapphire-dominant control standard. Preserve explicitly selected Studio
  material overrides. Use the shared
  image-backed panel renderer and compositor-owned window frames; applications
  must not invent alternate outer borders, corner treatments, or focus states.
  Compare production-rendered pixels against this reference before acceptance.

Every applied UI element and interaction state across applications and OS base
features must meet at least 95% visual fidelity to its approved kit. Assess
elements separately; a whole-screen average cannot conceal a failing control.
Compare spacing, typography, palette, gradients, edge coverage, soft highlights,
and geometry at matched scale and state. Unverified elements remain open. Build
success and Studio/native sampler parity do not establish visual acceptance.

## Application workspace design and acceptance

Every internal app and every screen must expose editable, stable screen bindings
and follow `docs/application-screen-contract.md` for both UI and backend behavior.
Studio must edit real runtime-bound screens, not appearance-only forms or mock
canvases. Preserve shared action dispatch, lifecycle, authorization and persistence
when editing visuals. Incomplete adapters must remain recorded as open acceptance.

All new and updated application interfaces must follow
`assets/ui-design-kit/default/application-workspace.md` and the associated
component reference boards. Keep compositor title bars and application menu,
nav and toolbar heights fixed during window resize. Reflow content and anchor
panels instead of stretching controls. Explicit content zoom must preserve saved
geometry. Reuse the packaged UIKit tab states and shared controls; add reusable
components and their state specifications to UIKit when a genuine gap exists.
Compare native normal/maximized/restored and zoomed screenshots to the kit before
claiming visual parity. Record and fix mismatches; a successful build is not
visual acceptance.

## Desktop widget design and acceptance

Every new or redesigned desktop widget requires an AI-generated visual design kit
before implementation. Save the reference artwork and its specification under
`assets/ui-design-kit/default/`. Specify geometry, typography, chart and data
hierarchy, materials, drag handle, interaction states, animation and reduced motion.
Use the same kit in Infinity Studio and the installed OS.

Capture the production widget renderer at the reference size, compare it alongside
the kit, and correct discrepancies in layout, proportions, text, artwork, and
states. Verify keyframes and live data separately. A widget is complete only when
the implementation matches its kit 100%. For each specified size and state, compare
reference and actual pixels with identical data, font, scale, backdrop, and animation time.
Report any difference and keep acceptance open until corrected. Include the reference and render in the handoff.

## Shared architecture ports

Maintain one shared implementation for each feature across aarch64 and x86_64.
Select target-specific code through the build target/compiler configuration.
Keep CPU instructions, timers, worker startup, and device interfaces behind small
native adapters; do not fork application logic or introduce host-OS services.
Apply this rule to future ports as well as the speech stack. Verify both live and
freshly installed paths for each target before claiming that target complete.

## Build authority

Every build, test build, focused architecture build, compiler probe, Studio
build, and agent-performed verification build must run through the repository
build kit. Do not invoke `make`, `cargo build`, `swift build`, or subordinate
build scripts directly.

- Normal dependency-aware build: `./build-kit incremental` or `./build.sh`
- Clean release build: `./build-kit full`
- Focused profiles: `./build-kit x86_64`, `./build-kit aarch64`,
  `./build-kit tests`, or `./build-kit studio`
- Other bounded commands: `./build-kit run <executable> [arguments...]`
- Workspace inspection: `./build-kit audit`

The build kit owns cleanup policy, serialization, repository-local
temporary/cache paths, and run manifests. Incremental, focused, and custom runs
retain valid build products; full builds and explicit `clean` remove them. A
release or fresh-build claim requires `./build-kit full`. Adding a new build
entrypoint requires adding a named profile to `build-kit.toml` or invoking it
through `build-kit run`. No build may write project data outside
`/opt/codebase/infinity.os`.

Always prioritize ARM64 installer builds. When producing both architectures,
build, verify and publish the ARM ISO before starting x86_64 packaging. Retain
the normal parity and checksum gates for each architecture.

## Cycle handoff: usable installer ISOs

After each implementation cycle, produce updated ARM64 and x86_64 installer ISOs
in `./builds` through `./build-kit full` before declaring the cycle complete.
Verify release checksums and packaging/parity results, and report the exact ISO
paths and build manifest. If release generation fails, clearly identify the
blocker and do not present older ISOs as containing the latest changes. Building
an ISO does not update an installed VM or prove installed-runtime acceptance.

## Deprecation removal

A file marked or declared deprecated must be removed in the same change that
migrates its consumers. Do not retain deprecated source, assets, templates,
scripts, generated payloads, compatibility copies, or renamed backups in the
repository or build packages.

- Verify that runtime, build, installer, fresh-install parity, and test consumers
  have migrated before deletion.
- Delete the deprecated file and remove its packaging, manifest, dependency, and
  test references.
- If compatibility requires retention, the file is not yet deprecated; document
  the active compatibility contract and its removal gate instead.
- Deprecation warnings must not be silenced to preserve dead files.

## Correction-loop limit

Stop and report remaining acceptance failures after six unsuccessful correction
loops, rather than two. Avoid speculative rewrites between verification passes.

## Fresh-install parity is mandatory

Every implementation added to InfinityOS must also be included in the System Generation produced by a fresh installation from the ISO. This includes runtime components, services, manifests, policies, schemas, registries, fonts, artwork, other UI assets, and user-visible behavior.

- A feature is not complete when it works only in the live ISO.
- Update the installer payload and installed-boot path in the same change.
- Add or update an automated parity assertion for every new packaged component.
- Verify the installed system without the ISO attached whenever the affected component can be exercised at boot or runtime.
- Installer-only components may remain live-only only when explicitly identified as installer-only.

## Automated verification must be behavioral

Automated tests must verify observable behavior and state transitions. They must not use source text, rendered copy, log messages, symbol names, or command output strings as acceptance evidence.

- Do not use `grep`, `rg`, substring matching, snapshots of prose, or equivalent text searches as a test oracle.
- Exercise the implementation through a typed API, executable harness, VM interaction, artifact extraction, or state inspection.
- Assert structured values, binary/artifact contents, state changes, pixels/damage regions, protocol results, exit status, or other observable outcomes.
- Human-readable text may be emitted for diagnostics, but changing that text must not make a behavioral test pass or fail.
- Static lint checks may enforce code style, but they must be explicitly labeled as lint and must never be reported as behavioral verification.
- Existing text-oracle tests must be converted before they can be cited as evidence that a feature works.

## Application AI and voice controls

Every system and user application, including InfinityCode, must expose basic
open, close, focus, minimize, maximize, and restore operations through the shared
native application/window services and AI intent registry. Voice and typed AI
requests must use the same authorized dispatch path. Closing must preserve each
application's unsaved-work confirmation. Application acceptance must exercise
these operations; a launcher entry alone does not satisfy this requirement.

## Function documentation

Every function must have this comment header immediately above it:

```text
// ------------------------=
// FUNC: <name>
// DESC: <description>
// ------------------=
```

## Direct AI audio pipeline — accepted and frozen

The user reconfirmed acceptance on 2026-11-10: "This works. No more work on
audio pipeline. Freeze all direct audio pipeline assets, ensure we do not modify
those further. LLM can be modified at varying layers."

The accepted direct audio pipeline and all its supporting assets are frozen.
Do not edit, replace, regenerate with changed inputs, tune, refactor, upgrade,
or remove its capture, wake detection, recognition, generation handoff,
synthesis, playback, echo cancellation, interruption/follow-up behavior, or
startup/recovery orchestration without new explicit user authorization that
reopens the affected audio scope. This includes speech models, voice data,
PCM assets, native dependencies, configuration/defaults, and build/installer
inputs that determine that behavior on either architecture.

LLM models, inference, reasoning, prompts, memory, intent, AI Kit, and application
layers may change within their requested scope while preserving the accepted
audio interfaces, lifecycle, timing, ownership, cancellation, and speech output
contract. A generic LLM, UI, performance, build, or application request does not
reopen direct audio work. In shared files, change only unrelated sections. If a
requested change requires modifying the frozen pipeline, stop that portion and
obtain explicit user authorization; continue independent permitted work.

Consult [the protected scope inventory](docs/direct-audio-pipeline-freeze.md)
before adjacent work. Preserve the accepted working state, including existing
uncommitted changes; do not reset it to an older commit or silently absorb it
into another task. Routine builds may reproduce/package the unchanged pipeline
when requested, but must not silently change its assets or dependencies.
