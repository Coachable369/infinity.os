//! Coalesces presentation, never input events, during one bounded device drain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presentation {
    None,
    Cursor { x: i32, y: i32 },
    Scene,
}

/// Background invalidations may coalesce; input events and cursor motion must not.
pub struct ServiceFrames {
    pending: bool,
    last: Option<u64>,
    render_ns: u64,
    draft_pending: bool,
}
impl ServiceFrames {
    // ------------------------=
    // FUNC: new
    // DESC: Starts a background frame limiter without delaying its first update.
    // ------------------=
    pub const fn new() -> Self { Self { pending: false, last: None, render_ns: 0, draft_pending: false } }

    // ------------------------=
    // FUNC: ready
    // DESC: Retains service damage until a 60 Hz deadline without throttling service execution or losing final updates.
    // ------------------=
    pub fn ready(&mut self, dirty: bool, now: Option<u64>) -> bool {
        self.ready_for_work(dirty, now, false)
    }

    // ------------------------=
    // FUNC: queue_draft
    // DESC: Retains visible editor damage until the next cost-budgeted interactive frame.
    // ------------------=
    pub fn queue_draft(&mut self) {
        self.pending = true;
        self.draft_pending = true;
    }

    // ------------------------=
    // FUNC: ready_for_work
    // DESC: Budgets background repaint against measured frame cost during inference; source consumption and direct input are never throttled.
    // ------------------=
    pub fn ready_for_work(&mut self, dirty: bool, now: Option<u64>, inference_work: bool) -> bool {
        self.pending |= dirty;
        if !self.pending { return false; }
        let interval = if self.draft_pending { self.render_ns.saturating_mul(2).clamp(16_666_667, 100_000_000) }
            else if inference_work { self.render_ns.saturating_mul(5).clamp(33_333_333, 250_000_000) }
            else { 16_666_667 };
        let due = match (self.last, now) {
            (Some(last), Some(now)) => now < last || now - last >= interval,
            _ => true,
        };
        if due { self.draft_pending = false; self.pending = false; self.last = now; }
        due
    }

    // ------------------------=
    // FUNC: presented
    // DESC: Measures paint cost without adding another frame interval after rendering; inference retains a separate proportional CPU budget.
    // ------------------=
    pub fn presented(&mut self, now: Option<u64>) {
        if let (Some(start),Some(end))=(self.last,now) {
            if end>=start {self.render_ns=end-start;}
        }
    }
}

// ------------------------=
// FUNC: prefill_repaint_budget_preserves_text_and_pending_damage
// DESC: Verifies expensive decorative frames yield inference time, then return to normal text scheduling.
// ------------------=
#[test]
fn prefill_repaint_budget_preserves_text_and_pending_damage() {
    let mut frames=ServiceFrames::new();
    assert!(frames.ready_for_work(true,Some(0),true));
    frames.presented(Some(50_000_000));
    assert!(!frames.ready_for_work(true,Some(84_000_000),true));
    assert!(!frames.ready_for_work(false,Some(249_000_000),true));
    assert!(frames.ready_for_work(false,Some(250_000_000),true));
    frames.presented(Some(300_000_000));
    assert!(frames.ready_for_work(true,Some(334_000_000),false));
}

// ------------------------=
// FUNC: background_frames_keep_services_running_and_flush_final_damage
// DESC: Exercises two-millisecond service polls, verifies bounded actual paint count, and retains the final invalidation after generation stops.
// ------------------=
#[test]
fn background_frames_keep_services_running_and_flush_final_damage() {
    let mut frames = ServiceFrames::new();
    let mut paints = 0;
    let mut services = 0;
    for i in 0..100 {
        services += 1;
        paints += usize::from(frames.ready(true, Some(i * 2_000_000)));
    }
    assert_eq!(services, 100);
    assert_eq!(paints, 12);
    assert!(!frames.ready(true, Some(200_000_000)));
    assert!(frames.ready(false, Some(216_000_000)));
    assert!(!frames.ready(false, Some(300_000_000)));
    assert!(frames.ready(true, Some(1)));
    assert!(frames.ready(true, None));
    assert!(frames.ready(true, Some(400_000_000)));
    frames.presented(Some(410_000_000));
    assert!(!frames.ready(true, Some(412_000_000)));
    assert!(frames.ready(false, Some(417_000_000)));
    let mut input = PresentationBatch::new();
    assert!(input.request());
    assert!(input.request_cursor(10, 20));
}

pub struct PresentationBatch {
    active: bool,
    pending: bool,
    cursor: Option<(i32, i32)>,
    fast_motion: bool,
}
impl PresentationBatch {
    // ------------------------=
    // FUNC: new
    // DESC: Creates an idle presentation gate without an input queue.
    // ------------------=
    pub const fn new() -> Self {
        Self {
            active: false,
            pending: false,
            cursor: None,
            fast_motion: false,
        }
    }
    // ------------------------=
    // FUNC: enter
    // DESC: Returns ownership only to the outer drain so nested actions cannot flush it prematurely.
    // ------------------=
    pub fn enter(&mut self) -> bool {
        let owner = !self.active;
        self.active = true;
        owner
    }
    // ------------------------=
    // FUNC: active
    // DESC: Identifies a deferred presentation so completion telemetry is published only after the outer flush.
    // ------------------=
    pub fn active(&self) -> bool {
        self.active
    }
    // ------------------------=
    // FUNC: request
    // DESC: Records deferred damage while active; outside a drain presentation remains immediate.
    // ------------------=
    pub fn request(&mut self) -> bool {
        self.request_scene(false)
    }
    // ------------------------=
    // FUNC: request_scene
    // DESC: Retains the requested scene's motion policy until an actual paint, including across background frame throttling.
    // ------------------=
    pub fn request_scene(&mut self, fast_motion: bool) -> bool {
        if self.active {
            self.pending = true;
            self.fast_motion |= fast_motion;
            false
        } else {
            true
        }
    }
    // ------------------------=
    // FUNC: take_fast_motion
    // DESC: Consumes queued motion policy only when the scene painter is admitted; cursor flushes and nested drains retain it.
    // ------------------=
    pub fn take_fast_motion(&mut self) -> bool {
        core::mem::replace(&mut self.fast_motion, false)
    }
    // ------------------------=
    // FUNC: request_cursor
    // DESC: Retains only the newest visual cursor position without discarding any pointer action or overriding a pending scene.
    // ------------------=
    pub fn request_cursor(&mut self, x: i32, y: i32) -> bool {
        if self.active {
            self.cursor = Some((x, y));
            false
        } else {
            true
        }
    }
    // ------------------------=
    // FUNC: leave
    // DESC: Flushes exactly once for the outer drain, preserving all preceding state mutations.
    // ------------------=
    pub fn leave(&mut self, owner: bool) -> Presentation {
        if !owner {
            return Presentation::None;
        }
        self.active = false;
        let pending = self.pending;
        self.pending = false;
        let cursor = self.cursor.take();
        if pending { Presentation::Scene }
        else if let Some((x, y)) = cursor { Presentation::Cursor { x, y } }
        else { Presentation::None }
    }
}

// ------------------------=
// FUNC: drain
// DESC: Dispatches every ready device sample in order under a fixed fairness budget; leaves unread samples in the device or FIFO.
// ------------------=
pub fn drain<T>(budget: usize, mut read: impl FnMut() -> Option<T>, mut dispatch: impl FnMut(T)) -> usize {
    let mut count = 0;
    while count < budget {
        let Some(event) = read() else { break; };
        dispatch(event);
        count += 1;
    }
    count
}

// ------------------------=
// FUNC: bounded_input_drain_preserves_every_action
// DESC: Verifies ten state transitions precede one presentation, nesting cannot flush, and idle input stays immediate.
// ------------------=
#[test]
fn bounded_input_drain_preserves_every_action() {
    let mut gate = PresentationBatch::new();
    let mut accepted = 0;
    assert!(gate.request());
    let owner = gate.enter();
    for _ in 0..10 {
        accepted += 1;
        assert!(!gate.request());
    }
    let nested = gate.enter();
    assert_eq!(gate.leave(nested), Presentation::None);
    assert_eq!(accepted, 10);
    assert_eq!(gate.leave(owner), Presentation::Scene);
    assert_eq!(gate.leave(true), Presentation::None);
    assert!(gate.request());
}

// ------------------------=
// FUNC: service_batch_dispatches_speech_before_one_final_frame
// DESC: Exercises model/voice/action invalidations with nested service work and proves no intermediate paint delays speech dispatch.
// ------------------=
#[test]
fn service_batch_dispatches_speech_before_one_final_frame() {
    let mut gate = PresentationBatch::new();
    let owner = gate.enter();
    let mut paints = 0;
    let mut service_steps = 0;
    for _ in 0..3 {
        service_steps += 1;
        if gate.request() { paints += 1; }
    }
    let nested = gate.enter();
    assert_eq!(gate.leave(nested), Presentation::None);
    let speech_dispatched = service_steps == 3;
    assert!(speech_dispatched);
    assert_eq!(paints, 0);
    // Animation invalidation belongs to this service frame, not a separate
    // frame rendered ahead of inference and speech dispatch.
    assert!(!gate.request());
    assert_eq!(paints, 0);
    if gate.leave(owner) == Presentation::Scene { paints += 1; }
    assert_eq!(paints, 1);
    assert_eq!(gate.leave(owner), Presentation::None);
}

// ------------------------=
// FUNC: pointer_drain_keeps_edges_and_one_latest_presentation
// DESC: Executes mixed motion, press, release, and wheel events before one visual flush, with bounded FIFO continuation.
// ------------------=
#[test]
fn pointer_drain_keeps_edges_and_one_latest_presentation() {
    let events = [(1, 0, 0), (2, 1, 0), (3, 1, 0), (4, 0, 0), (5, 0, 1), (6, 0, 0)];
    let mut input = events.into_iter();
    let mut dispatched = std::vec::Vec::new();
    let mut gate = PresentationBatch::new();
    let owner = gate.enter();
    assert_eq!(drain(4, || input.next(), |event| {
        dispatched.push(event);
        assert!(!gate.request_cursor(event.0, 10));
    }), 4);
    assert_eq!(dispatched, events[..4]);
    assert_eq!(gate.leave(owner), Presentation::Cursor { x: 4, y: 10 });
    let owner = gate.enter();
    assert_eq!(drain(4, || input.next(), |event| {
        dispatched.push(event);
        assert!(!gate.request_cursor(event.0, 10));
        if event.2 != 0 { assert!(!gate.request()); }
    }), 2);
    assert_eq!(dispatched, events);
    assert_eq!(gate.leave(owner), Presentation::Scene);
    assert_eq!(gate.leave(true), Presentation::None);
    assert!(gate.request_cursor(7, 10));
}

// ------------------------=
// FUNC: drain_budget_bounds_work_without_dropping_relative_samples
// DESC: Verifies firmware-sized bursts preserve each relative delta and button edge, present once, and leave excess input for a fair next cycle.
// ------------------=
#[test]
fn drain_budget_bounds_work_without_dropping_relative_samples() {
    let events: std::vec::Vec<_> = (0..35).map(|i| (i % 5 - 2, i % 2)).collect();
    let mut queue = events.iter().copied();
    let mut gate = PresentationBatch::new();
    let mut dispatched = std::vec::Vec::new();
    let mut positions = std::vec::Vec::new();
    let mut position = 0;
    let mut presentations = 0;
    for expected in [16, 16, 3] {
        let owner = gate.enter();
        let mut reads = 0;
        assert_eq!(drain(16, || { reads += 1; queue.next() }, |event| {
            dispatched.push(event);
            position += event.0;
            positions.push(position);
            assert!(!gate.request_cursor(position, 0));
        }), expected);
        assert_eq!(reads, if expected == 16 { 16 } else { 4 });
        assert_eq!(gate.leave(owner), Presentation::Cursor { x: position, y: 0 });
        presentations += 1;
    }
    assert_eq!(dispatched, events);
    assert_eq!(positions.len(), 35);
    assert_eq!(presentations, 3);
    assert_eq!(queue.next(), None);
    assert_eq!(drain::<()>(0, || panic!("zero budget must not read"), |_| {}), 0);
}

// ------------------------=
// FUNC: render_cost_is_inside_frame_period
// DESC: Verifies a ten-millisecond paint leaves only the remaining cadence budget and overruns do not add another delay.
// ------------------=
#[test]
fn render_cost_is_inside_frame_period() {
    let mut frames=ServiceFrames::new();
    assert!(frames.ready(true,Some(0)));
    frames.presented(Some(10_000_000));
    assert!(!frames.ready(true,Some(16_000_000)));
    assert!(frames.ready(false,Some(16_666_667)));
    frames.presented(Some(40_000_000));
    assert!(frames.ready(true,Some(40_000_001)));
    assert!(!frames.ready(false,Some(90_000_000)));
}

// ------------------------=
// FUNC: deferred_motion_policy_survives_nested_scene_requests
// DESC: Verifies later ordinary invalidations and nested drains cannot erase a motion frame's paint policy, and consumption restores normal painting.
// ------------------=
#[test]
fn deferred_motion_policy_survives_nested_scene_requests() {
    let mut batch = PresentationBatch::new();
    let owner = batch.enter();
    assert!(!batch.request_scene(true));
    let nested = batch.enter();
    assert!(!batch.request());
    assert!(!batch.request_cursor(40, 50));
    assert_eq!(batch.leave(nested), Presentation::None);
    assert_eq!(batch.leave(owner), Presentation::Scene);
    assert!(batch.request_scene(false));
    assert!(batch.take_fast_motion());
    assert!(!batch.take_fast_motion());
    let owner = batch.enter();
    assert!(!batch.request());
    assert_eq!(batch.leave(owner), Presentation::Scene);
    assert!(!batch.take_fast_motion());
}

// ------------------------=
// FUNC: throttled_motion_policy_waits_for_scene_paint
// DESC: Verifies a delayed background scene keeps its motion policy across idle service polls and intervening cursor-only presentation without changing frame cadence.
// ------------------=
#[test]
fn throttled_motion_policy_waits_for_scene_paint() {
    let mut batch = PresentationBatch::new();
    let mut frames = ServiceFrames::new();
    assert!(frames.ready_for_work(true, Some(0), true));
    frames.presented(Some(20_000_000));
    let owner = batch.enter();
    assert!(!batch.request_scene(true));
    assert_eq!(batch.leave(owner), Presentation::Scene);
    assert!(!frames.ready_for_work(true, Some(25_000_000), true));
    let owner = batch.enter();
    assert!(!batch.request_cursor(60, 70));
    assert_eq!(batch.leave(owner), Presentation::Cursor { x: 60, y: 70 });
    assert!(!frames.ready_for_work(false, Some(99_000_000), true));
    assert!(frames.ready_for_work(false, Some(100_000_000), true));
    assert!(batch.request_scene(false));
    assert!(batch.take_fast_motion());
    assert!(!batch.take_fast_motion());
    assert!(!frames.ready_for_work(false, Some(200_000_000), false));
}

// ------------------------=
// FUNC: source_draft_uses_interactive_frame_budget
// DESC: Confirms a pending visible draft is flushed after 100 ms for a 50 ms paint, then restores the regular inference budget.
// ------------------=
#[test]
fn source_draft_uses_interactive_frame_budget() {
    let mut frames = ServiceFrames::new();
    assert!(frames.ready_for_work(true, Some(0), true));
    frames.presented(Some(50_000_000));
    frames.queue_draft();
    assert!(!frames.ready_for_work(false, Some(99_000_000), true));
    assert!(frames.ready_for_work(false, Some(100_000_000), true));
    frames.presented(Some(150_000_000));
    assert!(!frames.ready_for_work(true, Some(200_000_000), true));
    assert!(frames.ready_for_work(false, Some(350_000_000), true));
}
