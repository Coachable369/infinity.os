use super::*;
use std::{fs, io::Write, path::Path};
use ui::spatial::{galaxy::Camera, Item, Label, SpatialState};

// ------------------------=
// FUNC: render
// DESC: Records native painter frames for a real two-system state, including a planet capture, its moons and a forming satellite.
// ------------------=
pub(super) fn render() {
    let owner = [17; 16];
    let mut state = SpatialState::new(owner);
    state.add_category(owner, b"Observatory").unwrap();
    state.add_category(owner, b"Ocean").unwrap();
    state.selected_ring = 0;
    for (name, group, parent) in [
        (b"Telescope".as_slice(), 0, None),
        (b"Spectrometer", 0, None),
        (b"Optics", 0, Some(0)),
        (b"Survey", 0, Some(0)),
        (b"Tides", 1, None),
    ] {
        let mut item = Item {
            object: [0; 16],
            name: Label::empty(),
            text: Label::empty(),
            path: Label::empty(),
            collection: group,
            parent,
            expanded: false,
            x: 0,
            y: 0,
            links: 0,
        };
        assert!(item.name.set(name) && item.text.set(name));
        state.gather(owner, item).unwrap();
    }
    let out = Path::new("builds/.studio-work/gravity");
    let mut file = fs::File::create(out.join("frames.rgb")).unwrap();
    let (w, h) = (800, 800);
    let mut pixels = vec![0u32; w * h];
    let mut device = DisplayDevice {
        buffer: pixels.as_mut_ptr(),
        width: w,
        height: h,
        stride: w,
        format: 0,
        render_clip: None,
        fast_motion_frame: false,
        submissions: 0,
        template_typography: [0; 3],
        recording_surface: false,
    };
    let mut camera = Camera {
        overview: true,
        aspect:1000,
        planet: None,
        approach: 255,
        origin: (500, 480),
        formation: [255; 16],
        phase: 0,
    };
    // Isolate axial motion from camera, satellite and background motion.
    for sprite in 0..4 {
        pixels.fill(0);
        gravity_galaxy::globe(&mut device, sprite, 0, 0, 96, 0);
        let first = pixels.clone();
        pixels.fill(0);
        gravity_galaxy::globe(&mut device, sprite, 0, 0, 96, 181);
        let mut changed = 0;
        for y in 0..96 {
            for x in 0..96 {
                let at = y * w + x;
                let radius2 = (x as i32 - 48).pow(2) + (y as i32 - 48).pow(2);
                if radius2 > 49 * 49 {
                    assert_eq!((first[at], pixels[at]), (0, 0));
                }
                if radius2 < 44 * 44 {
                    assert!(first[at] != 0 && pixels[at] != 0);
                }
                if first[at] != pixels[at] {
                    changed += 1;
                }
            }
        }
        assert!(changed > 4000);
        pixels.fill(0);
        gravity_galaxy::globe(&mut device, sprite, 0, 0, 96, 1024);
        assert_eq!(pixels, first);
    }
    let mut previous = Vec::new();
    for frame in 0..204 {
        camera.phase = 105 + frame * 4;
        if frame == 42 {
            let sun = camera.sun(&state, 0).unwrap();
            camera.origin = (sun.x, sun.y);
            camera.overview = false;
        }
        if frame == 92 {
            let planet = camera.body(&state, 0).unwrap();
            camera.origin = (planet.x, planet.y);
            camera.planet = Some(0);
        }
        let elapsed = if frame >= 92 {
            frame - 92
        } else if frame >= 42 {
            frame - 42
        } else {
            20
        };
        camera.approach = (elapsed * 255 / 14).min(255);
        if frame>=144 {
            camera.planet=None;
            camera.overview=true;
            camera.approach=((frame-144)*255/32).min(255);
        }
        camera.formation[3] = if frame >= 100 {
            ((frame - 100) * 255 / 22).min(255) as u8
        } else {
            255
        };
        gravity_galaxy::paint(&mut device, &state, camera, 0, None);
        let mut rgb = Vec::with_capacity(w * 544 * 3);
        for pixel in &pixels[(h * 140 / 1000) * w..(h * 140 / 1000 + 544) * w] {
            rgb.extend_from_slice(&pixel.to_le_bytes()[..3]);
        }
        assert_ne!(
            rgb.as_slice(),
            previous.as_slice(),
            "animation stalled at frame {frame}"
        );
        file.write_all(&rgb).unwrap();
        previous = rgb;
    }
}
