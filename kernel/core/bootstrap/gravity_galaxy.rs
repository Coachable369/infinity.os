use super::*;
use crate::ui::spatial::{galaxy::Camera, orbit_sine, SpatialState};

const PLATE: &[u8; 1024 * 512 * 3] =
    include_bytes!("../../../assets/ui-design-kit/default/gravity-galaxy.rgb");
const BODIES: &[u8] = include_bytes!("../../../assets/ui-design-kit/default/gravity-bodies.bmp");

pub(super) const SMALL_BODIES: &[u8] =
    include_bytes!("../../../assets/ui-design-kit/default/gravity-bodies-small.bmp");
const SURFACES: &[u8; 4 * 256 * 128 * 3] =
    include_bytes!("../../../assets/ui-design-kit/default/gravity-longitudes.rgb");
const SPHERE: &[u8; 192 * 192 * 4] =
    include_bytes!("../../../assets/ui-design-kit/default/gravity-globe.uvla");

// ------------------------=
// FUNC: globe
// DESC: Rotates a full longitude texture on a tilted sphere with fixed directional light and antialiased limb coverage.
// ------------------=
pub(super) fn globe(
    d: &mut DisplayDevice,
    sprite: usize,
    left: usize,
    top: usize,
    size: usize,
    phase: i32,
) {
    let Some(region) = d.clipped_render_region(left, top, size, size) else {
        return;
    };
    let offset = phase.wrapping_mul(64) as u32;
    for y in region.top..region.bottom {
        let row = (y - top) * 192 / size;
        for x in region.left..region.right {
            let at = (row * 192 + (x - left) * 192 / size) * 4;
            let coverage = SPHERE[at + 3];
            if coverage == 0 {
                continue;
            }
            let longitude = (u32::from(SPHERE[at]) * 256 + offset) & 65535;
            let base = (sprite * 128 + usize::from(SPHERE[at + 1])) * 256;
            let a = (base + (longitude >> 8) as usize) * 3;
            let b = (base + (((longitude >> 8) + 1) & 255) as usize) * 3;
            let f = longitude & 255;
            let shade = u32::from(SPHERE[at + 2]);
            let channel = |i: usize| {
                let lit = (((u32::from(SURFACES[a + i]) * (256 - f) + u32::from(SURFACES[b + i]) * f)
                    * shade)
                    >> 16) as u8;
                if sprite == 0 { lit.max([42, 12, 1][i]) } else { lit }
            };
            d.blend_color(
                x as i32,
                y as i32,
                channel(0),
                channel(1),
                channel(2),
                coverage,
            );
        }
    }
}

// ------------------------=
// FUNC: glint
// DESC: Composites a soft, clipped astronomical particle with a luminous core and falloff.
// ------------------=
fn glint(d: &mut DisplayDevice, x: i32, y: i32, color: [u8; 3], power: u8) {
    for (dx, dy, weight) in [
        (0, 0, 255),
        (-1, 0, 78),
        (1, 0, 78),
        (0, -1, 78),
        (0, 1, 78),
    ] {
        d.blend_color(
            x + dx,
            y + dy,
            color[0],
            color[1],
            color[2],
            (u32::from(power) * weight / 255) as u8,
        );
    }
}
// ------------------------=
// FUNC: dust_glow
// DESC: Composites a feathered blue-white footprint that fades continuously into space.
// ------------------=
fn dust_glow(d: &mut DisplayDevice, x: i32, y: i32, radius: i32, color: [u8;3], power: i32) {
    let rr = radius*radius;
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            let weight = rr - dx*dx - dy*dy;
            if weight > 0 {
                let alpha = (power*weight/rr)*weight/rr;
                if alpha > 0 { d.blend_color(x+dx,y+dy,color[0],color[1],color[2],alpha as u8); }
            }
        }
    }
}

// ------------------------=
// FUNC: dust_arm
// DESC: Samples the camera-projected spiral and carries persistent grains through its luminous ribbon.
// ------------------=
fn dust_arm(d:&mut DisplayDevice, camera:Camera, target:usize, group:usize, fade:i32) {
    let mut last = camera.project(target,camera.spiral(group,0,0));
    let unit = (d.height as i32/550).clamp(1,3);
    for step in 1..=64 {
        let next = camera.project(target,camera.spiral(group,step,0));
        let (x0,y0) = (last.0*d.width as i32/1000,last.1*d.height as i32/1000);
        let (dx,dy) = (next.0*d.width as i32/1000-x0,next.1*d.height as i32/1000-y0);
        let radius = unit*(4+step as i32/10);
        let samples = (dx.abs().max(dy.abs())/(radius/3).max(1)).max(1);
        for j in 0..samples {
            let x=x0+dx*j/samples;
            let y=y0+dy*j/samples;
            dust_glow(d,x,y,radius,[106,166,240],10*fade/255);
            dust_glow(d,x,y,(radius/2).max(2),[178,216,255],22*fade/255);
        }
        for lane in 0..12u32 {
            let seed=((step as u32)*73+lane*491+group as u32*173).wrapping_mul(2654435761);
            let phase=camera.phase*(1+(lane%3) as i32)+((seed>>8)&4095) as i32;
            let along=((seed&255) as i32 + orbit_sine(phase)/16).clamp(0,255);
            let spread=(radius*(6+((seed>>12)&15) as i32))/10;
            let x=x0+dx*along/255+spread*orbit_sine(phase+1024)/1024;
            let y=y0+dy*along/255+spread*orbit_sine(phase*2)/1400;
            let intensity=(54+((seed>>18)&95) as i32+orbit_sine(phase)/32)*fade/255;
            glint(d,x,y,[180,216,254],intensity as u8);
        }
        last=next;
    }
}
// ------------------------=
// FUNC: tracks
// DESC: Shows the governing body with faint continuous inclined orbit lanes in the detail views.
// ------------------=
fn tracks(d: &mut DisplayDevice, state: &SpatialState, camera: Camera) {
    if camera.overview {
        return;
    }
    for (index, slot) in state.items.iter().enumerate() {
        let Some(item) = slot else {
            continue;
        };
        if item.collection != state.selected_ring || item.parent.map(usize::from) != camera.planet {
            continue;
        }
        let center = match camera.planet {
            Some(parent) => camera.body(state, parent),
            None => camera.sun(state, usize::from(item.collection)),
        };
        let Some(center) = center else {
            continue;
        };
        let ordinal = state.items[..index]
            .iter()
            .flatten()
            .filter(|v| v.parent == item.parent && v.collection == item.collection)
            .count() as i32;
        let radius = camera.radius(item.parent.is_some(), ordinal);
        let rx = radius * d.height as i32 / 1000;
        let ry = radius * d.height as i32 * 1024 / 2_100_000;
        let cx = center.x * d.width as i32 / 1000;
        let cy = center.y * d.height as i32 / 1000;
        // Scan by column so shallow arcs stay continuous at every framebuffer scale.
        for dx in -rx..=rx {
            let frac =
                1_000_000 - (dx as i64 * dx as i64 * 1_000_000 / (i64::from(rx).max(1).pow(2)));
            let offset = frac.max(0).isqrt() as i32 * ry;
            for sign in [-1, 1] {
                let y = cy + sign * offset / 1000;
                let remainder = (offset % 1000) as u32;
                d.blend_color(
                    cx + dx,
                    y,
                    153,
                    184,
                    210,
                    (62 * (1000 - remainder) / 1000) as u8,
                );
                d.blend_color(
                    cx + dx,
                    y + sign,
                    153,
                    184,
                    210,
                    (62 * remainder / 1000) as u8,
                );
            }
        }
    }
}

// ------------------------=
// FUNC: particles
// DESC: Samples previous orbital phases for each body's dust trail and contracts particles toward newly created bodies.
// ------------------=
fn particles(d: &mut DisplayDevice, state: &SpatialState, camera: Camera) {
    for i in 0..state.items.len() {
        let Some(b) = camera.body(state, i) else {
            continue;
        };
        let color = if b.sprite == 3 {
            [174, 203, 235]
        } else {
            [106, 186, 220]
        };
        if camera.planet != Some(i) {
            for k in 1..=12 {
                let past = Camera {
                    phase: camera.phase - k * 4,
                    ..camera
                };
                if let Some(p) = past.body(state, i) {
                    let jitter = orbit_sine(camera.phase * 3 + i as i32 * 937 + k * 609) * 2 / 1024;
                    glint(
                        d,
                        p.x * d.width as i32 / 1000,
                        p.y * d.height as i32 / 1000 + jitter,
                        color,
                        ((13 - k) * 7) as u8,
                    );
                }
            }
        }
        let remaining = 255 - i32::from(camera.formation[i]);
        if remaining > 0 {
            let radius = (8 + remaining * 70 / 255) * d.height as i32 / 1000;
            for k in 0..22 {
                let phase = k * 1565 + camera.phase * 11;
                let x = b.x * d.width as i32 / 1000 + orbit_sine(phase + 1024) * radius / 1024;
                let y = b.y * d.height as i32 / 1000 + orbit_sine(phase) * radius / 1500;
                glint(d, x, y, [232, 211, 166], remaining as u8);
            }
        }
    }
}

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
    let top = h * 140 / 1000;
    let height = h * 680 / 1000;
    let previous_clip = d.render_clip;
    d.intersect_render_clip(0,top,w,height);
    d.fill_rect(0,top,w,height,3,9,22);
    let target = usize::from(state.selected_ring);
    let fade = 255-camera.flight();
    for i in 0..320u32 {
        let hash = i.wrapping_mul(2654435761).rotate_left(13).wrapping_mul(2246822519);
        let drift = camera.flight()*(1+(hash%5) as i32)/5;
        let x = ((hash as usize % w) as i32 - drift).rem_euclid(w as i32);
        let y = top as i32 + (((hash >> 16) as usize % height.max(1)) as i32 + drift/3).rem_euclid(height.max(1) as i32);
        let tone = PLATE[(hash as usize % (1024*512))*3+2];
        glint(d,x,y,[138,184,238],32 + tone/3 + (hash%70) as u8);
    }
    if fade>0 {
        let (cx,cy,_) = camera.project(target,(0,0));
        let (cx,cy) = (cx*w as i32/1000,cy*h as i32/1000);
        let radius=(h as i32/19).max(4);
        for y in -radius..=radius {
            for x in -radius..=radius {
                let dist=x*x+y*y;
                if dist>=radius*radius {continue;}
                let light=radius*radius*2/(2+dist*80/(radius*radius).max(1));
                let alpha=(light*fade/(radius*radius)).min(255) as u8;
                d.blend_color(cx+x,cy+y,121,193,248,alpha);
            }
        }
        glint(d,cx,cy,[239,251,255],fade as u8);
        for group in 0..state.categories.len() {
            if camera.sun(state,group).is_none() {continue;}
            dust_arm(d,camera,target,group,fade);
        }
    }
    tracks(d, state, camera);
    if !state.reduced_motion {
        particles(d, state, camera);
    }
    for group in 0..state.categories.len() {
        if let Some(sun) = camera.sun(state, group) {
            if !(0..1000).contains(&sun.x) || !(140..820).contains(&sun.y) {continue;}
            let cx = sun.x as usize * w / 1000;
            let cy = sun.y as usize * h / 1000;
            let size = (sun.diameter as usize * h / 1000).max(8);
            let left = cx.saturating_sub(size / 2);
            let top = cy.saturating_sub(size / 2);
            if state.reduced_motion {
                d.paint_bitmap_alpha_atlas_cell(if size <= 40 { SMALL_BODIES } else { BODIES }, 2, 2, 0, left, top, size);
            } else {
                globe(d, 0, left, top, size, camera.phase * (1 + group as i32 % 2) + group as i32 * 239);
            }
            let label = crate::ui::spatial::collection_name(state, group);
            if camera.flight()<120 {
                let width = d.ui_text_width_weighted(label, 1, true) + 12;
                d.ui_text_elided_strong(
                    cx.saturating_sub(width / 2) + 6,
                    cy + size / 2 + 2,
                    width,
                    label,
                    210,
                    231,
                    255,
                );
            } else if group==target {
                d.ui_text(top.min(w / 45), top + 8, label, 230, 211, 180, 1);
            }
        }
    }
    let (order, count) = camera.order(state);
    for &i in &order[..count] {
        let b = camera.body(state, i).unwrap();
        if !(0..1000).contains(&b.x) || !(140..820).contains(&b.y) {continue;}
        let item = state.items[i].unwrap();
        let (cx, cy) = if dragging == Some(i) {
            (
                (item.x as usize + 70) * w / 1000,
                (item.y as usize + 35) * h / 1000,
            )
        } else {
            (b.x as usize * w / 1000, b.y as usize * h / 1000)
        };
        let t = usize::from(camera.formation[i]);
        let eased = t * t * (765 - 2 * t) / (255 * 255);
        let size = (b.diameter as usize * h / 1000 * (64 + 191 * eased / 255) / 255).max(3);
        let left = cx.saturating_sub(size / 2);
        let top = cy.saturating_sub(size / 2);
        if !state.reduced_motion {
            globe(d, b.sprite, left, top, size, camera.phase * (1 + i as i32 % 3) + i as i32 * 127);
        } else {
            d.paint_bitmap_alpha_atlas_cell(
                if size <= 40 { SMALL_BODIES } else { BODIES },
                2,
                2,
                b.sprite,
                left,
                top,
                size,
            );
        }
        if camera.overview || (item.parent.is_some() && camera.planet.is_none() && i != focus) {
            continue;
        }
        let label_width = (w / 3).min(d.ui_text_width_weighted(item.name.get(), 1, true) + 14);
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
    d.render_clip = previous_clip;
}
