//! Login animation clock and independent microphone control envelope.
use core::sync::atomic::{AtomicU64, Ordering};

static PRESENTATION: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Frame { pub time_ms: u32, pub level: u16 }

// ------------------------=
// FUNC: current
// DESC: Reads one coherent presentation shared by full and damage-only login paints.
// ------------------=
pub fn current() -> Frame {
    let value = PRESENTATION.load(Ordering::Relaxed);
    Frame { time_ms: value as u32, level: (value >> 32) as u16 }
}

// ------------------------=
// FUNC: publish
// DESC: Publishes a bounded frame without exposing microphone samples to the painter.
// ------------------=
pub fn publish(frame: Frame) {
    PRESENTATION.store(u64::from(frame.time_ms) | (u64::from(frame.level.min(1000)) << 32), Ordering::Relaxed);
}

// ------------------------=
// FUNC: advance
// DESC: Smooths authorized peaks with fast attack and slow release while denial and reduced motion clear energy immediately.
// ------------------=
pub fn advance(previous: Frame, now_ms: u32, peak: Option<u16>, reduced: bool) -> Frame {
    if reduced { return Frame::default(); }
    let dt = now_ms.wrapping_sub(previous.time_ms).min(80);
    let level = match peak {
        None => 0,
        Some(peak) => {
            let target = (u32::from(peak.saturating_sub(160)) * 1000 / 2400).min(1000) as i32;
            let old = i32::from(previous.level.min(1000));
            let tau = if target > old { 12 } else { 180 };
            (old + (target - old) * dt as i32 / (tau + dt as i32)).clamp(0, 1000) as u16
        }
    };
    Frame { time_ms: now_ms, level }
}

#[cfg(test)]
mod tests {
    use super::*;
    // ------------------------=
    // FUNC: envelope_permission_and_motion
    // DESC: Exercises attack, release, silence, denial, clock wrap and reduced-motion state transitions.
    // ------------------=
    #[test]
    fn envelope_permission_and_motion() {
        let mut f = Frame::default();
        for t in (16..=160).step_by(16) { f = advance(f, t, Some(8000), false); }
        assert!(f.level > 950);
        let decay = advance(f, 176, Some(0), false);
        assert!(decay.level < f.level && decay.level > 850);
        assert_eq!(advance(decay, 192, None, false).level, 0);
        assert_eq!(advance(decay, 192, Some(8000), true), Frame::default());
        assert_eq!(advance(Frame::default(), 10, Some(100), false).level, 0);
        let wrapped = advance(Frame {time_ms: u32::MAX - 5, level: 0}, 10, Some(8000), false);
        assert!(wrapped.level > 500 && wrapped.level < 650);
        let speech = advance(Frame::default(), 16, Some(1600), false);
        assert!(speech.level >= 340);
        assert!(advance(speech, 32, Some(1600), false).level >= 480);
    }
}
