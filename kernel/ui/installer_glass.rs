//! Reference-space compositor for the installer-only sapphire progress scene.
const W: usize = 1672;
const H: usize = 941;
const ART: &[u8] =
    include_bytes!("../../assets/ui-design-kit/default/installer-sapphire/scene.bmp");
const FONT: &[u8] =
    include_bytes!("../../assets/ui-design-kit/default/installer-sapphire/inter27.alpha");
const ADVANCE: &[u8] =
    include_bytes!("../../assets/ui-design-kit/default/installer-sapphire/inter27.advance");
type Color = [u8; 3];
pub type Bounds = (usize, usize, usize, usize);
pub const FULL: Bounds = (0, 0, W, H);
pub const READOUT: Bounds = (45, 372, 698, 838);
pub const TRACE: Bounds = (764, 646, 1612, 780);
pub const TIP: Bounds = (86, 537, 675, 571);

// ------------------------=
// FUNC: scale
// DESC: Fits the approved canvas without distorting the glass or its typography.
// ------------------=
pub fn scale(w: usize, h: usize) -> (usize, usize, usize, usize) {
    let width = w.min(h * W / H).max(1);
    let height = (width * H + W / 2) / W;
    (
        w.saturating_sub(width) / 2,
        h.saturating_sub(height) / 2,
        width,
        height.max(1),
    )
}
// ------------------------=
// FUNC: disclosure_hit
// DESC: Maps a pointer press into the visible disclosure row.
// ------------------=
pub fn disclosure_hit(w: usize, h: usize, x: i32, y: i32) -> bool {
    let (left, top, width, height) = scale(w, h);
    x >= left as i32
        && y >= top as i32
        && (54..265).contains(&((x as usize - left) * W / width))
        && (619..680).contains(&((y as usize - top) * H / height))
}
// ------------------------=
// FUNC: artwork
// DESC: Samples the native lossless bottom-up BGR bitmap.
// ------------------=
fn artwork(x: usize, y: usize) -> Color {
    let i = 54 + ((H - 1 - y) * W + x) * 3;
    [ART[i + 2], ART[i + 1], ART[i]]
}
// ------------------------=
// FUNC: text
// DESC: Composites proportional Inter glyphs over the sampled material.
// ------------------=
fn text(
    color: &mut Color,
    x: usize,
    y: usize,
    left: usize,
    top: usize,
    line: &[u8],
    size: usize,
    ink: Color,
) {
    if x < left || y < top || (y - top) * 27 / size >= 40 {
        return;
    }
    let mut sx = (x - left) * 27 / size;
    let sy = (y - top) * 27 / size;
    for byte in line.iter().copied() {
        let i = usize::from(byte.clamp(32, 126) - 32);
        let advance = usize::from(ADVANCE[i]);
        if sx < advance {
            let a = u16::from(FONT[sy * 3040 + i * 32 + sx]);
            for c in 0..3 {
                color[c] = ((u16::from(color[c]) * (255 - a) + u16::from(ink[c]) * a) / 255) as u8
            }
            break;
        }
        sx -= advance;
    }
}
// ------------------------=
// FUNC: circuit_light
// DESC: Shade twin banks of etched traces with staggered inward-travelling crests.
// ------------------=
pub fn circuit_light(x: usize, y: usize, phase: usize) -> u8 {
    let distance = x.abs_diff(1188);
    if !(48..420).contains(&distance) || !(646..780).contains(&y) {
        return 0;
    }
    for lane in 0..5 {
        let bend = 92 + lane * 22;
        let center = 650 + lane * 14 + distance.saturating_sub(bend).min(56);
        let dy = y.abs_diff(center);
        if dy > 2 {
            continue;
        }
        let edge = (distance - 48).min(420 - distance).min(32);
        let tail = (distance + phase % 64 * 8 + lane * 87) % 512;
        let pulse = if phase == 0 {
            0
        } else {
            140usize.saturating_sub(tail * 3)
        };
        return ((36 + pulse) * edge / 32 / (1 + dy * 3)) as u8;
    }
    0
}

// ------------------------=
// FUNC: render
// DESC: Composes real transfer state and bounded time-based highlights at framebuffer scale.
// ------------------=
pub fn render(
    w: usize,
    h: usize,
    bounds: Bounds,
    percent: usize,
    label: &[u8],
    expanded: bool,
    phase: usize,
    mut pixel: impl FnMut(usize, usize, Color),
) -> Bounds {
    let (ox, oy, width, height) = scale(w, h);
    let (x0, y0, x1, y1) = bounds;
    let rect = (
        ox + (x0 * width).div_ceil(W),
        oy + (y0 * height).div_ceil(H),
        ox + (x1 * width).div_ceil(W),
        oy + (y1 * height).div_ceil(H),
    );
    render_layer((0,0,W,H), (ox,oy,width,height), rect, percent,label,expanded,phase,&mut pixel);
    rect
}

// ------------------------=
// FUNC: render_layer
// DESC: Samples a reference component into an independently editable destination, limited to its damage clip.
// ------------------=
pub fn render_layer(source: Bounds, frame: Bounds, rect: Bounds, percent:usize, label:&[u8],
    expanded:bool, phase:usize, mut pixel:impl FnMut(usize,usize,Color)) {
    let (ox,oy,width,height)=frame;
    if width==0 || height==0 {return;}
    let p = percent.min(100);
    let digits = [
        b'0' + (p / 100) as u8,
        b'0' + (p / 10 % 10) as u8,
        b'0' + (p % 10) as u8,
        b'%',
    ];
    let number = &digits[if p == 100 {
        0
    } else if p >= 10 {
        1
    } else {
        2
    }..];
    let glyph_width = |b: u8| match b {
        b'5' => 16,
        b'4' => 17,
        b'%' => 22,
        _ => usize::from(ADVANCE[usize::from(b - 32)]),
    };
    let numeric_width: usize = number.iter().map(|b| glyph_width(*b)).sum();
    let stage: &[u8] = match p {
        0..=2 => b"Preparing installation.",
        3..=11 => b"Preparing the destination disk.",
        12..=23 => b"Copying boot files.",
        24..=42 => b"Creating the system volume.",
        43..=55 => b"Copying kernel, drivers, and core components.",
        56..=66 => b"Installing system services.",
        67..=97 => b"Verifying the installation.",
        98..=99 => b"Activating the system.",
        _ => b"Installation verified.",
    };
    let mut lines = [&[][..]; 4];
    let mut remaining = label;
    for line in &mut lines {
        let limit = remaining.len().min(48);
        let end = if limit < remaining.len() {
            remaining[..limit]
                .iter()
                .rposition(|b| *b == b' ')
                .filter(|&n| n > 0)
                .unwrap_or(limit)
        } else {
            limit
        };
        *line = &remaining[..end];
        remaining = &remaining[end..];
        if remaining.first() == Some(&b' ') {
            remaining = &remaining[1..];
        }
    }
    let end = 90
        + if p <= 54 {
            p * 320 / 54
        } else {
            320 + (p - 54) * 260 / 46
        };
    // Reference artwork has a 320-pixel lit track and 260-pixel unlit track.
    let lit = end - 90;
    for py in rect.1..rect.3 {
        let y = source.1 + (py - oy) * (source.3-source.1) / height;
        for px in rect.0..rect.2 {
            let x = source.0 + (px - ox) * (source.2-source.0) / width;
            let mut c = artwork(x, y);
            if !(43..=55).contains(&p) && (58..690).contains(&x) && (380..420).contains(&y) {
                c = artwork(x, 377);
                text(&mut c, x, y, 64, 379, stage, 27, [158, 181, 215]);
            }
            if (614..669).contains(&x) && (484..529).contains(&y)
                || (669 - numeric_width..614).contains(&x) && (484..529).contains(&y)
            {
                c = artwork(x, 482);
                let mut left = 669 - numeric_width;
                for &glyph in number {
                    let width = glyph_width(glyph);
                    if (left..left + width).contains(&x) {
                        if let Some(src) = match glyph {
                            b'5' => Some(614),
                            b'4' => Some(630),
                            b'%' => Some(647),
                            _ => None,
                        } {
                            c = artwork(src + x - left, y);
                        } else {
                            text(&mut c, x, y, left, 487, &[glyph], 27, [242, 246, 252]);
                        }
                        break;
                    }
                    left += width;
                }
            }
            if (89..670).contains(&x) && (538..571).contains(&y) {
                let source = if x < 90 {
                    x
                } else if x < end {
                    90 + (x - 90) * 320 / lit.max(1)
                } else {
                    if p == 0 && x < 660 {
                        445
                    } else if x - end < 12 {
                        410 + x - end
                    } else if x >= 660 {
                        x
                    } else {
                        422 + (x - end - 12) * 238 / (670 - end).saturating_sub(22).max(1)
                    }
                    .min(669)
                };
                c = artwork(source, y);
            }
            if expanded && (64..648).contains(&x) && (622..832).contains(&y) {
                if y < 675 && x < 265 {
                    c = artwork(x, 621);
                    text(&mut c, x, y, 108, 629, b"Hide details", 24, [170, 194, 222]);
                    if (70..89).contains(&x) && y.abs_diff(641 + x.abs_diff(79)) <= 1 {
                        c = [170, 194, 222]
                    }
                } else if y >= 683 {
                    let row = (y - 683) / 32;
                    if row < lines.len() {
                        text(
                            &mut c,
                            x,
                            y,
                            67,
                            683 + row * 32,
                            lines[row],
                            18,
                            [177, 199, 222],
                        );
                    }
                }
            }
            if (90..end).contains(&x) && (545..563).contains(&y) {
                // Color only the luminous fill, preserving the track's original glass edges.
                let depth = (y - 544).min(563 - y).min(5);
                let teal = (end - x) * depth * 64 / (lit * 5);
                c[1] = c[1].saturating_add(teal as u8);
                c[2] = c[2].saturating_sub(teal as u8 / 2);
                if phase != 0 {
                    let crest = (phase % 96) * (lit + 96) / 96;
                    let glow = 48usize.saturating_sub((x - 90 + 48).abs_diff(crest));
                    let strength = glow * depth;
                    for channel in &mut c {
                        *channel += ((255 - usize::from(*channel)) * strength / 260) as u8;
                    }
                }
            }
            let trace = circuit_light(x, y, phase);
            if trace > 0 {
                c[0] = c[0].saturating_add(trace.saturating_sub(45));
                c[1] = c[1].saturating_add((u16::from(trace) * 3 / 4) as u8);
                c[2] = c[2].saturating_add(trace);
            }
            pixel(px, py, c)
        }
    }
}
