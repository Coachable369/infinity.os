//! Small, deterministic animation state; no allocations or inference work.

#[derive(Default)]
pub struct ThinkingAnimation {
    pub frame: u64,
    active: bool,
    veil: bool,
    body_dirty: bool,
    lifecycle_dirty: bool,
    generating: bool,
    meter: usize,
}

impl ThinkingAnimation {
    // ------------------------=
    // FUNC: new
    // DESC: Creates an inactive animation without allocation.
    // ------------------=
    pub const fn new() -> Self {
        Self {
            frame: 0,
            active: false,
            veil: false,
            body_dirty: false,
            lifecycle_dirty: false,
            generating: false,
            meter: 0,
        }
    }
    // ------------------------=
    // FUNC: set_veil
    // DESC: Invalidates the complete assistant body on both loading-cover edges, including removal.
    // ------------------=
    pub fn set_veil(&mut self, visible: bool) -> bool {
        let changed = self.veil != visible;
        self.body_dirty |= changed;
        self.lifecycle_dirty |= changed;
        self.veil = visible;
        changed
    }
    // ------------------------=
    // FUNC: take_body_damage
    // DESC: Retains transition damage until the renderer consumes it; visible loading animation also needs the body.
    // ------------------=
    pub fn take_body_damage(&mut self) -> bool {
        core::mem::replace(&mut self.body_dirty, false) || self.veil
    }
    // ------------------------=
    // FUNC: advance
    // DESC: Preserves the thirty-Hertz sampling clock independently of visible repaint activity.
    // ------------------=
    pub fn advance(&mut self, active: bool, now_ns: u64) -> bool {
        let frame = now_ns / 33_333_333;
        let lifecycle_changed = active != self.active;
        let changed = lifecycle_changed || (active && frame != self.frame);
        self.body_dirty |= lifecycle_changed;
        self.lifecycle_dirty |= lifecycle_changed;
        self.active = active;
        self.frame = frame;
        changed
    }
    // ------------------------=
    // FUNC: update_visuals
    // DESC: Repaints actual indicator activity and lifecycle edges while retaining unconsumed body damage.
    // ------------------=
    pub fn update_visuals(&mut self, tick_changed: bool, generating: bool, meter: usize) -> bool {
        let lifecycle_changed = core::mem::replace(&mut self.lifecycle_dirty, false);
        let generation_changed = generating != self.generating;
        let meter_changed = meter != self.meter;
        let glow = generating || meter > 0;
        let previous_glow = self.generating || self.meter > 0;
        self.body_dirty |= generation_changed || glow != previous_glow
            || (tick_changed && glow && self.frame % 3 == 0);
        self.generating = generating;
        self.meter = meter;
        lifecycle_changed || generation_changed || meter_changed
            || (tick_changed && (self.veil || glow))
    }
}

// ------------------------=
// FUNC: grayscale
// DESC: Produces a smooth periodic grayscale highlight with a readable dim floor.
// ------------------=
pub fn grayscale(position: usize, offset: usize, period: usize) -> u8 {
    let period = period.max(2);
    let distance = (position + offset) % period;
    let triangle = distance.min(period - distance);
    (128 + triangle * 127 / (period / 2)) as u8
}

// ------------------------=
// FUNC: repaint_height
// DESC: Includes the readiness orbit below the header while keeping normal speech animation damage bounded.
// ------------------=
pub fn repaint_height(panel_height: u32, scale: usize, preparing: bool) -> u32 {
    if preparing {
        panel_height
    } else {
        panel_height.min((82 * scale) as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // ------------------------=
    // FUNC: readiness_orbit_is_inside_damage
    // DESC: Checks cold-start animation damage includes the body and returns to header-only after admission.
    // ------------------=
    #[test]
    fn readiness_orbit_is_inside_damage() {
        let mut animation = ThinkingAnimation::new();
        assert!(animation.set_veil(true));
        assert!(animation.take_body_damage());
        assert!(animation.set_veil(false));
        assert!(!animation.set_veil(false));
        assert!(animation.take_body_damage());
        assert!(!animation.take_body_damage());
        for scale in [1, 2, 3] {
            let height = 600 * scale as u32;
            assert_eq!(repaint_height(height, scale, true), height);
            assert_eq!(repaint_height(height, scale, false), 82 * scale as u32);
        }
        assert_eq!(repaint_height(20, 1, false), 20);
    }
    // ------------------------=
    // FUNC: animation_lifecycle
    // DESC: Verifies frame throttling, cancellation, restart, and grayscale motion.
    // ------------------=
    #[test]
    fn animation_lifecycle() {
        let mut animation = ThinkingAnimation::default();
        assert!(!animation.advance(false, 0));
        assert!(animation.advance(true, 0));
        assert!(!animation.advance(true, 10_000_000));
        assert!(animation.advance(true, 34_000_000));
        assert!(animation.advance(false, 68_000_000));
        assert!(!animation.advance(false, 99_000_000));
        assert!(animation.advance(true, 99_000_000));
        assert_ne!(grayscale(0, 0, 64), grayscale(0, 32, 64));
        for x in 0..128 {
            assert_eq!(grayscale(x, 0, 64), grayscale(x, 64, 64));
        }
    }
    // ------------------------=
    // FUNC: silent_sampling_keeps_cadence_without_repaint
    // DESC: Keeps every sampling tick and start/stop edge while suppressing one hundred twenty unchanged silent frames.
    // ------------------=
    #[test]
    fn silent_sampling_keeps_cadence_without_repaint() {
        let mut animation = ThinkingAnimation::new();
        let changed = animation.advance(true, 0);
        assert!(changed);
        assert!(animation.update_visuals(changed, false, 0));
        assert!(animation.take_body_damage());
        for tick in 1..=120 {
            let changed = animation.advance(true, tick * 33_333_333);
            assert!(changed);
            assert_eq!(animation.frame, tick);
            assert!(!animation.update_visuals(changed, false, 0));
            assert!(!animation.take_body_damage());
        }
        let changed = animation.advance(false, 121 * 33_333_333);
        assert!(changed);
        assert!(animation.update_visuals(changed, false, 0));
        assert!(animation.take_body_damage());
        assert!(!animation.take_body_damage());
        let changed = animation.advance(false, 122 * 33_333_333);
        assert!(!changed);
        assert!(!animation.update_visuals(changed, false, 0));
    }
    // ------------------------=
    // FUNC: meter_activity_repaints_and_clears_once
    // DESC: Preserves meter onset, sustained glow and decay, then clears the body once when amplitude reaches zero.
    // ------------------=
    #[test]
    fn meter_activity_repaints_and_clears_once() {
        let mut animation = ThinkingAnimation::new();
        let changed = animation.advance(true, 0);
        assert!(animation.update_visuals(changed, false, 0));
        assert!(animation.take_body_damage());
        for tick in 1..=3 {
            let changed = animation.advance(true, tick * 33_333_333);
            assert!(animation.update_visuals(changed, false, 32768));
            assert_eq!(animation.take_body_damage(), tick == 1 || tick == 3);
        }
        for (index, meter) in [16384, 4096, 1, 0].into_iter().enumerate() {
            let tick = index as u64 + 4;
            let changed = animation.advance(true, tick * 33_333_333);
            assert!(animation.update_visuals(changed, false, meter));
            assert_eq!(animation.take_body_damage(), tick == 6 || meter == 0);
        }
        assert!(!animation.take_body_damage());
        for tick in 8..128 {
            let changed = animation.advance(true, tick * 33_333_333);
            assert!(changed);
            assert!(!animation.update_visuals(changed, false, 0));
            assert!(!animation.take_body_damage());
        }
    }
    // ------------------------=
    // FUNC: orbit_and_generation_remain_animated
    // DESC: Keeps loading orbit and generation frames, including generation edges during an otherwise active silent indicator.
    // ------------------=
    #[test]
    fn orbit_and_generation_remain_animated() {
        let mut animation = ThinkingAnimation::new();
        for tick in 0..120 {
            let changed = animation.set_veil(true) | animation.advance(true, tick * 33_333_333);
            assert!(animation.update_visuals(changed, false, 0));
            assert!(animation.take_body_damage());
        }
        let changed = animation.set_veil(false) | animation.advance(true, 120 * 33_333_333);
        assert!(animation.update_visuals(changed, false, 0));
        assert!(animation.take_body_damage());
        assert!(!animation.take_body_damage());
        let changed = animation.advance(true, 120 * 33_333_333);
        assert!(!changed);
        assert!(animation.update_visuals(changed, true, 0));
        assert!(animation.take_body_damage());
        for tick in 121..130 {
            let changed = animation.advance(true, tick * 33_333_333);
            assert!(animation.update_visuals(changed, true, 0));
            assert_eq!(animation.take_body_damage(), tick % 3 == 0);
        }
        let changed = animation.advance(true, 130 * 33_333_333);
        assert!(animation.update_visuals(changed, false, 0));
        assert!(animation.take_body_damage());
        let changed = animation.advance(true, 131 * 33_333_333);
        assert!(!animation.update_visuals(changed, false, 0));
        assert!(!animation.take_body_damage());
    }
    // ------------------------=
    // FUNC: deferred_body_damage_survives_silent_ticks
    // DESC: Retains unpainted lifecycle and meter-clear body damage across silent sampling until the renderer consumes it.
    // ------------------=
    #[test]
    fn deferred_body_damage_survives_silent_ticks() {
        let mut animation = ThinkingAnimation::new();
        let changed = animation.advance(true, 0);
        assert!(animation.update_visuals(changed, false, 0));
        for tick in 1..=120 {
            let changed = animation.advance(true, tick * 33_333_333);
            assert!(!animation.update_visuals(changed, false, 0));
        }
        assert!(animation.take_body_damage());
        assert!(!animation.take_body_damage());
        let changed = animation.advance(true, 121 * 33_333_333);
        assert!(animation.update_visuals(changed, false, 8000));
        assert!(animation.take_body_damage());
        let changed = animation.advance(true, 122 * 33_333_333);
        assert!(animation.update_visuals(changed, false, 0));
        for tick in 123..243 {
            let changed = animation.advance(true, tick * 33_333_333);
            assert!(!animation.update_visuals(changed, false, 0));
        }
        assert!(animation.take_body_damage());
        assert!(!animation.take_body_damage());
    }
}
