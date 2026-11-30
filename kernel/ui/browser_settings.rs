//! Studio placement for the native Browser Settings page.
use infinity_browser_core::Viewport;
use super::{app_scene, geometry::Rect};

const BUTTONS: [&[u8]; 8] = [
    b"browser.settings.fast",
    b"browser.settings.duckduckgo",
    b"browser.settings.bing",
    b"browser.settings.toggle",
    b"browser.settings.clear",
    b"browser.settings.defaults",
    b"browser.settings.back",
    b"browser.settings.google",
];
const LABELS: [(&[u8], i32, u32); 5] = [
    (b"browser.settings.title", 20, 440),
    (b"browser.settings.provider", 56, 440),
    (b"browser.settings.favorites", 152, 288),
    (b"browser.settings.saved", 208, 288),
    (b"browser.settings.notice", 240, 690),
];

// ------------------------=
// FUNC: placement
// DESC: Applies saved geometry to the scrolling preferences page at the current display scale.
// ------------------=
fn placement(content: Viewport, scale: u32, key: &[u8], fallback: Viewport) -> Viewport {
    let parent = Rect { x: content.x, y: content.y, width: content.width, height: content.height.max(720 * scale) };
    let fallback = Rect { x: fallback.x, y: fallback.y, width: fallback.width, height: fallback.height };
    let r = app_scene::geometry(key, parent, scale as usize, fallback);
    Viewport { x: r.x, y: r.y, width: r.width, height: r.height }
}

// ------------------------=
// FUNC: control
// DESC: Places a settings action consistently for paint, clicks and keyboard scrolling.
// ------------------=
pub fn control(content: Viewport, scale: u32, index: usize) -> Viewport {
    let fallback = infinity_browser_core::settings::control(content, scale, index);
    placement(content, scale, BUTTONS[index], fallback)
}

// ------------------------=
// FUNC: label
// DESC: Places an editable heading or status message.
// ------------------=
pub fn label(content: Viewport, scale: u32, index: usize) -> Viewport {
    let (key, y, width) = LABELS[index];
    placement(content, scale, key, Viewport { x: content.x + 24 * scale as i32,
        y: content.y + y * scale as i32, width: width * scale, height: 20 * scale })
}

// ------------------------=
// FUNC: page_height
// DESC: Includes controls moved below the original preferences layout in the scroll range.
// ------------------=
pub fn page_height(content: Viewport, scale: u32) -> u32 {
    (0..BUTTONS.len()).map(|index| control(content, scale, index))
        .chain((0..LABELS.len()).map(|index| label(content, scale, index)))
        .map(|r| (r.y - content.y) as u32 + r.height + 8 * scale)
        .fold(320 * scale, u32::max)
}
