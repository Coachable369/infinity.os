# Source-stream repaint isolation

Source-only editor increments previously advanced the same application-content
fingerprint used to invalidate every retained window. Each service frame could
therefore rerasterize unrelated windows, plus the editor title, toolbar and
assistant rail, before input handling resumed.

Source delivery now carries an independent draft revision. The shared content
revision still advances for status, completion, cancellation, editing and hover
changes. A draft increment damages only the editor code viewport, using the same
runtime layout as its painter. Other application caches and editor chrome remain
retained. Input polling, audio scheduling, generation ownership, save/compile
admission and final source delivery are unchanged.

## Focused verification

`./build-kit source-stream-tests` runs behavioral source-delivery tests and the
production retained-window and editor painters. Manifest:
`builds/manifests/20261214T211238081029Z-23673.json`.

- 64 source increments produced 64 editor paints and only one initial paint of
  the unrelated window; every affected and unaffected test pixel was checked.
- Repainting only the source viewport produced exactly the same framebuffer as
  a complete editor repaint with the same updated source.
- Existing desktop cache and overlay contracts passed.

These checks establish cache isolation and pixel correctness, not installed
mouse/hover latency. Installed performance during real inference remains to be
measured; do not present the repaint-count reduction as an end-to-end speedup.
