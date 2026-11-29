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
Inner collection/inspector controls, native Studio preview, and installed OS visual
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
