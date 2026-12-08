//! Login-only presentation; contains no capture, credentials or authentication authority.
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use super::geometry::Rect;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Stage {
    #[default] Idle, Preparing, Listening, CheckingPhrase, VerifyingVoice, CheckingFace, Verified, Failed,
}
impl Stage {
    // ------------------------=
    // FUNC: decode
    // DESC: Validates the bounded native and Studio presentation-state identifier.
    // ------------------=
    pub fn decode(value: u8) -> Option<Self> {
        Some(match value {0=>Self::Idle,1=>Self::Preparing,2=>Self::Listening,3=>Self::CheckingPhrase,
            4=>Self::VerifyingVoice,5=>Self::CheckingFace,6=>Self::Verified,7=>Self::Failed,_=>return None})
    }
    // ------------------------=
    // FUNC: processing
    // DESC: Separates bounded work activity from actual microphone amplitude.
    // ------------------=
    pub fn processing(self) -> bool { matches!(self,Self::Preparing|Self::CheckingPhrase|Self::VerifyingVoice|Self::CheckingFace) }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Frame {pub stage: Stage, pub level: u16, pub time_ms: u32, pub reduced: bool}
static FRAME: AtomicU64 = AtomicU64::new(0);
static BIOMETRICS: AtomicBool = AtomicBool::new(false);
// ------------------------=
// FUNC: set_biometrics_available
// DESC: Publishes configuration availability independently from measured audio.
// ------------------=
pub fn set_biometrics_available(available:bool){BIOMETRICS.store(available,Ordering::Relaxed);}
// ------------------------=
// FUNC: biometrics_available
// DESC: Reads display-only enrollment availability without granting authentication authority.
// ------------------=
pub fn biometrics_available()->bool{BIOMETRICS.load(Ordering::Relaxed)}
impl Frame {
    // ------------------------=
    // FUNC: from_peak
    // DESC: Builds deterministic preview feedback from amplitude without retaining PCM or impersonating a login session.
    // ------------------=
    pub fn from_peak(stage: Stage, peak: u16, time_ms: u32, reduced: bool) -> Self {
        Self {stage,level:if stage==Stage::Listening {(u32::from(peak.saturating_sub(160))*1000/2400).min(1000)as u16}else{0},time_ms,reduced}
    }
    // ------------------------=
    // FUNC: advance
    // DESC: Reuses the login ribbon envelope and immediately clears revoked, stale or non-listening input.
    // ------------------=
    pub fn advance(self, feedback: Option<(Stage,u16)>, time_ms: u32, reduced: bool) -> Self {
        let (stage,peak)=feedback.unwrap_or((Stage::Idle,0));
        let previous = if self.stage == Stage::Listening { self.level } else { 0 };
        let level = if stage == Stage::Listening {
            let envelope = super::login_waves::advance(super::login_waves::Frame {
                time_ms: self.time_ms, level: previous,
            }, time_ms, Some(peak), false).level;
            // Complete the release when integer rounding would leave a permanent residual.
            if peak <= 160 && envelope == previous && time_ms != self.time_ms {
                previous.saturating_sub(1)
            } else {
                envelope
            }
        } else { 0 };
        Self {stage,level,time_ms,reduced}
    }
    // ------------------------=
    // FUNC: phase
    // DESC: Suppresses decorative movement under reduced motion while retaining live measured-level feedback.
    // ------------------=
    pub fn phase(self) -> usize {if self.reduced || self.stage==Stage::Listening && self.level==0 {0}
        else if self.stage==Stage::Listening {(self.time_ms/35%32)as usize}else{(self.time_ms/100%8)as usize}}
    // ------------------------=
    // FUNC: visual_key
    // DESC: Avoids repaints for idle, settled or unchanged reduced-motion feedback.
    // ------------------=
    pub fn visual_key(self) -> (Stage,u16,usize) {(self.stage,self.level,
        if self.stage==Stage::Listening || self.stage.processing() {self.phase()}else{0})}
}

// ------------------------=
// FUNC: current
// DESC: Reads one coherent login-only presentation for full and partial native paints.
// ------------------=
pub fn current() -> Frame {
    let value=FRAME.load(Ordering::Relaxed);
    Frame {time_ms:value as u32,level:((value>>32)&65535)as u16,
        stage:Stage::decode(((value>>48)&255)as u8).unwrap_or(Stage::Idle),reduced:value>>56!=0}
}
// ------------------------=
// FUNC: publish
// DESC: Publishes bounded display values without microphone or identity authority.
// ------------------=
pub fn publish(frame: Frame) {FRAME.store(u64::from(frame.time_ms)|(u64::from(frame.level.min(1000))<<32)
    |((frame.stage as u64)<<48)|(u64::from(frame.reduced)<<56),Ordering::Relaxed);}

// ------------------------=
// FUNC: indicator
// DESC: Centers the biometric glyph inside the Studio-authored surface and its focus ring.
// ------------------=
pub fn indicator(rect: Rect) -> Rect {
    Rect { x: rect.x + (rect.width / 4) as i32, y: rect.y + (rect.height / 4) as i32,
        width: rect.width / 2, height: rect.height / 2 }
}
