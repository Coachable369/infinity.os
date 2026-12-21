//! First-boot and login decoration. Only the serialized display owner touches the native cache.
use super::DisplayDevice;
use crate::ui::{
    installer_layout::{scale_template_rect, InstallerRect},
    installer_template::{InstallerTemplate, InstallerTemplateRole},
};

const LANES: usize = 6;
const SPAN: usize = 4096;
const RADIUS: usize = 5;
const STRIP: usize = 2 * RADIUS + 1;
const PERIOD: u64 = 6000;

pub(super) struct Circuits {
    card: InstallerRect,
    size: (usize, usize),
    time: u64,
    base: [u32; 2 * LANES * SPAN * STRIP],
}

#[cfg(target_os = "none")]
static mut SCENE: Circuits = Circuits::EMPTY;

impl Circuits {
    pub(super) const EMPTY: Self = Self {
        card: InstallerRect {
            left: 0,
            top: 0,
            width: 0,
            height: 0,
        },
        size: (0, 0),
        time: 0,
        base: [0; 2 * LANES * SPAN * STRIP],
    };

    // ------------------------=
    // FUNC: refresh
    // DESC: Restore the thin trace strips before advancing the pulse, without accumulating alpha.
    // ------------------=
    pub(super) fn refresh(&mut self, d: &mut DisplayDevice, now: u64, reduced: bool) -> bool {
        if reduced || self.size != (d.width, d.height) || now.saturating_sub(self.time) < 33 {
            return false;
        }
        self.time = now;
        paint(d, self.card, now, Some((&mut self.base, false)));
        true
    }
}

impl DisplayDevice {
    // ------------------------=
    // FUNC: configuration_circuits
    // DESC: Anchor traces to the authored card after the wallpaper and artwork have been composited.
    // ------------------=
    pub(super) fn configuration_circuits(&mut self, t: &InstallerTemplate<'_>, page: u8) {
        if self.render_clip.is_some() {
            return;
        }
        #[cfg(target_os = "none")]
        let scene = unsafe { &mut *core::ptr::addr_of_mut!(SCENE) };
        #[cfg(target_os = "none")]
        {
            scene.size = (0, 0);
        }
        // Facial enrollment uses the right-hand sweep area for live controls.
        if page==9 {return;}
        let Some(panel) = t.element(page, InstallerTemplateRole::Console) else {
            return;
        };
        if panel.hidden || self.height < 360 || self.width < 480 {
            return;
        }
        let card = scale_template_rect(panel.frame, self.width, self.height);
        #[cfg(target_os = "none")]
        {
            scene.size = (self.width, self.height);
            scene.card = card;
            paint(self, card, scene.time, Some((&mut scene.base, true)));
        }
        #[cfg(not(target_os = "none"))]
        PREVIEW.with(|slot| {
            if let Some(scene) = slot.borrow_mut().as_mut() {
                scene.capture(self, card);
            } else {
                paint(self, card, 0, None);
            }
        });
    }
}

// ------------------------=
// FUNC: paint
// DESC: Fan two banks of sapphire rails into the panel with staggered tapered pulses travelling inward.
// ------------------=
pub(super) fn paint(
    d: &mut DisplayDevice,
    c: InstallerRect,
    ms: u64,
    mut cache: Option<(&mut [u32], bool)>,
) {
    let (w, h) = (d.width, d.height);
    let wide = w.saturating_sub(c.right()) < w / 4;
    let start = if wide {
        c.left + c.width / 5
    } else {
        c.right() + 2
    };
    let span = w.saturating_sub(start).min(SPAN);
    if span < 60 || c.height < 180 {
        return;
    }
    for bank in 0..2 {
        let margin = if bank == 0 {
            c.top
        } else {
            h.saturating_sub(c.bottom())
        };
        let count = if wide {
            LANES.min(margin.saturating_sub(6) / STRIP)
        } else {
            LANES.min(c.height / 55)
        };
        for lane in 0..count {
            let index = bank * LANES + lane;
            let offset = if wide { lane * span / 13 } else { 0 };
            let length = span - offset;
            let elbow = if wide {
                0
            } else {
                span * (11 + lane * 5) / 100
            };
            let rise = if wide {
                margin - 7 - lane * STRIP
            } else {
                h * (if bank == 0 { 11 } else { 8 } + lane) / 100
            };
            let port = if wide {
                2
            } else {
                c.height * (if bank == 0 { 14 } else { 8 } + lane * 4) / 100
            };
            let phase = ((ms % PERIOD) as usize + index * 2371 + 1280) % PERIOD as usize;
            let head = (PERIOD as usize - phase) * (length + length / 3) / PERIOD as usize;
            let tail = (length / 5).max(40);
            let mut low = h;
            let mut high = 0;
            for i in 0..length {
                let bend = i.saturating_sub(elbow).min(rise);
                let inside = if wide {
                    -(port as isize)
                } else {
                    port as isize
                } - bend as isize;
                let y = if bank == 0 {
                    c.top as isize + inside
                } else {
                    c.bottom() as isize - inside
                };
                let x = start + offset + i;
                if d.render_clip.is_some_and(|clip| x < clip.left || x >= clip.right) {
                    continue;
                }
                let delta = i as isize + (length / 5) as isize - head as isize;
                let energy = if delta < 0 {
                    255usize.saturating_sub(delta.unsigned_abs() * 18)
                } else {
                    255usize.saturating_sub(delta as usize * 255 / tail)
                };
                let fade = ((length - i) * 255 / (length / 6)).min(255);
                let depth =
                    80 + 175 * (i + lane * 73).abs_diff(length / 2).min(length / 2) / (length / 2);
                for k in 0..STRIP {
                    let row = y + k as isize - RADIUS as isize;
                    if row < 0 || row >= h as isize {
                        continue;
                    }
                    let row = row as usize;
                    if d.render_clip.is_some_and(|clip| row < clip.top || row >= clip.bottom) {
                        continue;
                    }
                    if wide && row >= c.top && row < c.bottom() {
                        continue;
                    }
                    low = low.min(row);
                    high = high.max(row + 1);
                    if let Some((base, capture)) = cache.as_mut() {
                        let pixel = &mut base[(index * SPAN + i) * STRIP + k];
                        // Coordinates are clipped above and the row stride belongs to the display.
                        unsafe {
                            let dst = d.buffer.add(row * d.stride + x);
                            if *capture {
                                *pixel = dst.read_volatile();
                            } else {
                                dst.write_volatile(*pixel);
                            }
                        }
                    }
                    let r = k.abs_diff(RADIUS);
                    let node = i.abs_diff(3).pow(2) + r * r;
                    let pad = node <= 10;
                    let core = r == 0 || (pad && node >= 4);
                    let halo = (6 - r) * (6 - r);
                    let light = energy * energy / 255;
                    let alpha = if core {
                        145 + light * 110 / 255
                    } else {
                        halo * (22 + light * 3 / 4) / 36
                    };
                    let alpha = alpha * fade / 255 * (depth + (255 - depth) * energy / 255) / 255;
                    if alpha > 0 {
                        d.blend_color_unchecked(
                            x,
                            row,
                            if core {
                                (32 + light * 208 / 255) as u8
                            } else {
                                0
                            },
                            (135 + energy * 119 / 255) as u8,
                            255,
                            alpha as u8,
                        );
                    }
                }
            }
            if high > low {
                d.mark_dirty_rect(start + offset, low, length, high - low);
            }
        }
    }
}

// ------------------------=
// FUNC: animate
// DESC: Present first-boot trace damage while preserving the pointer and all enrollment controls.
// ------------------=
#[cfg(target_os = "none")]
pub fn animate(visible: bool, reduced: bool) -> bool {
    unsafe {
        let scene = &mut *core::ptr::addr_of_mut!(SCENE);
        if !visible {
            scene.size = (0, 0);
            return false;
        }
        let now = crate::ui::performance::monotonic_ns().unwrap_or(0) / 1_000_000;
        if reduced || scene.size.0 == 0 || now.saturating_sub(scene.time) < 33 {
            return false;
        }
        let Some(c) = (*core::ptr::addr_of_mut!(super::CONSOLE)).as_mut() else {
            return false;
        };
        c.restore_cursor();
        let changed = scene.refresh(&mut c.display, now, reduced);
        c.save_and_draw_cursor(c.cursor_x, c.cursor_y);
        c.display.present_damage();
        changed
    }
}

#[cfg(not(target_os = "none"))]
impl Circuits {
    // ------------------------=
    // FUNC: capture
    // DESC: Exercise native restoration with a host-owned framebuffer and isolated state.
    // ------------------=
    pub(super) fn capture(&mut self, d: &mut DisplayDevice, card: InstallerRect) {
        self.card = card;
        self.size = (d.width, d.height);
        self.time = 0;
        paint(d, card, 0, Some((&mut self.base, true)));
    }
}

#[cfg(not(target_os = "none"))]
std::thread_local! {
    pub(super) static PREVIEW: std::cell::RefCell<Option<Box<Circuits>>> = const {std::cell::RefCell::new(None)};
}
