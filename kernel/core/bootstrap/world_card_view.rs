//! Shared World Shift card content for the desktop and Studio.
use super::{DisplayDevice, UI_FONT_CELL_HEIGHT};
use crate::ui::{app_scene, geometry::Rect};

pub(super) const WORLD_ART: [&[u8]; 4] = [
    include_bytes!("../../../assets/desktop/spatial-world-0.bmp"),
    include_bytes!("../../../assets/desktop/spatial-world-1.bmp"),
    include_bytes!("../../../assets/desktop/spatial-world-2.bmp"),
    include_bytes!("../../../assets/desktop/spatial-world-3.bmp"),
];

// ------------------------=
// FUNC: control
// DESC: Applies authored offsets to the responsive native card and clips to its current bounds.
// ------------------=
fn control(
    index: usize,
    part: &[u8],
    base: Rect,
    card: (usize, usize, usize, usize),
    native: Rect,
) -> Rect {
    let prefix = [
        b"world.home.".as_slice(),
        b"world.create.",
        b"world.research.",
        b"world.explore.",
    ][index];
    let mut key = [0; 32];
    key[..prefix.len()].copy_from_slice(prefix);
    key[prefix.len()..prefix.len() + part.len()].copy_from_slice(part);
    let draft = app_scene::geometry(
        &key[..prefix.len() + part.len()],
        Rect {
            x: 0,
            y: 0,
            width: 400,
            height: 300,
        },
        1,
        base,
    );
    let x = (native.x + draft.x - base.x).clamp(0, card.2 as i32);
    let y = (native.y + draft.y - base.y).clamp(0, card.3 as i32);
    Rect {
        x: card.0 as i32 + x,
        y: card.1 as i32 + y,
        width: (native.width as i32 + draft.width as i32 - base.width as i32)
            .clamp(0, card.2 as i32 - x) as u32,
        height: (native.height as i32 + draft.height as i32 - base.height as i32)
            .clamp(0, card.3 as i32 - y) as u32,
    }
}

impl DisplayDevice {
    // ------------------------=
    // FUNC: world_card_art
    // DESC: Aspect-crops the selected world's actual landscape into its Studio image binding.
    // ------------------=
    pub(super) fn world_card_art(&mut self, i: usize, p: (usize, usize, usize, usize)) {
        let base = Rect {
            x: 12,
            y: 12,
            width: 376,
            height: 126,
        };
        let r = control(
            i,
            b"art",
            base,
            p,
            Rect {
                width: p.2.saturating_sub(24) as u32,
                height: (p.3 / 2).saturating_sub(24) as u32,
                ..base
            },
        );
        self.paint_bitmap_cover_box(
            WORLD_ART[i],
            r.x as usize,
            r.y as usize,
            r.width as usize,
            r.height as usize,
        );
    }

    // ------------------------=
    // FUNC: world_card_labels
    // DESC: Renders the live identity, saved state and location in their authored positions.
    // ------------------=
    pub(super) fn world_card_labels(
        &mut self,
        i: usize,
        p: (usize, usize, usize, usize),
        name: &[u8],
        state: &[u8],
        location: &[u8],
    ) {
        let line = UI_FONT_CELL_HEIGHT * self.ui_scale() + 12;
        for (j, (part, text, color)) in [
            (b"name".as_slice(), name, (224, 244, 255)),
            (b"state", state, (126, 186, 217)),
            (b"location", location, (136, 182, 206)),
        ]
        .into_iter()
        .enumerate()
        {
            let base = Rect {
                x: 16,
                y: 150 + j as i32 * 40,
                width: 368,
                height: 28,
            };
            let r = control(
                i,
                part,
                base,
                p,
                Rect {
                    x: 16,
                    y: (p.3 / 2 + j * line) as i32,
                    width: p.2.saturating_sub(32) as u32,
                    height: base
                        .height
                        .max((UI_FONT_CELL_HEIGHT * self.ui_scale()) as u32),
                },
            );
            if r.height > 0 && r.width > 0 {
                let clip = self.render_clip;
                self.intersect_render_clip(
                    r.x as usize,
                    r.y as usize,
                    r.width as usize,
                    r.height as usize,
                );
                self.ui_text_elided_strong(
                    r.x as usize,
                    r.y as usize,
                    r.width as usize,
                    text,
                    color.0,
                    color.1,
                    color.2,
                );
                self.render_clip = clip;
            }
        }
    }
}

impl DisplayDevice {
    // ------------------------=
    // FUNC: holographic_overview_labels
    // DESC: Draws the switching instructions in their authored frames for the current motion preference.
    // ------------------=
    pub(super) fn holographic_overview_labels(
        &mut self,
        panel: (usize, usize, usize, usize),
        reduced_motion: bool,
    ) {
        let bounds = Rect {
            x: panel.0 as i32,
            y: panel.1 as i32,
            width: panel.2 as u32,
            height: panel.3 as u32,
        };
        let motion = if reduced_motion {
            b"Motion: reduced".as_slice()
        } else {
            b"Motion: animated glass carousel"
        };
        for (key, y, text, color) in [
            (
                b"holographic.overview.title".as_slice(),
                24,
                b"Holographic app switching".as_slice(),
                (220, 240, 255),
            ),
            (
                b"holographic.overview.shortcut",
                80,
                b"Command + Tab or Shift + Tab opens the independent carousel.",
                (161, 203, 227),
            ),
            (
                b"holographic.overview.pointer",
                125,
                b"Click a side panel to rotate. Click the front panel to open.",
                (161, 203, 227),
            ),
            (b"holographic.overview.motion", 170, motion, (201, 230, 246)),
        ] {
            let fallback = Rect {
                x: bounds.x + 24,
                y: bounds.y + y,
                width: bounds.width.saturating_sub(48),
                height: 28,
            };
            let r = app_scene::geometry(key, bounds, 1, fallback);
            let clip = self.render_clip;
            self.intersect_render_clip(
                r.x as usize,
                r.y as usize,
                r.width as usize,
                r.height as usize,
            );
            self.ui_text_elided_strong(
                r.x as usize,
                r.y as usize,
                r.width as usize,
                text,
                color.0,
                color.1,
                color.2,
            );
            self.render_clip = clip;
        }
    }
}
