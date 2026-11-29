//! Bounded Studio layout bindings. Rendering and input share the resolved geometry.
use super::geometry::Rect;

const AUTHORED: &[u8] = include_bytes!("../../assets/ui-design-kit/default/app-screens.bin");

// ------------------------=
// FUNC: geometry
// DESC: Resolves installed Studio-authored coordinates shared by application paint and hit testing.
// ------------------=
pub fn geometry(key: &[u8], parent: Rect, scale: usize, fallback: Rect) -> Rect {
    #[cfg(studio_native_preview)]
    if let Some(draft) = crate::studio_native_render::app_scene_template_bytes() {
        return resolve(draft, key, parent, scale, fallback);
    }
    resolve(AUTHORED, key, parent, scale, fallback)
}

pub const RECORD_SIZE: usize = 128;
pub const HEADER_SIZE: usize = 8;

// ------------------------=
// FUNC: word
// DESC: Reads a little-endian logical coordinate from a validated record.
// ------------------=
fn word(record: &[u8], offset: usize) -> i32 {
    u16::from_le_bytes([record[offset], record[offset + 1]]) as i32
}

// ------------------------=
// FUNC: resolve
// DESC: Applies an exact registered layout binding within its current parent without scaling chrome.
// ------------------=
pub fn resolve(data: &[u8], key: &[u8], parent: Rect, scale: usize, fallback: Rect) -> Rect {
    if parent.width == 0 || parent.height == 0 || data.len() < HEADER_SIZE
        || &data[..4] != b"ISC1" || key.is_empty() || key.len() > 96 {
        return fallback;
    }
    let count = u32::from_le_bytes([data[4], data[5], data[6], data[7]]) as usize;
    if count > 8192 || data.len() != HEADER_SIZE + count * RECORD_SIZE { return fallback; }
    let s = scale.clamp(1, 8) as i32;
    for record in data[HEADER_SIZE..].chunks_exact(RECORD_SIZE) {
        let length = record[0] as usize;
        if length != key.len() || length > 96 || &record[16..16 + length] != key { continue; }
        let anchors = record[1];
        let bw = word(record, 2); let bh = word(record, 4);
        let mut x = word(record, 6); let mut y = word(record, 8);
        let mut w = word(record, 10); let mut h = word(record, 12);
        if anchors & !15 != 0 || bw < 1 || bh < 1 || w < 1 || h < 1 || x + w > bw || y + h > bh {
            return fallback;
        }
        // Preserve sub-logical-pixel remainders on high-density or odd-sized windows.
        // Dividing the parent first shifts right/bottom anchors by one physical pixel.
        let pw = parent.width.min(i32::MAX as u32) as i32;
        let ph = parent.height.min(i32::MAX as u32) as i32;
        x *= s; y *= s; w *= s; h *= s;
        if anchors & 2 != 0 { if anchors & 1 != 0 { w += pw - bw*s; } else { x += pw - bw*s; } }
        if anchors & 8 != 0 { if anchors & 4 != 0 { h += ph - bh*s; } else { y += ph - bh*s; } }
        // A small window clips anchored content; never wrap negative sizes into huge allocations.
        x = x.clamp(0, pw.max(1) - 1); y = y.clamp(0, ph.max(1) - 1);
        w = w.clamp(1, (pw - x).max(1)); h = h.clamp(1, (ph - y).max(1));
        let Some(rx) = parent.x.checked_add(x) else { return fallback; };
        let Some(ry) = parent.y.checked_add(y) else { return fallback; };
        return Rect { x: rx, y: ry, width: w as u32, height: h as u32 };
    }
    fallback
}
