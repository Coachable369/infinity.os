# Media workspace v2

Reference: `media-workspace-v2-reference.png`. Reuse sapphire compositor chrome,
UIKit image-backed button/field states and the existing blue/violet media cover.
Gap addressed: an integrated media library and persistent transport workspace.

One window, initial client 960x640, minimum 800x600. Fixed 36px menu and 48px
search toolbar. Left library 280px; right artwork and track details reflow.
Bottom transport remains 156px high. Use 16/24px gutters, Inter 16px body,
24px track heading and muted 13px metadata. Never report invented metadata.
Library rows show filenames; the selected file's full path remains available.
Search filters immediately. Enter/double-click/Play selection starts playback.
Space toggles playback except when editing search. Previous/next follow library
order; seeking, volume, completion and errors remain visible in the transport.
No autoplay merely from opening the application. Empty/error states explain the
next action; disabled transport never looks ready without a playable selection.
No animated background. Keyboard focus uses shared cyan focus styling.
All workspace regions retain Studio bindings and callbacks. A single native
window owns the library; no secondary chooser window is created on launch.
