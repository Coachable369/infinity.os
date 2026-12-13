//! Exercise the installer pixel compositor independently of firmware display transport.
#[path = "../kernel/ui/installer_glass.rs"]
mod scene;
use std::{fs, io::Write};

// ------------------------=
// FUNC: main
// DESC: Captures the reference-size frame and checks incremental animation, disclosure, scaling and measured fill.
// ------------------=
fn main() {
    let (w, h) = (1672, 941);
    let label = b"INSTALLING KERNEL, DRIVERS AND CORE COMPONENTS - 1309696 / 1428755 KiB";
    let mut pixels = vec![[0u8; 3]; w * h];
    let draw = |frame: &mut Vec<[u8; 3]>, rect, p, details, phase| {
        scene::render(w, h, rect, p, label, details, phase, |x, y, c| {
            frame[y * w + x] = c
        });
    };
    draw(&mut pixels, scene::FULL, 54, false, 0);
    fs::create_dir_all("builds/validation/installer-glass").unwrap();
    let mut f = fs::File::create("builds/validation/installer-glass/frame.ppm").unwrap();
    write!(f, "P6\n{w} {h}\n255\n").unwrap();
    f.write_all(pixels.as_flattened()).unwrap();
    let baseline = pixels.clone();
    draw(&mut pixels, scene::TIP, 54, false, 65);
    draw(&mut pixels, scene::TRACE, 54, false, 65);
    assert_ne!(
        baseline[553 * w + 90..553 * w + 410],
        pixels[553 * w + 90..553 * w + 410]
    );
    assert_eq!(
        baseline[553 * w + 410..553 * w + 670],
        pixels[553 * w + 410..553 * w + 670]
    );
    assert_ne!(baseline[646 * w..780 * w], pixels[646 * w..780 * w]);
    let mut fresh = baseline.clone();
    draw(&mut fresh, scene::FULL, 54, false, 65);
    assert_eq!(fresh.as_slice(), pixels.as_slice());
    draw(&mut pixels, scene::READOUT, 54, true, 65);
    assert!(pixels[690 * w..750 * w] != fresh[690 * w..750 * w]);
    for p in [0, 1, 19, 53, 54, 55, 99, 100] {
        draw(&mut pixels, scene::READOUT, p, false, 0);
        for x in 105usize..655 {
            if x.abs_diff(90 + p * 580 / 100) > 13 {
                assert_eq!(pixels[553 * w + x][2] > 175, x < 90 + p * 580 / 100);
            }
        }
    }
    for p in [0, 1, 54, 99, 100] {
        draw(&mut pixels, scene::TIP, p, false, 0);
        let still = pixels[553 * w + 90..553 * w + 670].to_vec();
        draw(&mut pixels, scene::TIP, p, false, 10);
        let edge = if p <= 54 {
            p * 320 / 54
        } else {
            320 + (p - 54) * 260 / 46
        };
        let moving = &pixels[553 * w + 90..553 * w + 670];
        assert_eq!(&still[edge..], &moving[edge..]);
        if p >= 54 {
            assert_ne!(&still[..edge], &moving[..edge]);
        }
        draw(&mut pixels, scene::TIP, p, false, 0);
        assert_eq!(still, pixels[553 * w + 90..553 * w + 670]);
    }
    for (sw, sh) in [(1024, 768), (1280, 720), (1920, 1080), (2560, 1080)] {
        let (x, y, rw, rh) = scene::scale(sw, sh);
        assert!(scene::disclosure_hit(
            sw,
            sh,
            (x + 135 * rw / w) as i32,
            (y + 646 * rh / h) as i32
        ));
        assert!(!scene::disclosure_hit(sw, sh, 0, 0));
        scene::render(sw, sh, scene::FULL, 100, label, true, 17, |x, y, _| {
            assert!(x < sw && y < sh)
        });
    }
}
