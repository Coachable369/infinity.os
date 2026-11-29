# App Design: screen authoring contract

Reference: `application-chrome-v2-reference.png`, generated from the user-supplied
Eclipse Precision board. This extends the shared kit; it does not create an
application-owned outer window frame.

## Common window anatomy

At 100% UI scale: compositor title 48 px, application menu 36 px, command/search
row 48 px. Content begins below all three rows. The AI adorner remains attached
to the right edge. Resizing changes available content width and height, never
the header heights, font sizes, icon sizes or corner geometry. Content zoom is
explicit and independent of saved design coordinates.

The title and frame follow the supplied Eclipse reference. Reuse the existing
UIKit panel, field, button and adorner assets, including interaction states.
Default typography: Inter 20/28 title, 16/24 body/menu, 14/20 caption; 16 px
content inset, 8 px spacing unit. Search submits to the owning application's
authorized intent dispatch. It must not execute arbitrary shell commands or
capture microphone input.

## Authoring

App Design is an app/screen/element hierarchy, not an appearance preferences
form. Each screen has a selectable artboard, layers, drag/resize with snapping,
element inspector, and undo/redo. Stable runtime binding IDs retain callbacks,
permissions, data and accessibility when appearance or layout changes. Layout
coordinates are logical pixels with explicit edge anchors. Resize previews
must resolve those same constraints as the runtime.

Title/menu/search/adorner are required shared structural elements. Application
screens can override their content and styles, but cannot delete the chrome or
stretch its height. Live data must remain live; preview fixtures are never
installed as application data. Unsupported runtime bindings must fail validation
rather than silently produce a misleading preview.

## Acceptance

- Inventory every internal application and its screens, including subpages.
- Edit a real element on each screen; save, reload and verify its runtime pixels
  and hit target changed together while its callback still works.
- Compare normal, maximized, restored and zoomed renders against the reference.
- Exercise app-scoped command/search and all menu/window operations.
- Package the same definitions in fresh installations and test disk-only boot.

The generated reference is a composition guide, not evidence of implementation.
Installed-runtime coverage remains open until the above checks are recorded.
