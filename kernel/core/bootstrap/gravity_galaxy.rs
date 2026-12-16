use super::*;
use crate::ui::spatial::{galaxy::Camera, orbit_sine, SpatialState};

const PLATE: &[u8; 1024 * 512 * 3] =
    include_bytes!("../../../assets/ui-design-kit/default/gravity-galaxy.rgb");
const BODIES: &[u8] = include_bytes!("../../../assets/ui-design-kit/default/gravity-bodies.bmp");

// ------------------------=
// FUNC: paint
// DESC: Inverse-projects the rotating galactic plane with scanline increments and draws selectable bodies in depth order.
// ------------------=
pub(super) fn paint(
    d: &mut DisplayDevice,
    state: &SpatialState,
    camera: Camera,
    focus: usize,
    dragging: Option<usize>,
) {
    let w = d.width;
    let h = d.height;
    let top = h * 211 / 1000;
    let height = (h * 366 / 1000).max(1);
    if let Some(r) = d.clipped_render_region(0, top, w, height) {
        let cos = orbit_sine(camera.phase / 2 + 1024);
        let sin = orbit_sine(camera.phase / 2);
        let zoom = if camera.system.is_some() {
            1024 + camera.approach * 2
        } else {
            1024
        };
        let dx = cos * 1024 * 1024 / (w as i32 * zoom);
        let dy = -sin * 512 * 1024 / (w as i32 * zoom);
        let gain = if camera.system.is_some() {
            255 - camera.approach * 190 / 255
        } else {
            255
        };
        for y in r.top..r.bottom {
            let row = (y - top) as i32 * 1024 / height as i32 - 512;
            let xoff = r.left as i32 - w as i32 / 2;
            let mut u = (512 << 10) + dx * xoff + row * sin * 1024 / zoom;
            let mut v = (256 << 10) + dy * xoff + row * cos * 512 / zoom;
            for x in r.left..r.right {
                let sx = (u >> 10) as usize;
                let sy = (v >> 10) as usize;
                let rgb = if sx < 1024 && sy < 512 {
                    let i = (sy * 1024 + sx) * 3;
                    [PLATE[i], PLATE[i + 1], PLATE[i + 2]]
                } else {
                    [2, 5, 12]
                };
                d.write_rgb_unchecked(
                    x,
                    y,
                    (rgb[0] as i32 * gain / 255) as u8,
                    (rgb[1] as i32 * gain / 255) as u8,
                    (rgb[2] as i32 * gain / 255) as u8,
                );
                u += dx;
                v += dy;
            }
        }
    }
    let (order, count) = camera.order(state);
    for &i in &order[..count] {
        let b = camera.body(state, i).unwrap();
        let item = state.items[i].unwrap();
        let (cx, cy) = if dragging == Some(i) {
            (
                (item.x as usize + 70) * w / 1000,
                (item.y as usize + 35) * h / 1000,
            )
        } else {
            (b.x as usize * w / 1000, b.y as usize * h / 1000)
        };
        let size = (b.diameter as usize * h / 1000).max(12);
        d.paint_bitmap_alpha_atlas_cell(
            BODIES,
            2,
            2,
            b.sprite,
            cx.saturating_sub(size / 2),
            cy.saturating_sub(size / 2),
            size,
        );
        let label_width = (w / 7).min(d.ui_text_width(item.name.get(), 1) + 12);
        let left = cx.saturating_sub(label_width / 2);
        let label_y = cy + size / 2;
        d.fill_rounded_rect_alpha(
            left,
            label_y,
            label_width,
            UI_FONT_CELL_HEIGHT * d.ui_scale() + 4,
            5,
            4,
            12,
            27,
            if i == focus { 235 } else { 182 },
        );
        d.ui_text_elided_strong(
            left + 6,
            label_y + 2,
            label_width.saturating_sub(12),
            item.name.get(),
            if i == focus { 153 } else { 220 },
            228,
            255,
        );
    }
}
