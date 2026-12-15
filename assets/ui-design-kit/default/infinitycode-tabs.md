# InfinityCode workspace chrome

Reference: `infinitycode-tabs-reference.png`, with current state artwork in
`workspace-tabs/states.png`. Native implementation:
`sdk/python/infinity_uikit.py::workspace_tabs`.

- Menu row: 36 logical pixels; search row: 48. Both end with a full-width, one-pixel sapphire divider. Open and Save live in File; Check Python and Generate Python live in Build. These heights depend only on the
  explicitly selected workspace zoom and initial display density, never on the window height.
  Displays at least 2560 × 1440 use a 2× default density for readable controls.
- Tabs: 32-pixel base artwork with fixed shoulders, flat stretchable centers,
  Inter 13-pixel labels and a sapphire optical-glass fill.
- Permanent workspace tabs are not closable documents. Keyboard navigation
  and focus remain native ttk; focused selected edges use #A4DEFF.
- Zoom: 75–175%, Cmd/Ctrl plus, minus, zero and View menu. Stored form
  coordinates remain logical pixels. Design handles remain 10 physical pixels.
- Properties remain anchored right, toolbox left, and the center viewport fills
  the remaining space. The form remains centered or scrollable at every zoom.
- OS compositor owns title bar, frame and window controls; the app does not draw
  additional window chrome.

The compact tab source assets are `workspace-tabs/{normal,selected,hover,focus}.svg`.
`tools/native-python/uikit-tabs.py` compiles these into the packaged native UIKit
module. The native widget must consume these pixels, retain 32 logical pixel
height, and stretch only the center. Do not add duplicate vertical label padding.
