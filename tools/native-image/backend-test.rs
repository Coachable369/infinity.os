#![allow(dead_code, unused_mut)]
#[path = "../../kernel/runtime/ai/image_generation/backend.rs"]
mod backend;
use backend::{Error, Request};

// ------------------------=
// FUNC: request
// DESC: Builds a bounded native request without boot resources or artificial image output.
// ------------------=
fn request(prompt: &[u8]) -> Request<'_> {
    Request { id: 1, prompt, seed: 44, width: 1024, height: 1024, deadline_ns: 5_000_000_000 }
}

// ------------------------=
// FUNC: bounded_prompt_and_dimensions
// DESC: Exercises the production request validator at UTF-8, length, resolution and deadline boundaries.
// ------------------=
#[test]
fn bounded_prompt_and_dimensions() {
    assert_eq!(backend::validate(request("A blue 🌌 galaxy".as_bytes())), Ok(()));
    for prompt in [b"".as_slice(), b" \t\n", b"a\0b", &[0xFF]] {
        assert_eq!(backend::validate(request(prompt)), Err(Error::InvalidPrompt));
    }
    let exact = [b'a'; 4096];
    assert_eq!(backend::validate(request(&exact)), Ok(()));
    let oversized = [b'a'; 4097];
    assert_eq!(backend::validate(request(&oversized)), Err(Error::InvalidPrompt));
    for (width, height) in [(256, 256), (512, 768), (1024, 1024)] {
        let mut value = request(b"mountains"); value.width = width; value.height = height;
        assert_eq!(backend::validate(value), Ok(()));
    }
    for (width, height) in [(0, 1024), (255, 256), (1000, 1024), (1024, 1088)] {
        let mut value = request(b"mountains"); value.width = width; value.height = height;
        assert_eq!(backend::validate(value), Err(Error::InvalidSize));
    }
    let mut value = request(b"mountains"); value.deadline_ns = 0;
    assert_eq!(backend::validate(value), Err(Error::Deadline));
}

// ------------------------=
// FUNC: missing_native_engine_never_dispatches_or_manufactures_output
// DESC: Verifies explicit unavailability when the genuine native engine is not linked.
// ------------------=
#[test]
fn missing_native_engine_never_dispatches_or_manufactures_output() {
    assert!(!backend::available());
    assert_eq!(backend::start(request(b"a scene"), |_| panic!("Unavailable engine must not dispatch")), Err(Error::Unavailable));
    assert_eq!(backend::poll().stage, backend::Stage::Idle);
    assert!(backend::with_rgb(1, |_| ()).is_none());
    assert!(!backend::cancel(1));
    assert!(!backend::release(1));
}
