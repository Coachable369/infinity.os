//! Typed presentation tests; the production Setup adapter is exercised by the native renderer harness.
#![allow(dead_code)]

#[path = "../kernel/ui/face_scan_motion.rs"]
mod face_scan_motion;

use face_scan_motion::{Area, Frame, Motion, Pose, VisualState, FRAME_MS, REVOLUTION_MS, TRANSITION_MS};

// ------------------------=
// FUNC: near
// DESC: Compares numeric geometry within floating-point precision rather than rendered copy.
// ------------------=
fn near(actual: f32, expected: f32) { assert!((actual - expected).abs() < 0.001, "{actual} != {expected}"); }

// ------------------------=
// FUNC: angular_delta
// DESC: Measures physical angular displacement across the full-turn wrap.
// ------------------=
fn angular_delta(from: f32, to: f32) -> f32 {
    let mut value = to - from;
    while value > 180.0 { value -= 360.0; }
    while value < -180.0 { value += 360.0; }
    value
}

// ------------------------=
// FUNC: preview_identifiers_are_bounded_presentation_only
// DESC: Proves every supported Studio stage maps to the same native visual type and other identifiers fail.
// ------------------=
#[test]
fn preview_identifiers_are_bounded_presentation_only() {
    let expected = [VisualState::Photo(Pose::Front), VisualState::Photo(Pose::SubjectLeft),
        VisualState::Photo(Pose::SubjectRight), VisualState::Verifying, VisualState::Complete];
    for (index, state) in expected.into_iter().enumerate() {
        assert_eq!(VisualState::preview(index as u8), Some(state));
    }
    for index in 5..=u8::MAX { assert_eq!(VisualState::preview(index), None); }
}

// ------------------------=
// FUNC: photo_poses_keep_signed_orientation_and_target_area
// DESC: Verifies requested front and subject-relative cheek guidance while the scan travels independently.
// ------------------=
#[test]
fn photo_poses_keep_signed_orientation_and_target_area() {
    for (pose, yaw, area) in [(Pose::Front, 0.0, Area::Front),
        (Pose::SubjectLeft, 28.0, Area::SubjectLeft), (Pose::SubjectRight, -28.0, Area::SubjectRight)] {
        let first = Frame::at(VisualState::Photo(pose), 0, false);
        let later = Frame::at(VisualState::Photo(pose), 800, false);
        near(first.yaw_degrees, yaw);
        near(later.yaw_degrees, yaw);
        assert_eq!(first.area, area);
        assert!(first.scanning && later.scanning && !first.complete);
        assert_ne!(first.scan_phase, later.scan_phase);
        if yaw > 0.0 { assert!(first.yaw_sin > 0.0); }
        if yaw < 0.0 { assert!(first.yaw_sin < 0.0); }
    }
}

// ------------------------=
// FUNC: capture_retry_and_camera_loss_hold_requested_pose_without_active_scan
// DESC: Keeps rejected or paused guidance stable and subdued until a real retry changes presentation state.
// ------------------=
#[test]
fn capture_retry_and_camera_loss_hold_requested_pose_without_active_scan() {
    for pose in [Pose::Front, Pose::SubjectLeft, Pose::SubjectRight] {
        let live = Frame::at(VisualState::Photo(pose), 100, false);
        for state in [VisualState::Retry(pose), VisualState::Unavailable(pose)] {
            let first = Frame::at(state, 0, false);
            assert_eq!(first, Frame::at(state, 10_000, false));
            assert_eq!(first.area, live.area);
            near(first.yaw_degrees, live.yaw_degrees);
            assert!(!first.scanning && !first.complete && first.intensity < live.intensity);
        }
    }
}

// ------------------------=
// FUNC: only_durable_completion_is_presented_as_complete
// DESC: Separates preparing, review and saving from success and immediately suppresses failed scans.
// ------------------=
#[test]
fn only_durable_completion_is_presented_as_complete() {
    for state in [VisualState::Idle, VisualState::Preparing, VisualState::Review,
        VisualState::Saving, VisualState::Failed, VisualState::Cancelled] {
        let frame = Frame::at(state, 900, false);
        near(frame.yaw_degrees, 0.0);
        assert!(!frame.complete && !frame.scanning);
        assert_eq!(frame.area, Area::None);
    }
    let saved = Frame::at(VisualState::Complete, 900, false);
    assert!(saved.complete && !saved.scanning);
    let mut motion = Motion::new();
    motion.tick(VisualState::Verifying, 0, true, false);
    for now in (100..=900).step_by(100) { motion.tick(VisualState::Verifying, now, true, false); }
    let saved = motion.tick(VisualState::Complete, 901, true, false).unwrap();
    assert!(saved.complete && !saved.scanning);
    assert!(saved.yaw_degrees > 60.0, "Completion must not wait for neutral animation");
    let failure = motion.tick(VisualState::Failed, 902, true, false).unwrap();
    assert!(!failure.complete && !failure.scanning);
}

// ------------------------=
// FUNC: verification_keyframes_cover_the_full_rigid_revolution
// DESC: Exercises every quadrant, unit-length yaw and exact full-turn seam using the production evaluator.
// ------------------=
#[test]
fn verification_keyframes_cover_the_full_rigid_revolution() {
    for (time, sine, cosine) in [(0, 0.0, 1.0), (1200, 1.0, 0.0),
        (2400, 0.0, -1.0), (3600, -1.0, 0.0), (4800, 0.0, 1.0)] {
        let frame = Frame::at(VisualState::Verifying, time, false);
        near(frame.yaw_sin, sine);
        near(frame.yaw_cos, cosine);
        assert_eq!(frame.area, Area::Full);
        assert!(frame.scanning && !frame.complete);
    }
    for time in 0..REVOLUTION_MS {
        let frame = Frame::at(VisualState::Verifying, time, false);
        let next = Frame::at(VisualState::Verifying, time + 1, false);
        near(frame.yaw_sin * frame.yaw_sin + frame.yaw_cos * frame.yaw_cos, 1.0);
        assert!((frame.yaw_sin - next.yaw_sin).abs() < 0.002);
        assert!((frame.yaw_cos - next.yaw_cos).abs() < 0.002);
        assert!((0.0..1.0).contains(&frame.scan_phase));
    }
    assert_eq!(Frame::at(VisualState::Verifying, 0, false),
        Frame::at(VisualState::Verifying, REVOLUTION_MS, false));
}

// ------------------------=
// FUNC: pose_changes_ease_over_six_hundred_milliseconds
// DESC: Confirms smooth bounded transitions reach the requested angle at the specified duration.
// ------------------=
#[test]
fn pose_changes_ease_over_six_hundred_milliseconds() {
    let mut motion = Motion::new();
    motion.tick(VisualState::Photo(Pose::Front), 0, true, false);
    let changed = motion.tick(VisualState::Photo(Pose::SubjectLeft), 0, true, false).unwrap();
    near(changed.yaw_degrees, 0.0);
    let mut previous = 0.0;
    for now in (100..=TRANSITION_MS).step_by(100) {
        let frame = motion.tick(VisualState::Photo(Pose::SubjectLeft), now, true, false).unwrap();
        assert!(frame.yaw_degrees >= previous && frame.yaw_degrees - previous < 7.0);
        if now == 300 { near(frame.yaw_degrees, 14.0); }
        previous = frame.yaw_degrees;
    }
    near(previous, 28.0);
    motion.tick(VisualState::Photo(Pose::SubjectRight), 600, true, false);
    for now in (700..=1200).step_by(100) {
        motion.tick(VisualState::Photo(Pose::SubjectRight), now, true, false);
    }
    near(motion.frame().yaw_degrees, -28.0);
}

// ------------------------=
// FUNC: repeated_verification_updates_do_not_restart_rotation
// DESC: Uses the single verification visual state across repeated comparison notifications for an uninterrupted revolution.
// ------------------=
#[test]
fn repeated_verification_updates_do_not_restart_rotation() {
    let mut motion = Motion::new();
    motion.tick(VisualState::Verifying, 0, true, false);
    for now in (40..=REVOLUTION_MS).step_by(40) {
        let frame = motion.tick(VisualState::Verifying, now, true, false).unwrap();
        let expected = Frame::at(VisualState::Verifying, now, false);
        near(frame.yaw_sin, expected.yaw_sin);
        near(frame.yaw_cos, expected.yaw_cos);
        near(frame.scan_phase, expected.scan_phase);
    }
}

// ------------------------=
// FUNC: neutral_transition_takes_the_short_path_across_wrap
// DESC: Ensures a near-complete revolution returns the remaining few degrees rather than spinning backward.
// ------------------=
#[test]
fn neutral_transition_takes_the_short_path_across_wrap() {
    let mut motion = Motion::new();
    motion.tick(VisualState::Verifying, 0, true, false);
    for now in (40..=4680).step_by(40) { motion.tick(VisualState::Verifying, now, true, false); }
    near(motion.frame().yaw_degrees, 351.0);
    motion.tick(VisualState::Review, 4680, true, false);
    let mut prior = motion.frame().yaw_degrees;
    let mut total = 0.0;
    for now in (4720..=5280).step_by(40) {
        let current = motion.tick(VisualState::Review, now, true, false).unwrap().yaw_degrees;
        let step = angular_delta(prior, current);
        assert!((0.0..1.0).contains(&step));
        total += step;
        prior = current;
    }
    near(total, 9.0);
    near(prior, 0.0);
}

// ------------------------=
// FUNC: reduced_motion_is_static_and_changes_pose_immediately
// DESC: Preserves requested cheek guidance and a fixed band while suppressing all decorative rotation.
// ------------------=
#[test]
fn reduced_motion_is_static_and_changes_pose_immediately() {
    for state in [VisualState::Photo(Pose::Front), VisualState::Photo(Pose::SubjectLeft),
        VisualState::Photo(Pose::SubjectRight), VisualState::Verifying, VisualState::Complete] {
        assert_eq!(Frame::at(state, 0, true), Frame::at(state, u64::MAX, true));
        let mut motion = Motion::new();
        let expected = motion.tick(state, 0, true, true).unwrap();
        for now in (100..=2000).step_by(100) { assert_eq!(motion.tick(state, now, true, true), None); }
        assert_eq!(motion.frame(), expected);
        near(expected.scan_phase, 0.5);
    }
    let mut motion = Motion::new();
    motion.tick(VisualState::Verifying, 0, true, false);
    motion.tick(VisualState::Verifying, 100, true, false);
    let front = motion.tick(VisualState::Verifying, 101, true, true).unwrap();
    near(front.yaw_degrees, 0.0);
    let left = motion.tick(VisualState::Photo(Pose::SubjectLeft), 102, true, true).unwrap();
    near(left.yaw_degrees, 28.0);
}

// ------------------------=
// FUNC: delayed_and_regressing_clocks_cannot_jump_or_duplicate_motion
// DESC: Caps a delayed step at one hundred milliseconds and ignores regressing clock samples.
// ------------------=
#[test]
fn delayed_and_regressing_clocks_cannot_jump_or_duplicate_motion() {
    let mut motion = Motion::new();
    motion.tick(VisualState::Verifying, 1000, true, false);
    near(motion.tick(VisualState::Verifying, 10_000, true, false).unwrap().yaw_degrees, 7.5);
    let held = motion.frame();
    assert_eq!(motion.tick(VisualState::Verifying, 9000, true, false), None);
    assert_eq!(motion.tick(VisualState::Verifying, 10_000, true, false), None);
    assert_eq!(motion.frame(), held);
    near(motion.tick(VisualState::Verifying, 10_040, true, false).unwrap().yaw_degrees, 10.5);
}

// ------------------------=
// FUNC: animation_rate_is_bounded_and_full_repaint_reuses_published_frame
// DESC: Limits high-frequency polling while preserving exact cached pixels between admitted animation frames.
// ------------------=
#[test]
fn animation_rate_is_bounded_and_full_repaint_reuses_published_frame() {
    let mut motion = Motion::new();
    let mut published = 0;
    let mut prior_time = None;
    for now in 0..1000 {
        let before = motion.frame();
        match motion.tick(VisualState::Verifying, now, true, false) {
            Some(frame) => {
                if let Some(previous) = prior_time { assert!(now - previous >= FRAME_MS); }
                prior_time = Some(now);
                published += 1;
                assert_eq!(motion.frame(), frame);
            }
            None => assert_eq!(motion.frame(), before),
        }
    }
    assert_eq!(published, 30);
    let before = motion.frame();
    assert_eq!(motion.frame(), before);
    let terminal = motion.tick(VisualState::Failed, 1000, true, false).unwrap();
    assert!(!terminal.scanning && !terminal.complete);
}

// ------------------------=
// FUNC: leaving_the_page_resets_animation_and_reopening_uses_current_state
// DESC: Prevents hidden enrollment pages from retaining or advancing a stale verification pose.
// ------------------=
#[test]
fn leaving_the_page_resets_animation_and_reopening_uses_current_state() {
    let mut motion = Motion::new();
    motion.tick(VisualState::Verifying, 0, true, false);
    motion.tick(VisualState::Verifying, 100, true, false);
    assert_eq!(motion.tick(VisualState::Verifying, 200, false, false), None);
    assert_eq!(motion.frame(), Motion::new().frame());
    assert_eq!(motion.tick(VisualState::Verifying, 9000, false, false), None);
    let reopened = motion.tick(VisualState::Photo(Pose::SubjectRight), 10_000, true, false).unwrap();
    near(reopened.yaw_degrees, -28.0);
    assert_eq!(reopened.area, Area::SubjectRight);
    near(reopened.scan_phase, 0.0);
    motion.reset();
    assert_eq!(motion.frame(), Motion::new().frame());
}
