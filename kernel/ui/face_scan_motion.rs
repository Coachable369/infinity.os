//! Presentation-only facial enrollment motion. No camera, identity or enrollment authority.

pub const TRANSITION_MS: u64 = 600;
pub const REVOLUTION_MS: u64 = 4_800;
pub const SCAN_MS: u64 = 2_400;
pub const FRAME_MS: u64 = 34;
pub const MAX_STEP_MS: u64 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose { Front, SubjectLeft, SubjectRight }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisualState {
    Idle, Preparing, Photo(Pose), Retry(Pose), Unavailable(Pose), Review,
    Verifying, Saving, Complete, Failed, Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area { None, Front, SubjectLeft, SubjectRight, Full }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub yaw_degrees: f32,
    pub yaw_sin: f32,
    pub yaw_cos: f32,
    pub scan_phase: f32,
    pub area: Area,
    /// Illumination strength; scanning=false always suppresses the moving band.
    pub intensity: u8,
    pub scanning: bool,
    pub complete: bool,
}

impl Pose {
    // ------------------------=
    // FUNC: yaw
    // DESC: Matches subject-left to a nose pointing screen-right in the native projection.
    // ------------------=
    pub const fn yaw(self) -> f32 {
        match self { Self::Front => 0.0, Self::SubjectLeft => 28.0, Self::SubjectRight => -28.0 }
    }

    // ------------------------=
    // FUNC: area
    // DESC: Identifies the requested facial region without interpreting camera pixels.
    // ------------------=
    pub const fn area(self) -> Area {
        match self { Self::Front => Area::Front, Self::SubjectLeft => Area::SubjectLeft,
            Self::SubjectRight => Area::SubjectRight }
    }
}

impl VisualState {
    // ------------------------=
    // FUNC: preview
    // DESC: Decodes bounded Studio presentation stages without creating enrollment reports or proofs.
    // ------------------=
    pub const fn preview(index: u8) -> Option<Self> {
        match index { 0 => Some(Self::Photo(Pose::Front)),
            1 => Some(Self::Photo(Pose::SubjectLeft)), 2 => Some(Self::Photo(Pose::SubjectRight)),
            3 => Some(Self::Verifying), 4 => Some(Self::Complete), _ => None }
    }

    // ------------------------=
    // FUNC: target_yaw
    // DESC: Keeps paused and rejected photos at their requested angle and other resting stages neutral.
    // ------------------=
    const fn target_yaw(self) -> f32 {
        match self { Self::Photo(pose) | Self::Retry(pose) | Self::Unavailable(pose) => pose.yaw(),
            _ => 0.0 }
    }

    // ------------------------=
    // FUNC: scanning
    // DESC: Limits scan illumination to actual requested capture and verification presentation.
    // ------------------=
    const fn scanning(self) -> bool { matches!(self, Self::Photo(_) | Self::Verifying) }

    // ------------------------=
    // FUNC: area
    // DESC: Preserves the requested cheek through retries while verification covers the whole face.
    // ------------------=
    const fn area(self) -> Area {
        match self { Self::Photo(pose) | Self::Retry(pose) | Self::Unavailable(pose) => pose.area(),
            Self::Verifying => Area::Full, _ => Area::None }
    }

    // ------------------------=
    // FUNC: intensity
    // DESC: Subdues unavailable and rejected poses without suggesting a successful acquisition.
    // ------------------=
    const fn intensity(self) -> u8 {
        match self { Self::Photo(_) | Self::Verifying => 255,
            Self::Retry(_) | Self::Unavailable(_) => 64, Self::Complete => 192,
            Self::Failed => 48, Self::Cancelled => 0, _ => 128 }
    }
}

impl Frame {
    // ------------------------=
    // FUNC: at
    // DESC: Evaluates a settled pose or verification keyframe identically in native and Studio renderers.
    // ------------------=
    pub fn at(state: VisualState, elapsed_ms: u64, reduced: bool) -> Self {
        let yaw = if state == VisualState::Verifying && !reduced {
            (elapsed_ms % REVOLUTION_MS) as f32 * 360.0 / REVOLUTION_MS as f32
        } else { state.target_yaw() };
        Self::build(state, yaw, elapsed_ms % SCAN_MS, reduced)
    }

    // ------------------------=
    // FUNC: build
    // DESC: Produces a rigid normalized yaw and bounded scan phase without allocation or platform math.
    // ------------------=
    fn build(state: VisualState, yaw: f32, scan_ms: u64, reduced: bool) -> Self {
        let (yaw_sin, yaw_cos) = rotation(yaw);
        Self { yaw_degrees: yaw, yaw_sin, yaw_cos,
            scan_phase: if reduced || !state.scanning() { 0.5 } else { scan_ms as f32 / SCAN_MS as f32 },
            area: state.area(), intensity: state.intensity(), scanning: state.scanning(),
            complete: state == VisualState::Complete }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Motion {
    visible: bool,
    state: VisualState,
    reduced: bool,
    last_tick: u64,
    last_paint: u64,
    yaw: f32,
    transition_from: f32,
    transition_delta: f32,
    transition_ms: u64,
    scan_ms: u64,
    frame: Frame,
}

impl Motion {
    // ------------------------=
    // FUNC: new
    // DESC: Creates a quiet neutral controller with no hidden animation clock.
    // ------------------=
    pub const fn new() -> Self {
        Self { visible: false, state: VisualState::Idle, reduced: true, last_tick: 0, last_paint: 0,
            yaw: 0.0, transition_from: 0.0, transition_delta: 0.0,
            transition_ms: TRANSITION_MS, scan_ms: 0,
            frame: Frame { yaw_degrees: 0.0, yaw_sin: 0.0, yaw_cos: 1.0, scan_phase: 0.5,
                area: Area::None, intensity: 128, scanning: false, complete: false } }
    }

    // ------------------------=
    // FUNC: frame
    // DESC: Reuses the last published pose during a full repaint without advancing decorative time.
    // ------------------=
    pub const fn frame(&self) -> Frame { self.frame }

    // ------------------------=
    // FUNC: reset
    // DESC: Clears hidden-page animation so reopening never resumes an obsolete capture or spin.
    // ------------------=
    pub fn reset(&mut self) { *self = Self::new(); }

    // ------------------------=
    // FUNC: tick
    // DESC: Advances capped monotonic motion and publishes at most thirty animation frames per second.
    // ------------------=
    pub fn tick(&mut self, state: VisualState, now_ms: u64, visible: bool, reduced: bool) -> Option<Frame> {
        if !visible { self.reset(); return None; }
        if !self.visible {
            self.visible = true;
            self.state = state;
            self.reduced = reduced;
            self.last_tick = now_ms;
            self.last_paint = now_ms;
            self.yaw = state.target_yaw();
            self.frame = Frame::at(state, 0, reduced);
            return Some(self.frame);
        }

        let elapsed = now_ms.saturating_sub(self.last_tick).min(MAX_STEP_MS);
        // Regressing clocks cannot earn the same elapsed time again on recovery.
        self.last_tick = self.last_tick.max(now_ms);
        self.advance(elapsed);
        let changed = self.state != state || self.reduced != reduced;
        if changed {
            let old_target = self.state.target_yaw();
            let was_verifying = self.state == VisualState::Verifying;
            let was_reduced = self.reduced;
            self.state = state;
            self.reduced = reduced;
            if reduced {
                self.yaw = state.target_yaw();
                self.transition_ms = TRANSITION_MS;
            } else if state == VisualState::Verifying {
                self.yaw = positive_degrees(self.yaw);
                self.transition_ms = TRANSITION_MS;
            } else if was_verifying || was_reduced || old_target != state.target_yaw() {
                self.transition_from = self.yaw;
                self.transition_delta = shortest_delta(self.yaw, state.target_yaw());
                self.transition_ms = if self.transition_delta == 0.0 { TRANSITION_MS } else { 0 };
            }
        }
        let next = Frame::build(self.state, self.yaw, self.scan_ms, self.reduced);
        if changed || now_ms.saturating_sub(self.last_paint) >= FRAME_MS && next != self.frame {
            self.last_paint = self.last_paint.max(now_ms);
            self.frame = next;
            Some(next)
        } else { None }
    }

    // ------------------------=
    // FUNC: advance
    // DESC: Integrates the visible pose independently of repaint frequency and bounds post-stall movement.
    // ------------------=
    fn advance(&mut self, elapsed: u64) {
        if self.reduced { return; }
        if self.state == VisualState::Verifying {
            self.yaw = positive_degrees(self.yaw + elapsed as f32 * 360.0 / REVOLUTION_MS as f32);
        } else if self.transition_ms < TRANSITION_MS {
            self.transition_ms = self.transition_ms.saturating_add(elapsed).min(TRANSITION_MS);
            let t = self.transition_ms as f32 / TRANSITION_MS as f32;
            let eased = t * t * (3.0 - 2.0 * t);
            self.yaw = if self.transition_ms == TRANSITION_MS { self.state.target_yaw() }
                else { self.transition_from + self.transition_delta * eased };
        }
        if self.state.scanning() { self.scan_ms = (self.scan_ms + elapsed) % SCAN_MS; }
    }
}

// ------------------------=
// FUNC: positive_degrees
// DESC: Wraps the internally bounded yaw without a platform floating-point remainder dependency.
// ------------------=
fn positive_degrees(mut degrees: f32) -> f32 {
    while degrees < 0.0 { degrees += 360.0; }
    while degrees >= 360.0 { degrees -= 360.0; }
    degrees
}

// ------------------------=
// FUNC: shortest_delta
// DESC: Chooses the nearest equivalent target across the full-turn seam.
// ------------------=
fn shortest_delta(from: f32, to: f32) -> f32 {
    let delta = positive_degrees(to - from);
    if delta > 180.0 { delta - 360.0 } else { delta }
}

// ------------------------=
// FUNC: sine
// DESC: Evaluates a bounded rational sine for one turn without runtime-library trigonometry.
// ------------------=
fn sine(degrees: f32) -> f32 {
    let degrees = positive_degrees(degrees);
    let x = if degrees < 180.0 { degrees / 180.0 } else { (360.0 - degrees) / 180.0 };
    let product = x * (1.0 - x);
    let value = 16.0 * product / (5.0 - 4.0 * product);
    if degrees < 180.0 { value } else { -value }
}

// ------------------------=
// FUNC: rotation
// DESC: Normalizes the approximate sine pair so the renderer preserves rigid facial proportions.
// ------------------=
fn rotation(degrees: f32) -> (f32, f32) {
    let sine = sine(degrees);
    let cosine = self::sine(degrees + 90.0);
    let square = sine * sine + cosine * cosine;
    let mut inverse = 1.0;
    for _ in 0..3 { inverse *= 0.5 * (3.0 - square * inverse * inverse); }
    (sine * inverse, cosine * inverse)
}
