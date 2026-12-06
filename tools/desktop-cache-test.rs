//! Exercises production application cache ownership across independent widget updates.

// ------------------------=
// FUNC: contract
// DESC: Verifies widget progress reuses application pixels, application edits rebuild once, and transparent composition still follows the current backdrop.
// ------------------=
pub fn contract() {
    use crate::{DisplayDevice, retained_windows};
    let (width, height) = (320, 240);
    let mut pixels = vec![0u32; width * height];
    let mut display = DisplayDevice {
        buffer: pixels.as_mut_ptr(), width, height, stride: width, format: 0,
        render_clip: None, fast_motion_frame: true, submissions: 0,
        template_typography: [0; 3], recording_surface: false,
    };
    retained_windows::invalidate();
    let bounds = (40, 40, 100, 80);
    let mut paints = 0;
    let mut previous_chat = 0;
    let mut previous = 0x12345678;
    for update in 0..120u64 {
        let chat = update.wrapping_mul(0x9e3779b97f4a7c15);
        let content = 0x12345678 ^ (chat as u32 ^ (chat >> 32) as u32);
        assert!(!retained_windows::invalidate_content(previous, previous_chat, content, chat));
        let backdrop = 0x102030 + update as u32;
        pixels.fill(backdrop);
        display.retained_window(0, bounds, |target| {
            paints += 1;
            target.fill_rect_alpha(40, 40, 100, 80, 100, 140, 180, 128);
        });
        assert_eq!(paints, 1);
        // Premultiplied retained foreground must still blend with changed
        // underlying pixels; retaining it must never freeze the backdrop.
        let source = (128 << 24) | (180 * 128 / 255) << 16
            | (140 * 128 / 255) << 8 | (100 * 128 / 255);
        assert_eq!(pixels[70 * width + 70], retained_windows::over(source, backdrop));
        previous = content;
        previous_chat = chat;
    }
    assert!(retained_windows::invalidate_content(previous, previous_chat, previous ^ 1, previous_chat));
    display.retained_window(0, bounds, |target| {
        paints += 1;
        target.fill_rect(40, 40, 100, 80, 17, 29, 43);
    });
    assert_eq!(paints, 2);
    assert_eq!(pixels[70 * width + 70], 17 | 29 << 8 | 43 << 16);
    display.retained_window(0, bounds, |_| panic!("unchanged app repainted"));
    retained_windows::invalidate();
}
