# Attached AI panel recipe

Reuse the default kit's existing narrow AI tab/material, rounded app cards,
buttons, Inter metrics and cyan focus state. This recipe fills the missing
scrollable attached-conversation layout; it does not add an icon family.

- Keep the existing 28 × 104 logical-pixel tab and viewport-side fallback.
- Header: existing AI mark and title; 28 × 28 close hit target, 12px inset.
- Transcript: begins 72px below panel top; 12px gutters; fixed footer clearance.
- Cards: measured with the painter's actual word wrapping, 12px internal gutter,
  24px line pitch. Clip all text/cards to the transcript viewport.
- Scrollbar: 12px track; proportional thumb, minimum twice the track width;
  wheel, track click and grab-offset-preserving drag. Hide when content fits.
- Footer: existing Apply/Dismiss controls, 8px gap; 40px composer/send row.
- Focus: cyan field border, caret, I-beam. Hover does not change geometry.
- Closing the panel hides only the panel; `close window` invokes native app close.
- Launcher/spatial use the same component, not a separately styled assistant.

Behavioral geometry tests are in `tools/editor-assistant-test.rs`. Installed
render/capture comparison remains required before claiming visual acceptance.

## Desktop widget controls

### Explicit model picker

Reuse the native glass dropdown panel and 28px menu rows from the existing
status menu. The model card opens a six-row picker at its lower edge; use the
catalog's real names, 14px menu face, 6px panel inset and 10px text inset. Match
the model-card width, clamped to the display. Keep the popup inside the widget
where possible; flip above the anchor when the lower display edge requires it.
The current model opens highlighted. Pointer hover and keyboard arrows move
the highlight; Enter or one click commits through the existing preference path.
Escape and outside click dismiss without selecting. Preserve the composer and
active tasks. Model and status menus are mutually exclusive. This reuses existing
kit components and does not redesign the widget, audio controls or artwork.

The desktop prompt reuses the authored 16px native app face, cyan focus border,
and clipped single-line caret. Keep the full stored prompt; horizontally scroll
only when the caret leaves the visible slice. Pointer insertion uses the same
proportional advances and kerning as painting, not an assumed character width.

The header status is a native glass dropdown with a chevron, 14px menu typography,
28px command rows, and distinct 28px minimize/close targets. Below 340 logical
pixels the status occupies its own row; the composer gets a compact icon-only
send action. Reuse the existing smoked-glass panel recipe and native glyphs:
no additional bitmap or icon family is needed. Status actions control voice,
stop the current response, and open AI & Voice Settings through existing OS APIs.
Keyboard arrows/Tab navigate, Enter activates, and Escape/outside click dismisses.

Typed-request admission notices reuse the existing inner transcript card, native
14px menu face, and 20px caption line pitch. Place the measured card at the bottom of the transcript,
clip it to that viewport, label it "Request not sent", and preserve the composer.
The notice is system feedback, separate from model output. A successful typed
submission or a newer conversation turn dismisses it. No new surface or icon
asset is required.

`tools/ai-widget-tests.rs` provides typed input/menu and production pixel checks
through `active-painter-test --ai-widget-only`. These new checks and installed
visual review have not yet been run; the current user-requested handoff skips
additional tests in favor of building an ARM installer for their fresh-install test.
