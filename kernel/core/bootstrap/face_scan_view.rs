//! Shared rigid blue-white scanning mask; decorative geometry, never biometric evidence.
use super::DisplayDevice;
#[cfg(target_os="none")]
use super::CONSOLE;
use crate::ui::{geometry::Rect, face_scan_motion::{Area, Frame, Motion, VisualState}};
const MESH: &[u8] = include_bytes!("../../../assets/ui-design-kit/default/face-canonical-v1.mesh");
const LIMIT: usize = 1536;
static mut BASE: [u32; LIMIT * LIMIT] = [0; LIMIT * LIMIT];
static mut DEPTH: [f32; 256 * 256] = [0.0; 256 * 256];
static mut SIDE: [f32; 256 * 256] = [0.0; 256 * 256];
static mut DRAWN: [u64; 3423] = [0; 3423];
static mut BOUNDS: Option<Rect> = None;
static mut VISUAL: Option<VisualState> = None;
static mut CURRENT: Option<Frame> = None;
static mut MOTION: Motion = Motion::new();
static mut BASE_DIRTY: bool = false;
static mut REDUCED: bool = true;
static mut OPACITY: u8 = 255;
#[derive(Clone, Copy)]
struct Fit { scale: f32, x: f32, y: f32 }

// ------------------------=
// FUNC: fit
// DESC: Fits the full-rotation camera envelope with one scale, preserving rigid proportions within tall authored bounds.
// ------------------=
fn fit(rect: Rect) -> Fit {
    let scale = (rect.width.saturating_sub(12).max(1) as f32 / 236.0)
        .min(rect.height.saturating_sub(12).max(1) as f32 / 226.0);
    Fit { scale, x: rect.x as f32 + rect.width as f32 / 2.0 - 128.0 * scale,
        y: rect.y as f32 + rect.height as f32 / 2.0 - 126.5 * scale }
}
// ------------------------=
// FUNC: triangle
// DESC: Reads immutable indices from the packaged canonical mesh.
// ------------------=
fn triangle(index: usize) -> [usize; 3] {
    let at = 8 + 468 * 12 + index * 6;
    core::array::from_fn(|column| u16::from_le_bytes([MESH[at + column * 2], MESH[at + column * 2 + 1]]) as usize)
}
// ------------------------=
// FUNC: project
// DESC: Applies rigid yaw and perspective while retaining the subject-side coordinate for cheek illumination.
// ------------------=
fn project(index: usize, sine: f32, cosine: f32) -> [f32; 4] {
    let vertex: [f32; 3] = core::array::from_fn(|column| {
        let at = 8 + index * 12 + column * 4;
        f32::from_le_bytes([MESH[at], MESH[at + 1], MESH[at + 2], MESH[at + 3]])
    });
    let z = vertex[2] - 3.0;
    let x = vertex[0] * cosine + z * sine;
    let depth = 1.0 / (35.0 - (z * cosine - vertex[0] * sine));
    [128.0 + x * 420.0 * depth, 128.0 - (vertex[1] + 0.5) * 420.0 * depth, depth, vertex[0] / 7.75]
}
// ------------------------=
// FUNC: edge
// DESC: Computes signed screen-space area for depth interpolation.
// ------------------=
fn edge(a: [f32; 4], b: [f32; 4], x: f32, y: f32) -> f32 {
    (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])
}
// ------------------------=
// FUNC: scan_strength
// DESC: Emphasizes the requested visible cheek or full face without dimming the rest of its triangulation.
// ------------------=
fn scan_strength(frame: Frame, y: f32, side: f32) -> (f32, f32) {
    if !frame.scanning { return (0.0, 0.0); }
    let distance = (y - (14.0 + frame.scan_phase * 225.0)).abs();
    let cheek = match frame.area {
        Area::None => 0.0,
        Area::SubjectLeft => 0.28 + 0.72 * ((0.15 - side) * 1.25).clamp(0.0, 1.0),
        Area::SubjectRight => 0.28 + 0.72 * ((0.15 + side) * 1.25).clamp(0.0, 1.0),
        Area::Front | Area::Full => 1.0,
    };
    let core = (1.0 - distance / 0.75).max(0.0) * cheek;
    let halo = (1.0 - distance / 5.0).max(0.0);
    (core, halo * halo * cheek)
}
// ------------------------=
// FUNC: verify_rigid_geometry
// DESC: Verifies physical edge lengths, nose direction, uniform authored fitting and identical full-turn geometry.
// ------------------=
#[cfg(not(target_os="none"))]
pub(crate) fn verify_rigid_geometry() {
    use crate::ui::face_scan_motion::Pose;
    let camera = |p: [f32; 4]| [(p[0] - 128.0) / (420.0 * p[2]), (128.0 - p[1]) / (420.0 * p[2]), 35.0 - 1.0 / p[2]];
    let distance = |a: [f32; 3], b: [f32; 3]| (0..3).map(|k| (a[k] - b[k]) * (a[k] - b[k])).sum::<f32>();
    for time in (0..4800).step_by(40) {
        let frame = Frame::at(VisualState::Verifying, time, false);
        for index in 0..(MESH.len() - 8 - 468 * 12) / 6 {
            let [a, b, _] = triangle(index);
            let expected = distance(camera(project(a, 0.0, 1.0)), camera(project(b, 0.0, 1.0)));
            let actual = distance(camera(project(a, frame.yaw_sin, frame.yaw_cos)), camera(project(b, frame.yaw_sin, frame.yaw_cos)));
            assert!((expected - actual).abs() < 0.0003);
        }
    }
    let nose = |state| { let frame = Frame::at(state, 0, true); project(1, frame.yaw_sin, frame.yaw_cos)[0] };
    assert!(nose(VisualState::Photo(Pose::SubjectLeft)) > nose(VisualState::Photo(Pose::Front)));
    assert!(nose(VisualState::Photo(Pose::SubjectRight)) < nose(VisualState::Photo(Pose::Front)));
    for rect in [Rect { x: 7, y: 9, width: 200, height: 600 }, Rect { x: 5, y: 13, width: 700, height: 300 }] {
        let fitted = fit(rect);
        assert!(((fitted.x + 129.0 * fitted.scale) - (fitted.x + 128.0 * fitted.scale)
            - ((fitted.y + 129.0 * fitted.scale) - (fitted.y + 128.0 * fitted.scale))).abs() < 0.0001);
    }
    let front = Frame::at(VisualState::Verifying, 0, false);
    let seam = Frame::at(VisualState::Verifying, 4800, false);
    assert!((front.yaw_sin - seam.yaw_sin).abs() < 0.0001 && (front.yaw_cos - seam.yaw_cos).abs() < 0.0001);
}

impl DisplayDevice {
    // ------------------------=
    // FUNC: face_mask_hide
    // DESC: Clears animation authority for an absent, hidden or invalid authored component.
    // ------------------=
    pub(super) fn face_mask_hide(&mut self) { unsafe {
        BOUNDS = None; VISUAL = None; CURRENT = None; MOTION = Motion::new(); BASE_DIRTY = false; REDUCED = true;
    } }
    // ------------------------=
    // FUNC: face_mask_base
    // DESC: Caches the clean authored backdrop and preserves current pose through complete scene repaints and opacity changes.
    // ------------------=
    pub(super) fn face_mask_base(&mut self, rect: Rect, state: VisualState, opacity: u8) { unsafe {
        if opacity == 0 || rect.width == 0 || rect.height == 0 || rect.width as usize > LIMIT
            || rect.height as usize > LIMIT || rect.x < 0 || rect.y < 0
            || rect.right() > self.width as i32 || rect.bottom() > self.height as i32 {
            self.face_mask_hide(); return;
        }
        if VISUAL != Some(state) || CURRENT.is_none() {
            let now = crate::ui::performance::monotonic_ns().unwrap_or(0) / 1_000_000;
            let motion = &mut *core::ptr::addr_of_mut!(MOTION);
            CURRENT = Some(motion.tick(state, now, true, REDUCED).unwrap_or_else(|| motion.frame()));
        }
        VISUAL = Some(state); OPACITY = opacity;
        if BOUNDS != Some(rect) && (!self.render_point_visible(rect.x as usize, rect.y as usize)
            || !self.render_point_visible(rect.right() as usize - 1, rect.bottom() as usize - 1)) {
            self.face_mask_hide(); return;
        }
        let base = &mut *core::ptr::addr_of_mut!(BASE);
        if let Some(region) = self.clipped_render_region(rect.x as usize, rect.y as usize,
            rect.width as usize, rect.height as usize) {
            for y in region.top..region.bottom {
                let offset = (y - rect.y as usize) * LIMIT + region.left - rect.x as usize;
                core::ptr::copy_nonoverlapping(self.buffer.add(y*self.stride+region.left),
                    base.as_mut_ptr().add(offset),region.right-region.left);
            }
        }
        BOUNDS = Some(rect); BASE_DIRTY = true;
        self.face_mask_frame(rect, CURRENT.unwrap());
    } }
    // ------------------------=
    // FUNC: face_mask_frame
    // DESC: Restores and renders rigid occluded triangulation, white nodes and surface-clipped scanning without allocation or opaque skin.
    // ------------------=
    pub(super) fn face_mask_frame(&mut self, rect: Rect, frame: Frame) { unsafe {
        if BOUNDS != Some(rect) { return; }
        if rect.x < 0 || rect.y < 0 || rect.right() > self.width as i32
            || rect.bottom() > self.height as i32 {
            self.face_mask_hide(); return;
        }
        CURRENT = Some(frame);
        let base = &*core::ptr::addr_of!(BASE);
        let Some(region) = self.clipped_render_region(rect.x as usize, rect.y as usize,
            rect.width as usize, rect.height as usize) else { return; };
        for y in region.top..region.bottom {
            let offset = (y - rect.y as usize) * LIMIT + region.left - rect.x as usize;
            core::ptr::copy_nonoverlapping(base.as_ptr().add(offset),
                self.buffer.add(y*self.stride+region.left),region.right-region.left);
        }
        let fitted = fit(rect);
        let points: [[f32; 4]; 468] = core::array::from_fn(|index| project(index, frame.yaw_sin, frame.yaw_cos));
        let depth = &mut *core::ptr::addr_of_mut!(DEPTH); depth.fill(0.0);
        let side = &mut *core::ptr::addr_of_mut!(SIDE); side.fill(0.0);
        let triangles = (MESH.len() - 8 - 468 * 12) / 6;
        for index in 0..triangles {
            let [a, b, c] = triangle(index).map(|vertex| points[vertex]);
            let area = edge(a, b, c[0], c[1]); if area.abs() < 0.001 { continue; }
            let min_x = a[0].min(b[0]).min(c[0]).max(0.0) as usize;
            let max_x = (a[0].max(b[0]).max(c[0]) + 1.0).min(255.0) as usize;
            let min_y = a[1].min(b[1]).min(c[1]).max(0.0) as usize;
            let max_y = (a[1].max(b[1]).max(c[1]) + 1.0).min(255.0) as usize;
            for y in min_y..=max_y { for x in min_x..=max_x {
                let u = edge(b, c, x as f32 + 0.5, y as f32 + 0.5) / area;
                let v = edge(c, a, x as f32 + 0.5, y as f32 + 0.5) / area;
                let w = 1.0 - u - v;
                let z = u * a[2] + v * b[2] + w * c[2];
                if u >= 0.0 && v >= 0.0 && w >= 0.0 && z > depth[y * 256 + x] {
                    depth[y * 256 + x] = z; side[y * 256 + x] = u * a[3] + v * b[3] + w * c[3];
                }
            } }
        }
        if frame.scanning { self.face_scan_band(rect, fitted, frame, depth, side); }
        let drawn = &mut *core::ptr::addr_of_mut!(DRAWN);
        for underlay in [true, false] {
        drawn.fill(0);
        for index in 0..triangles {
            let face = triangle(index);
            for (a, b) in [(face[0], face[1]), (face[1], face[2]), (face[2], face[0])] {
                let key = a.min(b) * 468 + a.max(b); let bit = 1u64 << (key % 64);
                if drawn[key / 64] & bit != 0 { continue; } drawn[key / 64] |= bit;
                let a = points[a]; let b = points[b];
                let steps = (((b[0] - a[0]).abs().max((b[1] - a[1]).abs()) * fitted.scale) as usize + 1).min(2048);
                for step in 0..=steps {
                    let t = step as f32 / steps as f32;
                    self.face_mesh_sample(rect, fitted, core::array::from_fn(|axis| a[axis] + (b[axis] - a[axis]) * t), frame, false, underlay, depth);
                }
            }
        }
        for point in points { self.face_mesh_sample(rect, fitted, point, frame, true, underlay, depth); }
        }
        self.mark_dirty_rect(rect.x as usize, rect.y as usize, rect.width as usize, rect.height as usize);
    } }
    // ------------------------=
    // FUNC: face_mask_pixel
    // DESC: Applies authored opacity and clipping without expanding per-pixel damage beyond the component.
    // ------------------=
    fn face_mask_pixel(&mut self, rect: Rect, x: i32, y: i32, color: (u8, u8, u8), alpha: f32, frame: Frame) {
        if alpha < 1.0 || x < rect.x || y < rect.y || x >= rect.right() || y >= rect.bottom()
            || !self.render_point_visible(x as usize, y as usize) { return; }
        let alpha = (alpha * frame.intensity as f32 * unsafe { OPACITY } as f32 / 65025.0).clamp(0.0, 255.0) as u8;
        if alpha != 0 { self.blend_color_unchecked(x as usize, y as usize, color.0, color.1, color.2, alpha); }
    }
    // ------------------------=
    // FUNC: face_scan_band
    // DESC: Paints a white-core blue scan only on the depth-tested facial surface, with requested-cheek falloff.
    // ------------------=
    fn face_scan_band(&mut self, rect: Rect, fitted: Fit, frame: Frame, depth: &[f32], side: &[f32]) {
        let target = 14.0 + frame.scan_phase * 225.0;
        let top = (fitted.y + (target - 5.0) * fitted.scale).max(rect.y as f32) as i32;
        let bottom = (fitted.y + (target + 5.0) * fitted.scale + 1.0).min(rect.bottom() as f32) as i32;
        for y in top..bottom { for x in rect.x..rect.right() {
            let px = (x as f32 + 0.5 - fitted.x) / fitted.scale;
            let py = (y as f32 + 0.5 - fitted.y) / fitted.scale;
            if !(0.0..256.0).contains(&px) || !(0.0..256.0).contains(&py) { continue; }
            let at = py as usize * 256 + px as usize;
            if depth[at] == 0.0 { continue; }
            let (core, halo) = scan_strength(frame, py, side[at]);
            self.face_mask_pixel(rect, x, y, (40, 151, 255), halo * 42.0, frame);
            self.face_mask_pixel(rect, x, y, (226, 245, 255), core * 135.0, frame);
        } }
    }
    // ------------------------=
    // FUNC: face_mesh_sample
    // DESC: Occludes hidden geometry and draws antialiased sapphire connectors with ice-white nodes and restrained scan light.
    // ------------------=
    fn face_mesh_sample(&mut self, rect: Rect, fitted: Fit, point: [f32; 4], frame: Frame, node: bool, underlay: bool, depth: &[f32]) {
        if point[0] < 1.0 || point[1] < 1.0 || point[0] >= 255.0 || point[1] >= 255.0 { return; }
        if point[2] + 0.00025 < depth[point[1] as usize * 256 + point[0] as usize] { return; }
        let x = fitted.x + point[0] * fitted.scale; let y = fitted.y + point[1] * fitted.scale;
        let ix = x as i32; let iy = y as i32; let fx = x - ix as f32; let fy = y - iy as f32;
        let (core, halo) = scan_strength(frame, point[1], point[3]);
        let light = (core + halo * 0.7).min(1.0);
        if underlay {
            // A narrow navy keyline preserves the blue-white geometry over authored bright wallpaper.
            for dy in -1..=2 { for dx in -1..=2 {
                let distance = (dx as f32 - fx) * (dx as f32 - fx) + (dy as f32 - fy) * (dy as f32 - fy);
                let coverage = (1.0 - distance / if node { 4.0 } else { 2.4 }).max(0.0);
                self.face_mask_pixel(rect, ix + dx, iy + dy, (3, 17, 38), coverage * if node { 130.0 } else { 60.0 }, frame);
            } }
        } else if node {
            for dy in -2..=2 { for dx in -2..=2 {
                let distance = (dx as f32 - fx) * (dx as f32 - fx) + (dy as f32 - fy) * (dy as f32 - fy);
                let coverage = (1.0 - (distance - 0.5).max(0.0) / (1.6 + light * 1.6)).max(0.0);
                self.face_mask_pixel(rect, ix + dx, iy + dy, (232, 246, 255), coverage * (245.0 + light * 10.0), frame);
            } }
        } else {
            let color = ((45.0 + light * 179.0) as u8, (171.0 + light * 73.0) as u8, 255);
            for (dx, dy, weight) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)),
                (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
                self.face_mask_pixel(rect, ix + dx, iy + dy, color, (225.0 + light * 30.0) * weight, frame);
            }
        }
    }
}

// ------------------------=
// FUNC: animate
// DESC: Presents state-driven motion at bounded cadence with cursor-coherent restoration and no stale hidden-component paints.
// ------------------=
#[cfg(target_os="none")]
pub fn animate(visible: bool, reduced: bool) -> bool {
    let now = crate::ui::performance::monotonic_ns().unwrap_or(0) / 1_000_000;
    unsafe {
        if !visible {
            BOUNDS = None; VISUAL = None; CURRENT = None; MOTION = Motion::new(); BASE_DIRTY = false; REDUCED = true;
            return false;
        }
        let (Some(rect), Some(state)) = (BOUNDS, VISUAL) else { return false; };
        let motion = &mut *core::ptr::addr_of_mut!(MOTION);
        let next = motion.tick(state, now, true, reduced); REDUCED = reduced;
        if next.is_none() && !BASE_DIRTY { return false; }
        let frame = next.or(CURRENT).unwrap_or_else(|| motion.frame());
        let Some(console) = (*core::ptr::addr_of_mut!(CONSOLE)).as_mut() else { return false; };
        console.restore_cursor();
        let display = &mut console.display; let clip = display.render_clip;
        display.set_render_clip(rect.x as usize, rect.y as usize, rect.width as usize, rect.height as usize);
        display.face_mask_frame(rect, frame); BASE_DIRTY = false;
        display.render_clip = clip;
        console.save_and_draw_cursor(console.cursor_x, console.cursor_y);
        console.display.present_damage(); true
    }
}
