//! Native Infinity Pool open sheet, painted from the same geometry used by pointer input.
use super::DisplayDevice;
use crate::ui::{
    geometry::Rect,
    object_picker::{Geometry, Picker},
};

impl DisplayDevice {
    // ------------------------=
    // FUNC: picker_label
    // DESC: Clips file names and paths to their own cell without covering adjacent controls.
    // ------------------=
    fn picker_label(&mut self, cell: Rect, inset: usize, text: &[u8], muted: bool) {
        let bounds = Rect {
            x: cell.x + inset as i32,
            width: cell.width.saturating_sub(inset as u32),
            ..cell
        };
        let color = if muted {
            (166, 188, 213)
        } else {
            (236, 243, 251)
        };
        self.app_label(bounds, text, color, false, self.ui_scale());
    }

    // ------------------------=
    // FUNC: open_pool_sheet
    // DESC: Draws live locations, searchable native entries and standard actions with the selected Infinity kit.
    // ------------------=
    pub(super) fn open_pool_sheet(&mut self, g: &Geometry, p: &Picker, input: &[u8], scale: usize, save: bool) {
        let x = g.sheet.x.max(0) as usize;
        let y = g.sheet.y.max(0) as usize;
        let left = g.list.x.max(0) as usize;
        let top = g.list.y.max(0) as usize;
        self.fill_rounded_rect_alpha(
            x,
            y,
            g.sheet.width as usize,
            g.sheet.height as usize,
            9 * scale,
            14,
            28,
            54,
            255,
        );
        self.glass_window_substrate(g.sheet, true);
        self.ui_text_strong(
            x + 16 * scale,
            y + 8 * scale,
            if save { b"Save As" } else { b"Open File" },
            240,
            246,
            252,
            1,
        );
        for (field, rect, value, icon) in [
            (1, g.location, p.location.bytes(), 3),
            (3, g.search, p.query.bytes(), 27),
        ] {
            self.kit_text_field(rect, None, p.field == field, scale);
            let value = if p.field == field { input } else { value };
            let empty = field == 3 && value.is_empty();
            self.themed_icon(
                rect.x as usize + 16 * scale,
                rect.y as usize + rect.height as usize / 2,
                icon,
                18 * scale,
            );
            let inset = 32 * scale;
            let clip = self.render_clip;
            self.intersect_render_clip(
                rect.x as usize + inset,
                rect.y as usize,
                (rect.width as usize).saturating_sub(inset + 5 * scale),
                rect.height as usize,
            );
            let cursor =
                crate::ui::text_input::caret(1).map_or(value.len(), |(_, i)| i.min(value.len()));
            let mut start = 0;
            if p.field == field {
                let available = (rect.width as usize).saturating_sub(inset + 9 * scale);
                while start < cursor
                    && self.app_text_width(&value[start..cursor], false, scale) > available
                {
                    start += 1;
                }
            }
            self.picker_label(
                rect,
                inset,
                if empty {
                    b"Find in folder"
                } else {
                    &value[start..]
                },
                empty,
            );
            if p.field == field && crate::ui::text_input::caret(1).is_some_and(|(on, _)| on) {
                self.fill_rect(
                    rect.x as usize
                        + inset
                        + self.app_text_width(&value[start..cursor], false, scale),
                    rect.y as usize + 8 * scale,
                    scale,
                    16 * scale,
                    176,
                    212,
                    252,
                );
            }
            self.render_clip = clip;
        }
        if save {
            self.kit_text_field(g.name, None, p.field==0, scale);
            let text = if p.field==0 {input} else {p.name.bytes()};
            self.picker_label(g.name,12*scale,if text.is_empty(){b"File name"}else{text},text.is_empty());
            if p.field==0 {self.text_field_caret(g.name.x as usize+12*scale,g.name.y as usize,g.name.height as usize,text,true,1);}
        }
        let side = g.places[0];
        let header = top - 26 * scale;
        let height = g.list.bottom() as usize - header;
        self.fill_rounded_rect_alpha(
            side.x as usize,
            header,
            side.width as usize,
            height,
            7 * scale,
            17,
            34,
            58,
            250,
        );
        self.fill_rounded_rect_alpha(
            left,
            header,
            (g.list.width + g.rail.width) as usize,
            height,
            7 * scale,
            8,
            21,
            37,
            252,
        );
        let header_y = header + 2 * scale;
        let caption = (170, 192, 219);
        self.app_text(
            side.x as usize + 9 * scale,
            header_y,
            b"Locations",
            caption,
            true,
            scale,
        );
        self.app_text(left + 10 * scale, header_y, b"Name", caption, true, scale);
        let kind_width = if g.list.width as usize >= 250 * scale {
            88 * scale
        } else {
            0
        };
        let kind_x = g.list.right() as usize - kind_width;
        if kind_width > 0 {
            self.app_text(kind_x, header_y, b"Kind", caption, true, scale);
        }
        let base = crate::runtime::object_navigation::namespace_basename(p.location.bytes());
        for (i, (name, icon)) in [
            (b"Infinity Pool".as_slice(), 12),
            (b"Desktop", 20),
            (b"Documents", 4),
            (b"Downloads", 5),
            (b"System", 26),
        ]
        .into_iter()
        .enumerate()
        {
            let cell = g.places[i];
            let active = match i {
                0 => p.location.bytes() == b"/",
                4 => p.location.bytes().eq_ignore_ascii_case(b"/System"),
                _ => p.location.bytes().starts_with(b"/home/") && base.eq_ignore_ascii_case(name),
            };
            if active {
                self.fill_rounded_rect_alpha(
                    cell.x as usize + 3 * scale,
                    cell.y as usize,
                    (cell.width as usize).saturating_sub(6 * scale),
                    cell.height as usize,
                    7 * scale,
                    30,
                    61,
                    102,
                    255,
                );
            }
            self.themed_icon(
                cell.x as usize + 16 * scale,
                cell.y as usize + cell.height as usize / 2,
                icon,
                19 * scale,
            );
            self.picker_label(cell, 31 * scale, name, false);
        }
        for (row, entry) in p.entries[p.offset.min(p.count)..p.count]
            .iter()
            .take(g.rows)
            .enumerate()
        {
            let cell = Rect {
                y: g.list.y + (row * g.row_height) as i32,
                height: g.row_height as u32,
                ..g.list
            };
            let name = crate::runtime::object_navigation::namespace_basename(entry.bytes());
            if p.offset + row == p.selected {
                self.fill_rounded_rect_alpha(
                    left + 3 * scale,
                    cell.y as usize,
                    (cell.width as usize).saturating_sub(3 * scale),
                    g.row_height,
                    7 * scale,
                    32,
                    70,
                    120,
                    255,
                );
            }
            self.themed_icon(
                left + 18 * scale,
                cell.y as usize + g.row_height / 2,
                if entry.folder { 2 } else { 4 },
                20 * scale,
            );
            self.picker_label(
                Rect {
                    width: cell.width.saturating_sub(kind_width as u32),
                    ..cell
                },
                34 * scale,
                name,
                false,
            );
            if kind_width > 0 {
                let kind: &[u8] = if entry.folder {
                    b"Folder"
                } else if name.ends_with(b".json") {
                    b"JSON"
                } else if name.ends_with(b".py") {
                    b"Python"
                } else {
                    b"File"
                };
                self.picker_label(
                    Rect {
                        x: kind_x as i32,
                        width: kind_width as u32,
                        ..cell
                    },
                    0,
                    kind,
                    true,
                );
            }
        }
        if p.count == 0 {
            self.picker_label(
                Rect {
                    height: g.row_height as u32,
                    ..g.list
                },
                12 * scale,
                if p.query.len > 0 {
                    b"No matching files"
                } else {
                    b"This folder is empty"
                },
                true,
            );
        }
        if p.count > g.rows {
            let h = g.rail.height as usize;
            let thumb = (h * g.rows / p.count).max(16 * scale).min(h);
            use crate::ui::panel_recipe::{self, Surface};
            let colors = crate::ui::skin::kit_tokens::runtime_colors();
            let thumb_rect = Rect {
                x: g.rail.x + scale as i32,
                y: g.rail.y + ((h - thumb) * p.offset / (p.count - g.rows)) as i32,
                width: g.rail.width.saturating_sub((2 * scale) as u32),
                height: thumb as u32,
            };
            let state = crate::ui::app_launcher::window_controls::state(thumb_rect);
            self.precision_surface_styled(
                thumb_rect,
                Surface::Secondary,
                panel_recipe::scroll_thumb_material(&colors, state as u8, scale),
                panel_recipe::SCROLL_THUMB_STYLE,
            );
        }
        for (r, label, primary) in [
            (g.parent, b"Up".as_slice(), false),
            (g.cancel, b"Cancel", false),
            (g.accept, if save { b"Save" } else { b"Open" }, true),
        ] {
            self.app_button(r, label, primary, scale);
        }
        if p.error != 0 {
            let message: &[u8] = match p.error {
                1 => b"Enter a valid path.",
                2 => b"That name exists. Choose another.",
                4 => b"Cannot save in this location.",
                3 => b"Choose an editable text file.",
                5 => b"Narrow your search.",
                6 => b"Choose an accessible Python script.",
                _ => b"Unable to open file.",
            };
            self.picker_label(
                Rect {
                    x: side.x,
                    width: (g.cancel.x - side.x).max(0) as u32,
                    ..g.cancel
                },
                4 * scale,
                message,
                false,
            );
        }
        self.precision_window_frame(g.sheet, true, scale);
    }
}
