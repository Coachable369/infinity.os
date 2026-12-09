# Native numeric utility form

Reuse `sapphire-desktop.md` and `application-workspace.md`; no new control
artwork, materials, borders or window chrome. This composition fills the SDK
numeric-entry gap with existing native buttons, inset displays and labels.

Logical window: 448px wide, 424px high for up to four actions; 472px for eight.
Inset: 16px. Display: 416 x 40 at (16,16). Field selectors: 40px tall at y=68,
equal widths and 8px gaps. Keypad: four 98 x 40 columns, 8px horizontal/vertical
gaps, y=120. Application operations begin at y=324, same grid. Status label
is 40px above the window bottom, height 24. Compositor owns outer chrome.

The selected operand is explicitly marked in its field selector. Existing
UIKit owns normal, hover, pressed and focus styling; no hover geometry changes.
Digits, sign, decimal, Back and Next edit the selected operand. Clear resets
all input/result/error state. Action buttons select an application-owned
computation; Equals invokes it with the visible numeric operands. Arithmetic
errors retain editable values and show recoverable status. Pointer and native
authorized AI actions use exactly the same handler. Closing uses `ui.run`.

This is a reusable composition, not a calculator implementation: callers
provide all domain functions and their labels. No model-generated arithmetic
is substituted by the SDK. Native pixel review remains required for delivery.
