//! Shared UI-kit glass cards for settled and animated app-switcher surfaces.
use super::*;

// ------------------------=
// FUNC: paint_card
// DESC: Paints a real app preview with layered glass chrome and a distinct app-name pill.
// ------------------=
pub(super) fn paint_card(
    d: &mut DisplayDevice,
    app: u8,
    p: (usize, usize, usize, usize),
    selected: bool,
    key: &[u8],
    draw_preview: impl FnOnce(&mut DisplayDevice,(usize,usize,usize,usize))->bool,
) {
    if p.2 < 32 || p.3 < 40 {return;}
    let style = crate::ui::app_scene::appearance(key);
    let surface = crate::ui::panel_recipe::Surface::Panel;
    let mut recipe = crate::ui::panel_recipe::surface_style(surface);
    recipe.fill = match style.as_ref().map(|s| s.surface) {
        Some(3) => Some(0xff090f26),
        Some(4) => Some(0xff101b3a),
        Some(5) => Some(0xff1a2e63),
        _ => recipe.fill,
    };
    let bounds = crate::ui::geometry::Rect { x: p.0 as i32, y: p.1 as i32, width: p.2 as u32, height: p.3 as u32 };
    if matches!(style.as_ref().map(|s| s.surface), Some(3..=5)) {
        d.precision_surface_styled(bounds, surface, crate::ui::panel_recipe::Material {
            fill: (14,28,54), edge: (54,87,116), opacity: (220u16 * d.active_background_effects().0 as u16 / 100) as u8,
            edge_opacity: 255, focus: 0, pressed: false, scale: d.ui_scale(),
        }, recipe);
    } else {
        d.paint_glass_panel_material(p.0,p.1,p.2,p.3,false,(14,28,54),(54,87,116),d.active_background_effects().0);
    }
    // Continuous reflection falloff avoids a hard, opaque-looking cap.
    let reflection = (p.3 / 3).max(1);
    for row in 0..reflection {
        let inset = if row < 10 { 12 - row } else { 3 };
        d.fill_rect_alpha(
            p.0 + inset,
            p.1 + 3 + row,
            p.2.saturating_sub(inset * 2),
            1,
            159,
            218,
            255,
            (30 * (reflection - row) / reflection) as u8,
        );
    }
    d.outline_rounded_rect(
        p.0 + 3,
        p.1 + 3,
        p.2.saturating_sub(6),
        p.3.saturating_sub(6),
        11,
        43,
        81,
        107,
    );
    // Text is rendered at scale 1. Its container must use those same metrics,
    // including on 1440p/4K displays where the shell's ui_scale is 2.
    let show_caption = selected || p.2 >= 210;
    let pill_h = (UI_FONT_CELL_HEIGHT + 16).min(p.3 / 3);
    let thumb = (
        p.0 + 8,
        p.1 + 12,
        p.2.saturating_sub(16),
        p.3.saturating_sub(if show_caption { 22 + pill_h } else { 24 }),
    );
    if !draw_preview(d,thumb) {
        let role = [4, 25, 49, 19, 26][app.min(4) as usize];
        let size = thumb.2.min(thumb.3).min(160);
        let _ = d.launcher_icon(thumb.0 + thumb.2 / 2, thumb.1 + thumb.3 / 2, role, size);
    }
    if !show_caption { return; }
    let app_name: &[u8] = match app {
        0 => b"File Navigator",
        1 => b"Command Window",
        2 => b"Text Editor",
        3 => b"Task Manager",
        _ => b"Settings",
    };
    let pill_w = (d.ui_text_width_weighted(app_name, 1, true) + 32).min(p.2.saturating_sub(32));
    let pill_x = p.0 + (p.2 - pill_w) / 2;
    let pill_y = p.1 + p.3 - pill_h - 6;
    if let Some(style) = style.filter(|s| s.caption.is_some() || s.face != 0 || s.pixels != 0) {
        let r = crate::ui::geometry::Rect { x:(p.0+8) as i32, y:pill_y as i32, width:p.2.saturating_sub(16) as u32, height:pill_h as u32 };
        d.glass_label_pill(r.x as usize,pill_y,r.width as usize,pill_h,b"",selected);
        d.authored_caption(r,&style,app_name,(227,238,247),24,1,true);
    } else {
        d.glass_label_pill(pill_x, pill_y, pill_w, pill_h, app_name, selected);
    }
    if selected {
        d.outline_rounded_rect(p.0, p.1, p.2, p.3, 12, 89, 149, 245);
        for (width, alpha) in [(80, 24), (56, 55), (32, 150)] {
            let width = width.min(p.2 / 2);
            d.fill_rounded_rect_alpha(
                p.0 + (p.2 - width) / 2,
                p.1 + p.3 - 5,
                width,
                3,
                1,
                122,
                222,
                255,
                alpha,
            );
        }
    }
}

impl DisplayDevice {
    // ------------------------=
    // FUNC: glass_label_pill
    // DESC: Paints a compact kit capsule with matched semibold metrics and stable selection geometry.
    // ------------------=
    pub(crate) fn glass_label_pill(
        &mut self,
        left: usize,
        top: usize,
        width: usize,
        height: usize,
        label: &[u8],
        selected: bool,
    ) {
        if width < 8 || height < 8 {
            return;
        }
        let radius = (height / 2).min(16);
        self.fill_rounded_rect_alpha(left, top, width, height, radius, 80, 132, 167, 125);
        self.fill_rounded_rect_alpha(
            left + 1,
            top + 1,
            width - 2,
            height - 2,
            radius - 1,
            10,
            29,
            47,
            245,
        );
        // Layer shallow, fading rounded reflections rather than a hard top cap.
        for inset in (2..=8).rev() {
            self.fill_rounded_rect_alpha(
                left + inset,
                top + 2,
                width.saturating_sub(inset * 2),
                height.saturating_sub(4) / 2,
                radius.saturating_sub(inset),
                130,
                190,
                229,
                if selected { 7 } else { 4 },
            );
        }
        if selected {
            self.outline_rounded_rect(left, top, width, height, radius, 100, 172, 219);
        }
        let mut shortened = [0u8; 96];
        let mut length = label.len().min(shortened.len() - 3);
        shortened[..length].copy_from_slice(&label[..length]);
        let available = width.saturating_sub(32);
        let mut shown = length;
        if self.ui_text_width_weighted(&shortened[..length], 1, true) > available {
            loop {
                shortened[length..length + 3].copy_from_slice(b"...");
                shown = length + 3;
                if self.ui_text_width_weighted(&shortened[..shown], 1, true) <= available {
                    break;
                }
                if length == 0 {
                    return;
                }
                length -= 1;
            }
        }
        self.ui_text_centered_strong(
            left,
            width,
            top + height.saturating_sub(UI_FONT_CELL_HEIGHT) / 2,
            &shortened[..shown],
            227,
            238,
            247,
            1,
        );
    }


}
