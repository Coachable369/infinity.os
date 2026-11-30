# Studio App Design integration status

The required replacement is the [application screen and backend contract](application-screen-contract.md).
It applies to every app and every screen. The adapters below are legacy appearance
coverage, **not** evidence of WYSIWYG screen bindings.

## Runtime-bound canvas pilot

Text Editor now has a native-rendered screen canvas for its File/Edit/Selection/View
menu targets, Save action, document tab, tab close, New control and terminal actions.
A separate unsaved-changes canvas binds the actual Save, Discard and Cancel controls. Studio edits
parent-relative logical geometry and anchors, with drag, resize, snapping,
inspector fields and undo/redo. Its locked menu/document rows preserve fixed
header heights. Unsupported text/material/visibility changes are rejected rather
than saved and silently ignored by the OS.

`runtime/install/System/app-screens.json` and
`assets/ui-design-kit/default/app-screens.bin` are written atomically. The native
editor uses the bounded binary adapter for both painting and hit rectangles.
`app-screen-bindings.json` defines the supported runtime binding inventory.
Settings' existing eleven native screen canvases are also reachable under App
Design; they retain their existing template runtime.

Verification so far: transactional validation/save/reload tests; actual native
pixel comparison after moving File; native menu hit rectangles at normal,
maximized, doubled system scale and restored dimensions; native unsaved-dialog
pixel changes and action hit regions after moving a button. The dialog explanation
now wraps within its panel rather than overflowing the right border. These are not installed
VM or complete command-dispatch verification. The native preview calls the
production painter, not a SwiftUI imitation.

This remains a partial migration. Text Editor document content and remaining secondary screens, and the
other internal applications still need complete element adapters. No all-app
WYSIWYG acceptance or updated ARM publication is claimed.

Studio's left sidebar contains **App Design**. App identities are fixed; authored
appearance is stored in `runtime/install/System/app-design.json` and a native
128-byte-per-app title projection in `assets/ui-design-kit/default/app-design.bin`.
Both files are saved in one transaction. App-specific designs are opt-in, preserving
factory layouts until enabled. Shared materials remain controlled by UIKit.

## Implemented adapters

- InfinityCode: title, menu alignment, content inset, inspector side/width.
- Infinity Memory: title, menu alignment, content inset.
- Infinity Fabric: title, menu alignment, content inset.
- Media Player: title and content inset (no menu or inspector options).
- File Navigator, Text Editor, Command Window, Task Manager, System Settings:
  native title projection. Menu/content placement adapters remain outstanding.

## Open acceptance

This is an incomplete implementation of the all-app editor request.

- Browser, World Shift and Holographic Desktop title adapters.
- Native application menu and content layout adapters, using shared paint/input
  geometry rather than paint-only offsets.
- Full region editing/preview for app-specific controls, beyond workspace settings.
- Python app rendering in the installed OS, resize/zoom and action-dispatch proof.
- Production screenshots compared with the application workspace kit.
- Updated installer publication and installed disk-only parity.

No audio pipeline changes are part of this work. x86 publication remains on hold
under the user's Fabric acceptance instruction.

## Header preview QA (2026-11-29)

Unsaved application titles now travel to the native preview through the same
validated binary projection used by installation. Changing a title invalidates
the screen preview. Text Editor and Settings consume that projection rather than
hard-coded captions; their labels are clipped before the window controls.
The Settings title uses the same application-label typography as Text Editor.

Native pixel checks cover title edits and undo for Text Editor and Task Manager,
and maximum-length title clipping in Settings. Captures are under
`builds/validation/app-scene/*-header.png`. These are production-painter previews,
not installed-VM proof.

Header acceptance remains open: Task Manager's preview omits the running app's
File/Performance menus, Command Window and File Navigator still place menus in
the title row, and the shared app-scoped command row is not integrated across
all applications. Specialized Browser, World Shift and Holographic Desktop
surfaces still lack title adapters. Do not interpret the title-preview checks as
all-app chrome consistency or complete WYSIWYG coverage.

## Studio save regression verification

The isolated project fixture normalizes artwork paths before deduplication and
includes the runtime binding registry. Decorative-layer and accessibility fixtures
now exercise the intended built-in screens without overwriting user-authored
biometric screens. The full Studio suite passed 203 tests; subsequent scene and
dialog changes passed their focused behavioral and native-pixel checks.

Evidence: `builds/validation/app-scene/studio-save-final-suite.log`,
`dialog-checks.log`, `dialog-wrap-check.log`, and `editor-unsaved.png`.
These checks do not establish complete application coverage or installed-VM parity.

## Memory runtime binding progress

Memory now consumes the shared scene registry for its menu, fact capture, search,
collection region and status bar. Saved geometry updates real widgets and retains
existing callbacks. Invalid reloads preserve the current scene. The shared placement
adapter uses outer-box coordinates, independent of Tk frame padding. UIKit dropdowns
now apply field padding once; the Memory workspace uses the kit's 18-pixel body font.

Host behavioral checks exercise compact/normal/expanded bounds, menu actions, saved
geometry reload, invalid-binding rejection, and sufficient dropdown text height.
`builds/validation/sapphire-coverage/memory-host-uikit.png` records the host render.
Individual category/metadata children, native Studio preview, and installed OS visual
acceptance remain outstanding. Studio does not expose an unsupported Memory canvas.

## Task automation screen bindings

Task Manager's Services and Scheduled Tasks each expose browse, create, edit and
remove screens, including their compact variants. Studio previews call the native
production painter. Saved control geometry is shared by painting, hit detection
and choice-popup placement. The minimum-width layout keeps action buttons apart;
resizing extends fields and preserves button heights.

Verification: 205 Studio tests passed, followed by the focused native-pixel edit
and resize test after the minimum-width correction. The native harness checks
relocated Save hit targets, clip parity, draft preservation and keyboard traversal.
Captures are in `builds/validation/app-scene/tasks-{compact,maximized,normal,moved}.png`.
These are production-painter host captures, not installed-OS verification.
Catalog and definition headings, form labels, deletion details and read-only rows use registered
geometry as well. Native pixel checks confirm a moved heading changes only its
bounded region. A second native check verifies relocated deletion guidance; the
minimum-width deletion screen is captured in `tasks-delete.png`. All six focused Studio save/undo/reload tests pass. The current
production-painter capture is `builds/validation/app-scene/tasks-details.png`.
Processes dashboard bindings, shared full menu/search chrome, and complete
all-app coverage remain outstanding.

Memory's collection and inspector regions now also expose their headings, record
area, editor, category/metadata regions, pagination and action buttons through the
scene registry. Scene geometry owns the split instead of a separate runtime sash.
Action buttons use the shared stretchable UIKit states, avoiding fixed-size image
edges when Studio changes a button's width. Host checks cover saved Save-button
movement, retained draft data and clipboard actions after reload, in addition to
minimum and expanded window bounds. Individual metadata/category children and the
native Studio preview are still outstanding; this is not full Memory acceptance.

## Studio consistency QA — 2026-11-29

- Screen changes, geometry edits, theme changes and viewport changes now gate the
  canvas image and editing handles on the matching completed native render.
  Previous-screen pixels cannot be edited under a new screen's handles.
- Save/reload, undo/redo, fixed-header anchoring, invalid binding rejection and
  binary parent-relative geometry are covered by the focused AppScene suite.
- Removed the unused `tools/installer-designer/build/tmp/app-scene-integration.bin`.
  The test now inspects encoded geometry directly and no longer emits this orphan.
- Appearance profiles and their runtime loaders remain active compatibility
  consumers and are retained. Uploaded artwork and user-authored templates are
  preserved. These are not obsolete just because migration is incomplete.
- Full all-app WYSIWYG and installed sapphire visual acceptance remain open as
  detailed above; this QA pass does not establish an all-screen visual match.

Current verification: six AppScene tests and 24 NativePreview tests passed.
Studio packaging manifest: `20261129T193048636304Z-95766.json`.
Native-preview manifest: `20261129T193213713896Z-95969.json`.
Reviewed refreshed `editor-maximized.png` and `tasks-compact.png` production
captures. The compact Tasks screen still lacks the standard full menu/search
header; the existing coverage gap remains open.

## Native menu-row migration — 2026-11-29

Command Window and Task Manager now separate File/Performance (and terminal
Preferences) from the fixed title row. The native menu row is 36 logical pixels;
menu labels use the shared 16-pixel application typography. File closes through
the existing guarded application handler. Task automation screens expose real
File and Performance geometry in Studio; popup painting and pointer dispatch
follow those bindings. Compact forms retain sufficient minimum height.

The ARM kernel check passed (manifest `20261130T031401420379Z-5012`). Native
behavioral/pixel checks passed (`20261130T031330223847Z-5000`), including relocated
menu targets at normal/enlarged/restored sizes, plus existing task form checks.
Seven AppScene tests passed, including exact Swift encoding equality with the
packaged runtime binary (`20261130T030429286998Z-3775`). The current host
production-renderer capture is `builds/validation/app-scene/tasks-menu-create.png`.
This is not installed-OS verification or all-app visual acceptance.

Remaining: shared app-scoped search rows, complete screen/control bindings for
all catalog applications, title typography parity, and installed normal/maximized/
restored captures. Generic window geometry now reserves the menu band; authored
application consumers must be reviewed before release. No updated ISO has been
published for this migration. The audio pipeline is unchanged by this work.

## Editor search row (2026-11-29)

Text Editor now reserves a fixed 48 px search row below its 36 px menu.
The Find entry and app-assistant action have real Studio geometry bindings,
shared by painting and pointer routing. Find accepts input in that row, uses
existing next-match behavior, and closes without moving the document viewport.
Clicking an active Find field preserves its query. The assistant action uses the
existing app-scoped command handler.

The shared title painter uses fixed 20 px Inter semibold and a centered 28 px
line box. Title glyph coverage is invariant under window resize.

Native geometry checks cover normal, maximized, doubled density and restored
sizes. `builds/validation/app-scene/editor-inline-find.png` is a reviewed
production-painter capture with an active query. Seven AppScene tests passed,
including installed JSON-to-binary equivalence. These are host checks; installed
OS review and all-app acceptance remain outstanding. No ISO is published by this
bounded change. The remaining catalog adapters and menu/search rows are still
required before the requested final release.

## Terminal workspace bindings (2026-11-29)

Command Window now exposes its real File, Preferences and Performance menu
geometry and persistent transcript Find controls in Studio. Paint and hit testing
consume the same saved bindings. The shared production terminal surface draws
the transcript, search field and status row in both Studio and the OS. Search
edits never enter the local command buffer or remote PTY. Preferences and shell
menus retain keyboard focus instead of leaking keystrokes into Find.

Behavioral search checks, seven Studio save/reload checks, native relocation and
pixel checks at normal/maximized/doubled-density/restored sizes, and the ARM
compile check passed. Evidence: `builds/validation/app-scene/terminal-search.png`,
`terminal-search-studio-tests.log`, and `terminal-search-arm-check.log`.
This is production-painter evidence on the host, not installed-OS acceptance.
The Terminal secondary screens, right-aligned Help, app-scoped assistant entry,
and remaining catalog apps are still pending. No new ISO is published yet.

## Terminal Preferences bindings (2026-11-29)

The Preferences panel and its eight rows now have real Studio bindings. The OS
and Studio use the same production panel painter and pointer geometry. Editing
panel position or a row position changes both pixels and the actual hit target;
no preference actions or terminal/SSH input semantics were replaced.

Native relocation/pixel checks passed at normal, maximized, 2x and restored sizes,
as did the existing transcript-search regression, seven Studio save/reload tests,
and the ARM compile check. The reviewed host capture is
`builds/validation/app-scene/terminal-preferences.png`. Manifests:
`20261130T041311100645Z-9610.json`, `20261130T041334980225Z-9626.json`,
`20261130T041416879265Z-9655.json`, `20261130T041527330456Z-9790.json`.
Installed-OS visual acceptance, remaining Terminal modes and the other app
adapters are still pending. This change does not publish an ISO.

## Shared toolbar geometry (2026-11-29)

Native windows now reserve the kit's 48 logical pixels for the toolbar, below
48-pixel titles and 36-pixel menus. Terminal search controls remain centered;
Task Manager automation screens preserve their content and bottom-action bounds
at compact sizes. Studio defaults, saved layouts and packaged binary bindings
use the same geometry. Resizing does not stretch these header heights.

Task production-pixel and interaction checks, Terminal Preferences relocation,
InfinityUI window geometry checks, seven Studio save/reload tests and the ARM
compile check passed. Reviewed capture:
`builds/validation/app-scene/task-compact-create.png`. Manifests:
`20261130T042703392557Z-10555.json`, `20261130T042732741400Z-10583.json`,
`20261130T042836984908Z-10617.json`, `20261130T042943467942Z-10695.json`,
`20261130T042901338958Z-10663.json`.
These are host checks; installed visual acceptance and full app binding coverage
remain open. No ISO publication is claimed by this change.

## Terminal Help header (2026-11-29)

The fixed menu row now includes a right-anchored Help action registered in Studio
and consumed by the production pointer/painter paths. It opens the existing
command catalog, clears conflicting transient menus and preserves the command
draft and remote session. Binding relocation, normal/maximized/restored geometry,
changed production pixels, terminal state/SSH behavior, seven Studio tests and the
ARM compile check passed. Host capture:
`builds/validation/app-scene/terminal-help-header.png` (RGBA byte order).
Manifests: `20261130T043457263264Z-11078.json`,
`20261130T043624454886Z-11190.json`, `20261130T043629120169Z-11189.json`,
`20261130T043858927619Z-11417.json`.
This verifies header placement and dispatch state, not installed OS visual parity
or full editable coverage of the Help catalog. ARM publication remains pending
complete application coverage and installed rendering acceptance.


## Editor Help and compact dialog correction (2026-11-29)

The menu row now includes right-anchored Help with working command-palette,
app-assistant and document-search actions. Save moves left to preserve spacing.
Studio and the production renderer share its authored geometry. Narrow unsaved
sheets reflow the action group when authored button widths would overlap.

Native menu-state and resize tests pass, as do production binding checks and
seven Studio save/reload tests. Reviewed production-painter capture:
`builds/validation/app-scene/editor-help-header.png`. Manifests include
`20261130T044705312398Z-12373.json` (suite includes behavioral checks and separately
labeled static gates), `20261130T044429245144Z-11824.json` (Studio), and
`20261130T044443621438Z-11894.json` (ARM compile before compact-dialog correction).
The permanent search row preserves document geometry when Find gains focus.
Installed OS acceptance and remaining app/screen adapters are still open; this
change does not publish an ISO or modify audio.
