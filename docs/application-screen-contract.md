# Application screen and backend contract

This is the required migration target for **every internal application and every
screen**, including secondary views, empty/error/loading states and dialogs.
It is not a claim that existing apps have been migrated. Track actual coverage in
`studio-app-design.md`; an appearance profile alone does not satisfy this contract.

## One screen definition, two consumers

Each application registers a permanent application ID, screen IDs and element
IDs. Studio and the installed application consume the same versioned definition.
The definition describes element hierarchy, UIKit component, logical geometry,
anchors, text roles, materials and visible states. It contains no executable code,
permissions or arbitrary callback names supplied by the designer.

Runtime-owned bindings connect those IDs to live state and existing actions.
Changing a label never changes the app identity or action. Moving or resizing a
control changes both its rendered geometry and hit target. Designer overrides
cannot detach controls, silently rename bindings, change their types or discard
required structure. Unknown bindings produce a diagnostic and preserve the last
valid design. Changes are validated before application and saved atomically.

The current scene model is in Studio's `AppScene.swift`. The Text Editor pilot
consumes its bounded geometry projection through `kernel/ui/app_scene.rs`; this
is not yet a universal application runtime API. Python applications can use the
geometry adapter `infinity_app_scene` described below; their screen registrations
and native Studio previews still require migration. Use actual packaged APIs.

### Python widget geometry adapter

`infinity_app_scene.load(app_id, screen_id, bindings, path)` reads the installed
`/System/app-screens.json`. `bindings` maps each permanent element ID to
`(parent_element_id, kind)`; root children use `None` as the parent. Missing,
duplicate, unknown, reparented or out-of-bounds elements reject the entire screen.
It returns validated parent-first records, without executing callbacks or code.

`ScreenBindings(root, records, widgets, scale=1)` applies those records to existing
widgets; `widgets` maps the same IDs to real application controls. Their master
hierarchy must match. The adapter changes placement and hit bounds together,
retains callbacks and UIKit styling, coalesces root resize events, and cancels
pending work when destroyed. Keep the adapter alive for the screen lifetime.
Call `close()` when replacing a screen. It removes only its own event handlers.
Do not attach it to widgets owned by a PanedWindow or Notebook geometry manager;
bind their containing region instead. Applications should report rejected designs
through their existing error path and retain the factory layout.

This adapter does not create widgets, implement domain actions, override materials,
or establish WYSIWYG acceptance by itself. Each migrated application still needs
registered scenes, a production-rendered Studio preview, and installed OS checks.
`tools/app-scene-python-test.py` exercises real Tk controls, saved edits, resize,
action retention, invalid bindings and callback cleanup; it is host interaction
evidence, not installed OS evidence.

## Standard window composition

Use the Eclipse Precision reference and `application-chrome-v2.md`:

1. Compositor title bar and window controls, with an editable display title.
2. Application menu bar, with File/Edit and app-specific menus; Help at the right.
3. App-scoped search/command row below the menu.
4. Flexible application content and a compositor-owned AI adorner on the right.

Title/menu/search heights remain fixed when the window changes size. Content
reflows and panels anchor; resize never scales the whole screen or its controls.
Explicit content zoom preserves saved geometry. Menus, input, tabs, toggles,
buttons, scrollbars and focus/hover/pressed states use UIKit components.
Studio exposes each real screen as a canvas with layers, direct selection,
movement, resize, snapping, inspector editing, undo/redo and save/reload.
Required chrome geometry is constrained, while its supported styling and text
remain editable through the shared theme and title bindings.

## Standard backend responsibilities

| Responsibility | Required behavior |
| --- | --- |
| Lifecycle | Register before starting work; report starting/running/waiting/failed/exited through existing task services, including hung tasks. |
| Commands | Mouse, keyboard, menu, search and authorized AI actions call the same validated domain handler. |
| Authorization | Existing OS capability/intent services authorize actions; a screen definition grants no authority. |
| State | Publish observable state and legal actions; check document revision and current availability before mutation. |
| Background work | Bounded work, cancellation and progress; no blocking UI waits or unbounded retry loops. |
| Persistence | Versioned durable data, atomic save, unsaved-work confirmation, explicit errors; no silent data loss. |
| Errors | Use the shared application logging/error path with app, operation and time; no secrets or raw biometric/audio content. |
| Portability | Shared behavior across ARM/x86 with small native adapters only. |

Search commands must target the selected application and existing intent service.
They must not become arbitrary shell evaluation. Preserve native open/close/focus/
minimize/maximize/restore and unsaved-work handling. This migration does not change
the direct audio pipeline.

## Acceptance per app and screen

- Inventory all screens and runtime bindings; no unsupported placeholder canvas.
- Edit an element in Studio, save, reopen and observe the same geometry/material
  in the OS. Exercise its real input target and domain action after the edit.
- Verify normal, maximized, restored and explicitly zoomed rendering against the
  approved reference; fixed headers and no uncovered/black content areas.
- Exercise keyboard, menu and authorized AI entry points, invalid/stale actions,
  cancellation, unsaved close and launch/runtime failure reporting.
- Verify installed payload parity and disk-only startup, retaining user designs.
- Record each result separately. Model validation, compilation and packaging do
  not establish rendered parity or complete application coverage.
