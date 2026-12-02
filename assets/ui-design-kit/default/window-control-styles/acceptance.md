# Window-control styles acceptance — December 1, 2026

The final artwork has five circular and five square families, matching the
existing regular-button materials. The native production board and actual
Studio picker were visually reviewed after the circular artwork correction.

Verified:
- All ten families and three states retain distinct pixels; five circular
  silhouettes and five square silhouettes pass native alpha checks.
- Studio and native samples match all 405,600 RGBA bytes at 1x and 2x.
- Selection, save/reload, undo/redo, legacy documents and invalid records pass.
- All ten unsaved styles reach the production title renderer and change only
  the window-control regions.
- Eight payload parity, 23 ISO-update and seven UIKit-document tests pass.
- The native schema compatibility test and eight focused Swift tests pass.
- The Studio release package contains the exact current atlas. Manifest:
  `builds/manifests/20261202T025755772551Z-51370.json`.
- Focused final verification manifest:
  `builds/manifests/20261202T030322767050Z-52503.json`.

Review artifacts:
- `builds/validation/window-control-styles/native-control-board.png`
- `builds/validation/window-control-styles/studio-picker-rows.png`
- `normalized-reference.png` and the retained AI source sheets in this folder.

Open release gates:
- The broader InfinityUI harness reaches an existing dock-routing failure:
  a visible File Navigator returns no target outside its contents before the
  dock can be tested (`tools/infinity-ui-test.rs:1420`).
- The broader authored-panel equality assertion differs from the current
  styled renderer (`tools/uikit-style-test.rs`, original pixel assertion).
  Its assertion remains intact; the schema test is independently runnable.
- No full installer release or fresh installed-runtime visual acceptance was
  completed for this change. Existing ISOs must not be presented as containing
  the final revised artwork.
