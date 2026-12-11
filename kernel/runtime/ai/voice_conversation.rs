//! Explicitly enabled local conversation. All transitions run on the desktop owner;
//! decoding runs on a bounded AP and uses the existing local AI service.
use super::wake_word;
use super::{
    chat::{ChatRole, GenerationState},
    voice_input, voice_output,
    voice_pcm::Resampler,
    voice_vad::{Utterance, VadState},
};
use crate::runtime::{
    capability::CapabilityType,
    execution::SecurityIdentity,
    identity::{SessionState, WakeWord, SpokenPhrase},
};
#[path = "../../ui/voice_indicator.rs"]
pub mod indicator;
#[path = "speech_chunk.rs"]
mod speech_chunk;
#[path = "voice_timing.rs"]
pub mod timing;
#[path = "voice_echo.rs"]
mod voice_echo;
#[path = "voice_noise_floor.rs"]
mod voice_noise_floor;
#[path = "voice_duplex.rs"]
mod duplex;
use timing::Milestone;
#[cfg(not(test))]
#[path = "voice_trace.rs"]
mod voice_trace;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Off,
    Starting,
    Listening,
    Recognizing,
    Submitting,
    Thinking,
    Speaking,
    Stopping,
    Failed,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Phase { Off, Preparing, Calibrating, Listening, Capturing, RecognitionQueued, Recognizing, Submitting, Generating, SpeechQueued, Synthesizing, PlaybackReady, Speaking, Stopping, Failed }
static mut LAST_PHASE: Option<Phase> = None;
// ------------------------=
// FUNC: phase
// DESC: Reports the actual active capture, recognizer, generation or output phase independently of the reply controller's coarse state.
// ------------------=
pub fn phase() -> Phase { unsafe {
    if duplex::pending() || STATE==State::Recognizing {
        return if voice_input::status().state==voice_input::InputState::Queued {Phase::RecognitionQueued}else{Phase::Recognizing};
    }
    match STATE {
        State::Off=>Phase::Off,State::Starting=>Phase::Preparing,State::Failed=>Phase::Failed,State::Stopping=>Phase::Stopping,
        State::Listening=>if calibrating(){Phase::Calibrating}else if matches!((&*(&raw const UTTERANCE)).state(),VadState::Speech|VadState::Complete){Phase::Capturing}else{Phase::Listening},
        State::Recognizing=>Phase::Recognizing,State::Submitting=>Phase::Submitting,
        State::Thinking|State::Speaking if voice_output::playback_active(OWNER)=>Phase::Speaking,
        State::Thinking|State::Speaking=>match voice_output::status().state {
            voice_output::OutputState::Queued=>Phase::SpeechQueued,
            voice_output::OutputState::Synthesizing=>Phase::Synthesizing,
            voice_output::OutputState::Ready|voice_output::OutputState::Buffered=>Phase::PlaybackReady,
            voice_output::OutputState::Speaking=>Phase::Speaking,
            _=>Phase::Generating,
        },
    }
}}
// ------------------------=
// FUNC: phase_label
// DESC: Supplies the shared existing widget header with a concise label for each measured pipeline phase.
// ------------------=
pub fn phase_label(value:Phase)->&'static [u8] {match value {
    Phase::Off=>b"Voice off",Phase::Preparing=>b"Preparing",Phase::Calibrating=>b"Calibrating mic",
    Phase::Listening=>b"Listening",Phase::Capturing=>b"Hearing you",Phase::RecognitionQueued=>b"Queued for recognition",
    Phase::Recognizing=>b"Recognizing",Phase::Submitting=>b"Submitting",Phase::Generating=>b"Generating",
    Phase::SpeechQueued=>b"Speech queued",Phase::Synthesizing=>b"Creating speech",Phase::PlaybackReady=>b"Buffering audio",
    Phase::Speaking=>b"Speaking",Phase::Stopping=>b"Stopping",Phase::Failed=>b"Unavailable",
}}
// ------------------------=
// FUNC: record_phase
// DESC: Logs each phase transition once without transcript content or repeated per-frame records.
// ------------------=
unsafe fn record_phase() {
    let current=phase();
    if LAST_PHASE!=Some(current) {LAST_PHASE=Some(current);trace(phase_label(current));}
}
static mut STATE: State = State::Off;
static mut OWNER: SecurityIdentity = SecurityIdentity([0; 16]);
static mut LOGIN_RESET_PENDING: bool = false;
#[cfg(all(feature="native-face",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
static mut LOGIN_USER:Option<[u8;16]>=None;
#[cfg(all(feature="native-face",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
static mut LOGIN_RETRY_AT:u64=0;
#[cfg(all(feature="native-face",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
const LOGIN_OWNER:SecurityIdentity=SecurityIdentity(*b"FACEWAKE\0\0\0\0\0\0\0\0");

// ------------------------=
// FUNC: sync_login_listener
// DESC: Reuses the existing local speech engine in greeting-only mode; page/account changes revoke capture before desktop conversation resumes.
// ------------------=
#[cfg(all(feature="native-face",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
pub(crate) fn sync_login_listener(account:Option<crate::runtime::identity::StableId>) {unsafe {
    let selected=account.filter(|id|crate::runtime::with_runtime(|r|
        r.identity.user_profile(*id).is_some_and(|p|p.face_login_enabled)
        && r.identity.voice_profile(*id).is_some_and(|p|p.enabled)
        && r.identity.user(*id).is_some_and(|u|u.state==crate::runtime::identity::UserState::Active)).unwrap_or(false)).map(|id|id.0);
    if LOGIN_USER!=selected {
        if LOGIN_USER.is_some() {stop(LOGIN_OWNER);}
        LOGIN_USER=selected;
    }
    let now=super::qwen::workers::clock_ns();
    if selected.is_some() && STATE==State::Failed && now>=LOGIN_RETRY_AT {
        LOGIN_RETRY_AT=now.saturating_add(15_000_000_000);stop(LOGIN_OWNER);return;
    }
    if now<LOGIN_RETRY_AT {return;}
    if selected.is_none() || !matches!(STATE,State::Off) {return;}
    OWNER=LOGIN_OWNER;CONTINUOUS=true;NOISE_FLOOR=voice_noise_floor::NoiseFloor::new();
    clear_wake_command();RESTART_LISTENING=false;
    if voice_input::prepare() && crate::drivers::audio::capture_available() {
        if !listen() {STATE=State::Failed;}
    } else {STATE=State::Starting;}
}}
static mut INPUT_CAP: u64 = 0;

// ------------------------=
// FUNC: login_meter_peak
// DESC: Exposes amplitude from the existing authorized login listener, without changing capture or wake-word recognition.
// ------------------=
#[cfg(all(feature="native-face",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
pub(crate) fn login_meter_peak() -> Option<u16> {
    if unsafe { OWNER != LOGIN_OWNER || LOGIN_USER.is_none() || INPUT_CAP == 0 } || !active_owner(LOGIN_OWNER) {
        return None;
    }
    crate::drivers::audio::take_meter_peak_for(LOGIN_OWNER)
}
static mut RECOGNIZE_CAP: u64 = 0;
static mut RENEW_AT: u64 = 0;
static mut CAPABILITY_REPLACE_AT: u64 = 0;
static mut REOPEN_AT: u64 = 0;
static mut REOPEN_DEADLINE: u64 = 0;
static mut RESAMPLER: Resampler = Resampler::empty();
static mut NOISE_FLOOR: voice_noise_floor::NoiseFloor = voice_noise_floor::NoiseFloor::new();
// Bounded startup pre-roll, erased at capture boundaries and after calibration.
static mut CALIBRATION_PCM: [i16; voice_noise_floor::WINDOW] = [0; voice_noise_floor::WINDOW];
static mut UTTERANCE: Utterance = Utterance::new(300);
static mut RAW: [i16; 4800] = [0; 4800];
static mut MONO: [i16; 4800] = [0; 4800];
static mut ECHO: [i16; 9600] = [0; 9600];
static mut ECHO_VALID_UNTIL: u64 = 0;
static mut ECHO_CANCELLER: voice_echo::Canceller = voice_echo::Canceller::new();
static mut TRANSCRIPT: [u8; 512] = [0; 512];
static mut PENDING_PROMPT: [u8; 512] = [0; 512];
static mut PENDING_PROMPT_LENGTH: usize = 0;
static mut PENDING_PROMPT_MODEL: u32 = 0;
static mut PENDING_PROMPT_WORD: WakeWord = WakeWord::Infinity;
static mut PENDING_PROMPT_UNTIL: u64 = 0;
static mut REPLY: [u8; 16384] = [0; 16384];
static mut REPLY_LENGTH: usize = 0;
static mut REPLY_AT: usize = 0;
static mut REPLY_OUTPUT_REQUEST: u64 = 0;
static mut OUTPUT_AT_SUBMIT: Option<u64> = None;
static mut STOP_ALL_OUTPUT: bool = true;
static mut INTERRUPTED_REPLY: Option<(SecurityIdentity,u64)> = None;
static mut SYNC_VISIBLE_AT: usize = 0;
static mut LEVEL: u16 = 0;
static mut RESTART_LISTENING: bool = false;
static mut CHAT_TURN: u64 = 0;
static mut CONTINUOUS: bool = false;
static mut REPLY_COMPLETE: bool = false;
static mut REOPEN_FAILURE: u8 = 0;
static mut CAPTURE_FRAME_SEEN: bool = false;
static mut CAPTURE_EMPTY_SINCE: u64 = 0;
static mut CAPTURE_EMPTY_REPORTED: bool = false;
static mut CAPTURE_EMPTY_RETRIES: u8 = 0;
static mut CAPTURE_BOUNDARY_PENDING: bool = false;
static mut LAST_VAD_STATE: VadState = VadState::Waiting;
static mut LIMIT_WAIT_SINCE: u64 = 0;
static mut TURN_TIMING: timing::Timeline = timing::Timeline::new();
static mut TURN_TIMING_ACTIVE: bool = false;
static mut LAST_TIMING_RECORD: (u64, u64) = (0, 0);
static mut LAST_PERF_SECOND: u64 = 0;
// One follow-up utterance may accumulate while its predecessor is decoded.
// The existing Utterance owns at most ten seconds; there is no transcript queue.
static mut UTTERANCE_STARTED_AT: u64 = 0;
static mut UTTERANCE_ENDED_AT: u64 = 0;
static mut HANDOFF_PCM: [i16; 4800] = [0; 4800];
static mut HANDOFF_LENGTH: usize = 0;
static mut RECOGNITION_MODEL: u32 = 0;
static mut RECOGNITION_WORD: WakeWord = WakeWord::Infinity;
static mut RECOGNITION_CONTEXT_VALID: bool = false;
static mut RECOGNITION_MODEL_WAS_READY: bool = false;
static mut RECOGNITION_WAKE_AUTHORIZED: bool = false;
static mut FOLLOWUP_ONSET_UNTIL: u64 = 0;
static mut WAKE_ARMED: bool = false;
static mut WAKE_ARMED_UNTIL: u64 = 0;
static mut WAKE_ARMED_MODEL: u32 = 0;
static mut WAKE_ARMED_WORD: WakeWord = WakeWord::Infinity;
const WAKE_COMMAND_WINDOW_NS: u64 = 10_000_000_000;
const SUBMIT_WAIT_NS: u64 = 10_000_000_000;
const CAPTURE_CAPABILITY_SECONDS: u64 = 60;
const CAPTURE_CAPABILITY_REPLACE_NS: u64 = 45_000_000_000;

#[cfg(not(test))]
// ------------------------=
// FUNC: trace
// DESC: Emits privacy-safe conversation state checkpoints to the VM serial trace.
// ------------------=
fn trace(event: &[u8]) {
    voice_trace::write(b"[VOICE] ", event, super::qwen::workers::clock_ns());
}

#[cfg(test)]
// ------------------------=
// FUNC: trace
// DESC: Keeps host conversation harnesses independent of the native serial device.
// ------------------=
fn trace(_: &[u8]) {}

// ------------------------=
// FUNC: timing_snapshot
// DESC: Copies content-free measurements on the conversation owner thread for structured diagnostics.
// ------------------=
pub fn timing_snapshot() -> timing::Timeline {
    unsafe { TURN_TIMING }
}

// ------------------------=
// FUNC: report_timing
// DESC: Emits each new measured stage once, never mistaking a missing playback event for success.
// ------------------=
unsafe fn report_timing() {
    let record = timing_snapshot().record();
    let detail = timing_snapshot().detail();
    let key = (record[1], detail[2] | (detail[15] << 16) | ((STATE as u64) << 32));
    let second = super::qwen::workers::clock_ns() / 5_000_000_000;
    if record[2] != 0 && (key != LAST_TIMING_RECORD || (TURN_TIMING_ACTIVE && second != LAST_PERF_SECOND)) {
        LAST_TIMING_RECORD = key;
        LAST_PERF_SECOND = second;
        #[cfg(not(test))]
        {
            voice_trace::timing(record);
            voice_trace::numeric(b"[VOICE PHASES] ", &detail);
            let submitted = timing_snapshot().at(Milestone::Submitted).is_some();
            let speech = timing_snapshot().at(Milestone::SpeechQueued).is_some();
            voice_trace::numeric(b"[VOICE LINKS] ", &[1, record[1], voice_input::metric_job(),
                if submitted { CHAT_TURN } else { 0 },
                if speech { voice_output::status().queued_ns } else { 0 }, STATE as u64]);
            if timing_snapshot().at(Milestone::Submitted).is_some() {
                super::with_ai_runtime(|ai| {
                    if ai.chat.turn_id() != CHAT_TURN { return; }
                    let m = &ai.qwen_metrics;
                    voice_trace::numeric(b"[VOICE LLM] ", &[1, record[1], CHAT_TURN,
                        m.load_ns, m.first_token_ns, m.first_visible_response_ns, m.total_response_ns,
                        m.prefill_work_ns, m.decode_work_ns, m.max_slice_ns, m.max_pump_ns,
                        m.reused_tokens as u64, m.prefill_tokens as u64, ai.qwen_tokens]);
                });
            }
        }
    }
}

// ------------------------=
// FUNC: performance_work
// DESC: Measures owner-thread scheduling and framebuffer work separately from device capture/playback; logs only bounded snapshots.
// ------------------=
pub fn performance_work(phase: usize, start: u64, end: u64) {
    unsafe { if TURN_TIMING_ACTIVE { (&mut *(&raw mut TURN_TIMING)).work(phase, start, end); } }
}

pub struct WorkPhase { phase: u64, turn: u64, start: u64 }
impl WorkPhase {
    // ------------------------=
    // FUNC: begin
    // DESC: Starts a content-free routing or prompt-preparation scope only for an active voice request.
    // ------------------=
    pub fn begin(phase: u64, voice: bool) -> Self {
        Self { phase, turn: if voice && unsafe { TURN_TIMING_ACTIVE } { timing_snapshot().sequence } else { 0 },
            start: super::qwen::workers::clock_ns() }
    }
}
impl Drop for WorkPhase {
    // ------------------------=
    // FUNC: drop
    // DESC: Records bounded work even on early return without acquiring runtime locks.
    // ------------------=
    fn drop(&mut self) {
        #[cfg(not(test))]
        if self.turn != 0 {
            voice_trace::span(self.phase, self.turn, 0, self.start, super::qwen::workers::clock_ns(), 0, 0);
        }
    }
}

// ------------------------=
// FUNC: response_presented
// DESC: Marks actual post-render visibility only for the active reply, never for a queued or empty response.
// ------------------=
pub fn response_presented() {
    unsafe {
        if TURN_TIMING_ACTIVE && REPLY_LENGTH != 0 && matches!(STATE, State::Thinking | State::Speaking) {
            (&mut *(&raw mut TURN_TIMING)).observe(Milestone::FirstDisplay, super::qwen::workers::clock_ns());
            report_timing();
        }
    }
}

// ------------------------=
// FUNC: active_owner
// DESC: Stops voice authority at logout or lock rather than relying only on capability expiration.
// ------------------=
fn active_owner(owner: SecurityIdentity) -> bool {
    active_user(owner).is_some()
}

// ------------------------=
// FUNC: active_user
// DESC: Resolves the authenticated user behind an audio session without treating session IDs as conversation identities.
// ------------------=
fn active_user(owner: SecurityIdentity) -> Option<[u8; 16]> {
    #[cfg(all(feature="native-face",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
    if owner==LOGIN_OWNER {return unsafe {LOGIN_USER}.filter(|id|crate::runtime::with_runtime(|r|
        r.identity.user_profile(crate::runtime::identity::StableId(*id)).is_some_and(|p|p.face_login_enabled)
        && r.identity.voice_profile(crate::runtime::identity::StableId(*id)).is_some_and(|p|p.enabled)).unwrap_or(false));}
    crate::runtime::with_runtime(|r| {
        (0..crate::runtime::identity::MAX_SESSIONS)
            .filter_map(|i| r.identity.session_nth(i))
            .find(|s| s.id.0 == owner.0 && s.state == SessionState::Active)
            .map(|s| s.user.0)
    })
    .flatten()
}

// ------------------------=
// FUNC: configured_wake_word
// DESC: Resolves the active owner's durable wake phrase without granting any new authority.
// ------------------=
fn configured_wake_word(owner: SecurityIdentity) -> WakeWord {
    crate::runtime::with_runtime(|runtime| {
        (0..crate::runtime::identity::MAX_SESSIONS)
            .filter_map(|index| runtime.identity.session_nth(index))
            .find(|session| session.id.0 == owner.0 && session.state == SessionState::Active)
            .and_then(|session| runtime.identity.voice_profile(session.user))
            .map(|profile| profile.wake_word)
    })
    .flatten()
    .unwrap_or(WakeWord::Infinity)
}
// ------------------------=
// FUNC: configured_interrupt
// DESC: Reads the active session's optional replacement stop command.
// ------------------=
fn configured_interrupt(owner: SecurityIdentity) -> Option<SpokenPhrase> {
    crate::runtime::with_runtime(|r| (0..crate::runtime::identity::MAX_SESSIONS)
        .filter_map(|i| r.identity.session_nth(i)).find(|s| s.id.0 == owner.0 && s.state == SessionState::Active)
        .and_then(|s| r.identity.voice_profile(s.user)).and_then(|p| p.interrupt_word)).flatten()
}
// ------------------------=
// FUNC: grant
// DESC: Grants a short direction-specific voice lease only for the active logged-in session.
// ------------------=
fn grant(owner: SecurityIdentity, kind: CapabilityType, seconds: u64) -> Option<u64> {
    if !active_owner(owner) {
        return None;
    }
    let now = super::qwen::workers::clock_ns() / 1_000_000_000;
    crate::runtime::with_runtime(|r| {
        r.capabilities
            .grant(kind, 0, 1, 0, owner, owner, Some(now + seconds), 0)
            .ok()
    })
    .flatten()
}
// ------------------------=
// FUNC: retire
// DESC: Retires a controller-owned lease without affecting other applications' audio authority.
// ------------------=
fn retire(cap: u64) {
    if cap != 0 {
        unsafe {
            crate::runtime::with_runtime(|r| {
                let _ = r.capabilities.retire_leaf(cap, OWNER);
            });
        }
    }
}
// ------------------------=
// FUNC: normalize_command
// DESC: Converts supported speech punctuation and whitespace before any ASCII composer mutation; rejects unsupported UTF-8 atomically.
// ------------------=
fn normalize_command(input: &[u8], output: &mut [u8]) -> Option<usize> {
    let text = core::str::from_utf8(input).ok()?;
    let mut length = 0;
    for ch in text.chars() {
        let bytes: &[u8] = match ch {
            '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{201b}' => b"'",
            '\u{201c}' | '\u{201d}' | '\u{201e}' | '\u{201f}' => b"\"",
            '\u{2010}'..='\u{2015}' | '\u{2212}' => b"-",
            '\u{2026}' => b"...",
            _ if ch.is_whitespace() => b" ",
            _ if ch.is_ascii() && !ch.is_ascii_control() => {
                if length == output.len() {
                    return None;
                }
                output[length] = ch as u8;
                length += 1;
                continue;
            }
            _ => return None,
        };
        if bytes == b" " && (length == 0 || output[length - 1] == b' ') {
            continue;
        }
        if bytes.len() > output.len() - length {
            return None;
        }
        output[length..length + bytes.len()].copy_from_slice(bytes);
        length += bytes.len();
    }
    while length != 0 && output[length - 1] == b' ' {
        length -= 1;
    }
    (length != 0).then_some(deduplicated_normalized_length(&output[..length]))
}

// ------------------------=
// FUNC: deduplicated_normalized_length
// DESC: Collapses two or more exact multiword command copies from one recognizer result without altering ordinary repeated words.
// ------------------=
fn deduplicated_normalized_length(input: &[u8]) -> usize {
    for split in 1..input.len() {
        if input[split] != b' ' || input[..split].iter().filter(|byte| **byte == b' ').count() == 0 {
            continue;
        }
        let candidate = &input[..split];
        let mut at = split;
        let mut copies = 1;
        while at < input.len() {
            while at < input.len() && input[at] == b' ' {
                at += 1;
            }
            if input.len().saturating_sub(at) < candidate.len()
                || !input[at..at + candidate.len()]
                    .iter()
                    .zip(candidate)
                    .all(|(left, right)| left.eq_ignore_ascii_case(right))
            {
                break;
            }
            at += candidate.len();
            copies += 1;
        }
        if copies > 1 && at == input.len() {
            return candidate.len();
        }
    }
    input.len()
}
// ------------------------=
// FUNC: clear_pending_prompt
// DESC: Erases controller-owned prompt state and optionally removes only an unchanged owned composer, never a user's edits.
// ------------------=
unsafe fn clear_pending_prompt(remove_composer: bool) {
    if remove_composer && PENDING_PROMPT_LENGTH != 0 {
        super::with_ai_runtime(|ai| {
            if ai.chat.input() == &(&*(&raw const PENDING_PROMPT))[..PENDING_PROMPT_LENGTH] {
                ai.chat.set_input_cursor(PENDING_PROMPT_LENGTH);
                for _ in 0..PENDING_PROMPT_LENGTH {
                    let _ = ai.chat.pop_input();
                }
            }
        });
    }
    (&mut *(&raw mut PENDING_PROMPT)).fill(0);
    PENDING_PROMPT_LENGTH = 0;
    PENDING_PROMPT_UNTIL = 0;
}
// ------------------------=
// FUNC: pending_prompt_valid
// DESC: Binds a queued voice prompt to its original owner, model, wake setting, deadline, and exact unchanged composer.
// ------------------=
unsafe fn pending_prompt_valid() -> bool {
    PENDING_PROMPT_LENGTH != 0
        && active_owner(OWNER)
        && super::qwen::workers::clock_ns() < PENDING_PROMPT_UNTIL
        && configured_wake_word(OWNER) == PENDING_PROMPT_WORD
        && super::with_ai_runtime(|ai| {
            ai.chat.selected_model() == PENDING_PROMPT_MODEL
                && ai.chat.input() == &(&*(&raw const PENDING_PROMPT))[..PENDING_PROMPT_LENGTH]
        })
}
// ------------------------=
// FUNC: stop_speech_command
// DESC: Recognizes only complete local speech-stop requests after wake/context authorization.
// ------------------=
fn stop_speech_command(input: &[u8], custom: Option<SpokenPhrase>) -> bool {
    let mut text = [0u8; 64];
    let mut length = 0;
    for &byte in input {
        if byte.is_ascii_alphanumeric() {
            if length == text.len() { return false; }
            text[length] = byte.to_ascii_lowercase(); length += 1;
        } else if byte.is_ascii_whitespace() && length != 0 && text[length-1] != b' ' {
            if length == text.len() { return false; }
            text[length] = b' '; length += 1;
        }
    }
    if length != 0 && text[length-1] == b' ' { length -= 1; }
    if let Some(p) = custom { return text[..length].eq_ignore_ascii_case(p.bytes()); }
    matches!(&text[..length], b"stop" | b"please stop" | b"stop please" | b"stop speaking" | b"stop talking" | b"be quiet" | b"cancel response" | b"interrupt" | b"please interrupt" | b"stop the response")
}
// ------------------------=
// FUNC: reply_fragment
// DESC: Matches whole normalized words against the current response, never arbitrary substrings.
// ------------------=
fn reply_fragment(input: &[u8], reply: &[u8]) -> bool {
    let words = input.split(|b| !b.is_ascii_alphanumeric()).filter(|w| !w.is_empty());
    let count = words.clone().count();
    if count == 0 { return true; }
    for start in 0..reply.len() {
        if !reply[start].is_ascii_alphanumeric() || (start != 0 && reply[start-1].is_ascii_alphanumeric()) { continue; }
        let mut candidate = reply[start..].split(|b| !b.is_ascii_alphanumeric()).filter(|w| !w.is_empty());
        if words.clone().all(|word| candidate.next().is_some_and(|other| word.eq_ignore_ascii_case(other))) { return true; }
    }
    false
}
// ------------------------=
// FUNC: playback_transcript
// DESC: Rejects multiword recognition of the current reply during its bounded follow-up window.
// ------------------=
unsafe fn playback_transcript(input: &[u8]) -> bool {
    let active = matches!(STATE, State::Thinking | State::Speaking)
        || (WAKE_ARMED && super::qwen::workers::clock_ns() < WAKE_ARMED_UNTIL)
        || RECOGNITION_WAKE_AUTHORIZED;
    active && input.split(|b| !b.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).count() >= 2
        && reply_fragment(input, &(&*(&raw const REPLY))[..REPLY_LENGTH])
}
// ------------------------=
// FUNC: addressed_stop_with_echo
// DESC: Accepts a configured wake and stop surrounded only by known reply fragments; rejects quoted playback and unrelated prefixes.
// ------------------=
fn addressed_stop_with_echo(input: &[u8], reply: &[u8], word: WakeWord, custom: Option<SpokenPhrase>) -> bool {
    if reply_fragment(input, reply) { return false; }
    for offset in 0..input.len() {
        if offset != 0 && input[offset-1].is_ascii_alphanumeric() { continue; }
        let wake_word::Match::Command { start } = wake_word::interrupt_address(&input[offset..],word) else { continue; };
        if !reply_fragment(&input[..offset], reply) { continue; }
        let start = offset + start;
        for end in start+1..=input.len() {
            if end < input.len() && input[end].is_ascii_alphanumeric() { continue; }
            if stop_speech_command(&input[start..end],custom) && reply_fragment(&input[end..],reply) { return true; }
        }
    }
    false
}
// ------------------------=
// FUNC: stop_spoken_reply
// DESC: Cancels this conversation without submitting inference or disabling microphone capture.
// ------------------=
unsafe fn stop_spoken_reply() {
    INTERRUPTED_REPLY = Some((OWNER, CHAT_TURN));
    // An explicit stop addresses this session's current speech, including
    // prefetched narration whose request receipt has already advanced.
    voice_output::stop(OWNER);
    trace(b"authorized spoken stop: output cancellation requested");
    super::with_ai_runtime(|ai| { if ai.chat.turn_id() == CHAT_TURN && ai.app_turn_owner().is_none() { ai.cancel_chat(); } });
    REPLY_AT = REPLY_LENGTH;
    SYNC_VISIBLE_AT = REPLY_LENGTH;
    REPLY_COMPLETE = true;
    duplex::clear();
    clear_pending_prompt(true);
    report_timing(); TURN_TIMING_ACTIVE = false;
    clear_wake_command(); clear_captured_turn();
    resume_captured_turn();
}
// ------------------------=
// FUNC: queue_command
// DESC: Inserts a fully validated bounded transcript atomically and records ownership before waiting for local-model readiness.
// ------------------=
unsafe fn queue_command(input: &[u8]) -> bool {
    clear_pending_prompt(false);
    let Some(length) = normalize_command(input, &mut *(&raw mut PENDING_PROMPT)) else {
        clear_pending_prompt(false);
        return false;
    };
    if length > super::chat::CHAT_INPUT_CAPACITY {
        clear_pending_prompt(false);
        return false;
    }
    let inserted = super::with_ai_runtime(|ai| {
        let side_control=ai.app_turn_owner().is_some()
            && super::control::Command::explicit(&(&*(&raw const PENDING_PROMPT))[..length]).is_some();
        if !ai.chat.input().is_empty() || (ai.chat.generation_state == GenerationState::Running && !side_control) {
            return false;
        }
        for index in 0..length {
            if !ai.chat.push_input(PENDING_PROMPT[index]) {
                for _ in 0..index {
                    let _ = ai.chat.pop_input();
                }
                return false;
            }
        }
        true
    });
    if !inserted {
        clear_pending_prompt(false);
        return false;
    }
    // An addressed command takes priority over a background workflow
    // announcement. The existing provider retains its buffers until its
    // cancellation acknowledgement; reply admission below waits for it.
    let _ = voice_output::stop(OWNER);
    PENDING_PROMPT_LENGTH = length;
    PENDING_PROMPT_MODEL = super::with_ai_runtime(|ai| ai.chat.selected_model());
    PENDING_PROMPT_WORD = configured_wake_word(OWNER);
    PENDING_PROMPT_UNTIL = super::qwen::workers::clock_ns().saturating_add(SUBMIT_WAIT_NS);
    true
}
// ------------------------=
// FUNC: submit_pending_transcript
// DESC: Submits only the unchanged authorized voice composer after its original selected local model becomes ready.
// ------------------=
unsafe fn submit_pending_transcript() -> bool {
    if !pending_prompt_valid() {
        return false;
    }
    let submitted = super::with_ai_runtime(|ai| {
        let side_control=ai.app_turn_owner().is_some()
            && super::control::Command::explicit(ai.chat.input()).is_some();
        if ai.chat.input().is_empty() || (ai.chat.generation_state == GenerationState::Running && !side_control) {
            return false;
        }
        if !ai.submit_voice_chat() {
            return false;
        }
        CHAT_TURN = ai.chat.turn_id();
        OUTPUT_AT_SUBMIT = voice_output::request_id(OWNER);
        REPLY_OUTPUT_REQUEST = 0;
        REPLY_AT = 0;
        REPLY_LENGTH = 0;
        SYNC_VISIBLE_AT = 0;
        REPLY_COMPLETE = false;
        trace(b"model turn accepted");
        true
    });
    if submitted {
        (&mut *(&raw mut TURN_TIMING))
            .observe(Milestone::Submitted, super::qwen::workers::clock_ns());
        clear_pending_prompt(false);
    }
    submitted
}
// ------------------------=
// FUNC: state
// DESC: Provides visible session state and audio level without exposing raw captured speech.
// ------------------=
pub fn state() -> (State, u16) {
    unsafe { (STATE, LEVEL) }
}

// ------------------------=
// FUNC: wake_armed
// DESC: Reports whether a wake-only utterance has opened the next bounded command turn.
// ------------------=
pub fn wake_armed() -> bool {
    unsafe { WAKE_ARMED }
}
// ------------------------=
// FUNC: clear_wake_command
// DESC: Consumes or revokes the one command authorized by an explicit wake-only utterance.
// ------------------=
unsafe fn clear_wake_command() {
    WAKE_ARMED = false;
    WAKE_ARMED_UNTIL = 0;
    WAKE_ARMED_MODEL = 0;
}
// ------------------------=
// FUNC: arm_explicit_wake
// DESC: Authorizes one subsequent segment only after recognizing the user's standalone wake word.
// ------------------=
unsafe fn arm_explicit_wake() {
    WAKE_ARMED=true;
    WAKE_ARMED_UNTIL=super::qwen::workers::clock_ns().saturating_add(WAKE_COMMAND_WINDOW_NS);
    WAKE_ARMED_MODEL=super::with_ai_runtime(|ai|ai.chat.selected_model());
    WAKE_ARMED_WORD=configured_wake_word(OWNER);
}
// ------------------------=
// FUNC: clear_captured_turn
// DESC: Erases the single pending utterance and endpoint carry without touching microphone authority.
// ------------------=
unsafe fn clear_captured_turn() {
    (&mut *(&raw mut CALIBRATION_PCM)).fill(0);
    reset_endpoint();
}
// ------------------------=
// FUNC: reset_endpoint
// DESC: Clears endpoint and handoff state before accepting a fresh utterance.
// ------------------=
unsafe fn reset_endpoint() {
    LIMIT_WAIT_SINCE = 0;
    (&mut *(&raw mut UTTERANCE)).clear_with_continuation(
        (&*(&raw const NOISE_FLOOR)).threshold(),
        (&*(&raw const NOISE_FLOOR)).continuation_threshold());
    (&mut *(&raw mut HANDOFF_PCM)).fill(0);
    HANDOFF_LENGTH = 0;
    UTTERANCE_STARTED_AT = 0;
    UTTERANCE_ENDED_AT = 0;
    LAST_VAD_STATE = VadState::Waiting;
}
// ------------------------=
// FUNC: resume_captured_turn
// DESC: Promotes bounded audio captured during recognition without reopening DMA or resetting its resampler.
// ------------------=
unsafe fn resume_captured_turn() {
    CAPTURE_EMPTY_SINCE = super::qwen::workers::clock_ns();
    STATE = State::Listening;
    LEVEL = 0;
    RECOGNITION_CONTEXT_VALID = false;
    RECOGNITION_MODEL_WAS_READY = false;
    RECOGNITION_WAKE_AUTHORIZED = false;
    FOLLOWUP_ONSET_UNTIL = 0;
}
// ------------------------=
// FUNC: ready
// DESC: Admits conversational capture only when the selected model and both native audio directions are usable.
// ------------------=
pub fn ready() -> bool {
    #[cfg(all(feature="native-face",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
    if unsafe {LOGIN_USER.is_some() && OWNER==LOGIN_OWNER} {return voice_input::prepared() && crate::drivers::audio::capture_available();}
    super::with_ai_runtime(|ai| ai.chat.selected_model_ready())
        && crate::drivers::audio::capture_available()
        && crate::drivers::audio::playback_rate().is_some()
        && voice_input::prepared()
}
// ------------------------=
// FUNC: preparing
// DESC: Keeps the readiness veil through capture admission, without masking terminal failures or active turns.
// ------------------=
pub fn preparing() -> bool {
    match state().0 {
        State::Starting => true,
        State::Listening => calibrating(),
        State::Off => !voice_input::prepare_failed() && !ready(),
        _ => false,
    }
}
// ------------------------=
// FUNC: calibrating
// DESC: Keeps the readiness veil up until live microphone samples establish the ambient speech floor.
// ------------------=
pub fn calibrating() -> bool {
    unsafe { STATE == State::Listening && !(&*(&raw const NOISE_FLOOR)).ready() }
}
// ------------------------=
// FUNC: microphone_threshold
// DESC: Exposes the measured speech gate for diagnostics without returning any recorded audio.
// ------------------=
pub fn microphone_threshold() -> Option<u16> {
    unsafe {
        let floor = &*(&raw const NOISE_FLOOR);
        floor.ready().then_some((&*(&raw const UTTERANCE)).onset_threshold())
    }
}
// ------------------------=
// FUNC: waiting_for_pause
// DESC: Exposes rejected overlong input without advertising that a new command can currently be accepted.
// ------------------=
pub fn waiting_for_pause() -> bool {
    unsafe { STATE == State::Listening && (&*(&raw const UTTERANCE)).state() == VadState::Limit }
}
// ------------------------=
// FUNC: visible_reply_length
// DESC: Publishes generated text immediately; speech preparation and its DMA cursor never gate readable model output.
// ------------------=
pub fn visible_reply_length(_turn: u64, full_length: usize) -> usize {
    full_length
}
// ------------------------=
// FUNC: reset_listening_state
// DESC: Clears private turn buffers while preserving the already-authorized microphone DMA stream.
// ------------------=
unsafe fn reset_listening_state() {
    CAPTURE_BOUNDARY_PENDING = false;
    clear_captured_turn();
    (&mut *(&raw mut RESAMPLER)).clear();
    (&mut *(&raw mut RAW)).fill(0);
    (&mut *(&raw mut MONO)).fill(0);
    // Retain the last short playback reference across reply completion so
    // acoustic speaker tail cannot become the newly authorized follow-up.
    if super::qwen::workers::clock_ns() >= ECHO_VALID_UNTIL {
        (&mut *(&raw mut ECHO)).fill(0);
        (&mut *(&raw mut ECHO_CANCELLER)).clear();
        ECHO_VALID_UNTIL = 0;
    }
    LEVEL = 0;
    REOPEN_AT = 0;
    REOPEN_DEADLINE = 0;
    REOPEN_FAILURE = 0;
    CAPTURE_FRAME_SEEN = false;
    CAPTURE_EMPTY_SINCE = super::qwen::workers::clock_ns();
    CAPTURE_EMPTY_REPORTED = false;
    LAST_VAD_STATE = VadState::Waiting;
    RECOGNITION_CONTEXT_VALID = false;
    RECOGNITION_WAKE_AUTHORIZED = false;
    FOLLOWUP_ONSET_UNTIL = 0;
    STATE = State::Listening;
    if (&*(&raw const NOISE_FLOOR)).ready()
        && (&mut *(&raw mut TURN_TIMING)).microphone_ready(super::qwen::workers::clock_ns())
    {
        trace(b"microphone ready after reply");
    }
}

// ------------------------=
// FUNC: listen
// DESC: Opens one bounded capture stream or reuses its live DMA path for the next conversational turn.
// ------------------=
unsafe fn listen() -> bool {
    if INPUT_CAP != 0 {
        // A reply may finish with several controller chunks still pending in
        // capture. None of those speaker-era samples belongs to the new turn.
        // Snapshot the live DMA cursor before advertising Listening; a busy
        // adapter retries on the next service pass without a timed cooldown.
        match crate::drivers::audio::discard_capture_pending(OWNER) {
            Some(true) => {}
            Some(false) => return false,
            None => return true,
        }
        reset_listening_state();
        return true;
    }
    let Some(cap) = grant(
        OWNER,
        CapabilityType::AudioInput,
        CAPTURE_CAPABILITY_SECONDS,
    ) else {
        trace(b"listen failed grant");
        return false;
    };
    if !crate::drivers::audio::capture(OWNER, cap) {
        trace(b"listen failed capture open");
        retire(cap);
        return false;
    }
    INPUT_CAP = cap;
    let rate = crate::drivers::audio::capture_status()
        .map(|s| s.sample_rate)
        .unwrap_or(0);
    if !(&mut *(&raw mut RESAMPLER)).configure(rate) {
        trace(b"listen failed sample rate");
        crate::drivers::audio::stop_capture(OWNER);
        retire(INPUT_CAP);
        INPUT_CAP = 0;
        return false;
    }
    let now = super::qwen::workers::clock_ns();
    RENEW_AT = now + 1_000_000_000;
    CAPABILITY_REPLACE_AT = now + CAPTURE_CAPABILITY_REPLACE_NS;
    reset_listening_state();
    true
}

// ------------------------=
// FUNC: reopen_capture
// DESC: Recovers a completed or overrun DMA stream without discarding speech already accepted by VAD.
// ------------------=
unsafe fn reopen_capture() -> bool {
    let Some(cap) = grant(
        OWNER,
        CapabilityType::AudioInput,
        CAPTURE_CAPABILITY_SECONDS,
    ) else {
        REOPEN_FAILURE = 1;
        return false;
    };
    if !crate::drivers::audio::capture(OWNER, cap) {
        REOPEN_FAILURE = 2;
        retire(cap);
        return false;
    }
    INPUT_CAP = cap;
    let rate = crate::drivers::audio::capture_status()
        .map(|s| s.sample_rate)
        .unwrap_or(0);
    if !(&mut *(&raw mut RESAMPLER)).configure(rate) {
        REOPEN_FAILURE = 3;
        crate::drivers::audio::stop_capture(OWNER);
        retire(INPUT_CAP);
        INPUT_CAP = 0;
        return false;
    }
    let now = super::qwen::workers::clock_ns();
    RENEW_AT = now + 1_000_000_000;
    CAPABILITY_REPLACE_AT = now + CAPTURE_CAPABILITY_REPLACE_NS;
    REOPEN_AT = 0;
    REOPEN_DEADLINE = 0;
    REOPEN_FAILURE = 0;
    CAPTURE_FRAME_SEEN = false;
    CAPTURE_EMPTY_SINCE = super::qwen::workers::clock_ns();
    CAPTURE_EMPTY_REPORTED = false;
    true
}
// ------------------------=
// FUNC: start
// DESC: Enables the selected local model or cancels the current turn before explicitly restarting listening.
// ------------------=
pub fn start(owner: SecurityIdentity) -> bool {
    unsafe {
        let Some(user) = active_user(owner) else {
            return false;
        };
        if !matches!(STATE, State::Off | State::Failed) {
            if OWNER != owner {
                return false;
            }
            if STATE == State::Listening {
                return true;
            }
            stop(owner);
            RESTART_LISTENING = true;
            return true;
        }
        // Do not collect speech before the complete local path is able to
        // accept it.  The widget exposes this interval as STARTING instead of
        // letting users unknowingly stack transcripts behind model loading.
        let idle = super::with_ai_runtime(|ai| {
            ai.chat.input().is_empty() && (ai.chat.generation_state != GenerationState::Running || ai.app_turn_owner().is_some())
        });
        let route_ready = super::with_ai_runtime(|ai| ai.chat.selected_model_ready())
            && crate::drivers::audio::capture_available()
            && crate::drivers::audio::playback_rate().is_some();
        if !idle {
            return false;
        }
        // Warm speech on its existing background worker while the local model
        // and audio routes become ready. Never open capture during this work.
        if voice_input::prepare_failed() && !voice_input::recover_engine() {
            STATE = State::Failed;
            return false;
        }
        let speech_ready = voice_input::prepare();
        OWNER = owner;
        NOISE_FLOOR = voice_noise_floor::NoiseFloor::new();
        CAPTURE_EMPTY_RETRIES = 0;
        CONTINUOUS = true;
        clear_wake_command();
        RESTART_LISTENING = false;
        super::with_ai_runtime(|ai| {
            ai.bind_chat_owner(user);
            ai.chat.set_enabled(true);
            ai.chat.set_minimized(false);
        });
        if !speech_ready || !route_ready {
            if voice_input::prepare_failed() {
                STATE = State::Failed;
                trace(b"recognizer warmup failed");
                return false;
            }
            STATE = State::Starting;
            trace(b"conversation waiting for recognizer warmup");
            return true;
        }
        if !listen() {
            STATE = State::Failed;
            trace(b"initial capture failed");
            return false;
        }
        trace(b"conversation listening");
        true
    }
}

// ------------------------=
// FUNC: autostart
// DESC: Retains startup while a prior login owner drains; successful start, fatal error or same-owner manual stop consumes the schedule.
// ------------------=
pub fn autostart(owner: SecurityIdentity, deadline: &mut u64, now: u64) -> Option<bool> {
    if *deadline == u64::MAX || now < *deadline {
        return None;
    }
    // Login capture shuts down asynchronously. Its cancellation is not a mute
    // request for the newly authenticated desktop session.
    if unsafe { STATE == State::Stopping && (OWNER != owner || LOGIN_RESET_PENDING) } {
        *deadline = now.saturating_add(250_000_000);
        return None;
    }
    *deadline = u64::MAX;
    if !matches!(state().0, State::Off | State::Failed) {
        return None;
    }
    unsafe { LOGIN_RESET_PENDING = false; }
    let started = start(owner);
    if !started && state().0 == State::Failed && active_user(owner).is_some() {
        *deadline = now.saturating_add(5_000_000_000);
        return Some(false);
    }
    if !started
        && state().0 == State::Off
        && active_user(owner).is_some()
        && !voice_input::prepare_failed()
    {
        *deadline = now.saturating_add(250_000_000);
        return None;
    }
    Some(started)
}

// ------------------------=
// FUNC: reset_for_login
// DESC: Drains the previous voice session at authenticated entry, clearing transient input without racing resident speech workers or changing user preferences.
// ------------------=
pub fn reset_for_login(owner: SecurityIdentity) -> bool {
    if active_user(owner).is_none() { return false; }
    unsafe {
        #[cfg(all(feature="native-face",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
        { LOGIN_USER = None; LOGIN_RETRY_AT = 0; }
        // Even an idle controller can retain a partial composer or completed
        // output. Use the normal cancellation path, not a native engine reset
        // while an AP may still be accessing its model and scratch buffers.
        if STATE == State::Off { STATE = State::Starting; }
        let previous = OWNER;
        stop_session(previous, true, true);
        super::with_ai_runtime(|ai| ai.chat.clear_input());
        LOGIN_RESET_PENDING = true;
        true
    }
}
// ------------------------=
// FUNC: toggle
// DESC: Treats a click during asynchronous stopping as a restart request, or cancels that request on the next click.
// ------------------=
pub fn toggle(owner: SecurityIdentity) -> bool {
    unsafe {
        if matches!(STATE, State::Off | State::Failed)
            || (STATE == State::Stopping && !RESTART_LISTENING)
        {
            trace(b"widget requested voice start");
            start(owner)
        } else {
            trace(b"widget requested voice stop");
            stop(owner)
        }
    }
}
// ------------------------=
// FUNC: stop
// DESC: Immediately closes the microphone and requests bounded worker, inference, and playback cancellation.
// ------------------=
pub fn stop(owner: SecurityIdentity) -> bool {
    stop_session(owner,true,true)
}

// ------------------------=
// FUNC: stop_session
// DESC: Releases audio resources while keeping recovery of completed speech separate from explicit workflow cancellation.
// ------------------=
fn stop_session(owner: SecurityIdentity,cancel_turn:bool,all_output:bool) -> bool {
    unsafe {
        if OWNER != owner || STATE == State::Off {
            return false;
        }
        report_timing();
        TURN_TIMING_ACTIVE = false;
        RESTART_LISTENING = false;
        crate::drivers::audio::stop_capture(owner);
        INPUT_CAP = 0;
        CAPABILITY_REPLACE_AT = 0;
        voice_input::stop(owner);
        duplex::clear();
        STOP_ALL_OUTPUT = all_output;
        if all_output { voice_output::stop(owner); }
        else { voice_output::stop_request(owner,REPLY_OUTPUT_REQUEST); }
        if cancel_turn && matches!(STATE, State::Thinking | State::Speaking) {
            super::with_ai_runtime(|ai| {
                if ai.chat.turn_id() == CHAT_TURN {
                    ai.cancel_chat();
                }
            });
        }
        retire(RECOGNIZE_CAP);
        RECOGNIZE_CAP = 0;
        (&mut *(&raw mut CALIBRATION_PCM)).fill(0);
        (&mut *(&raw mut UTTERANCE)).cancel();
        (&mut *(&raw mut HANDOFF_PCM)).fill(0);
        HANDOFF_LENGTH = 0;
        UTTERANCE_STARTED_AT = 0;
        UTTERANCE_ENDED_AT = 0;
        RECOGNITION_CONTEXT_VALID = false;
        RECOGNITION_WAKE_AUTHORIZED = false;
        FOLLOWUP_ONSET_UNTIL = 0;
        (&mut *(&raw mut RESAMPLER)).clear();
        (&mut *(&raw mut RAW)).fill(0);
        (&mut *(&raw mut MONO)).fill(0);
        (&mut *(&raw mut ECHO)).fill(0);
        (&mut *(&raw mut ECHO_CANCELLER)).clear();
        ECHO_VALID_UNTIL = 0;
        (&mut *(&raw mut TRANSCRIPT)).fill(0);
        clear_pending_prompt(true);
        (&mut *(&raw mut REPLY)).fill(0);
        REPLY_LENGTH = 0;
        REPLY_AT = 0;
        SYNC_VISIBLE_AT = 0;
        LEVEL = 0;
        clear_wake_command();
        STATE = State::Stopping;
        true
    }
}

// ------------------------=
// FUNC: recover_reply
// DESC: Drains a failed turn before bounded speech reset, preserving completed actions and respecting explicit mute and authority.
// ------------------=
unsafe fn recover_reply() {
    let restart = CONTINUOUS && active_owner(OWNER);
    // A completed acknowledgment can belong to an asynchronously running
    // application goal. Recovering its audio must not revoke that goal.
    // A still-generating conversational reply does need cancellation so it
    // cannot hold the model while listening resumes.
    let cancel_turn=super::with_ai_runtime(|ai|
        ai.chat.turn_id()==CHAT_TURN && ai.chat.generation_state==GenerationState::Running);
    stop_session(OWNER,cancel_turn,false);
    RESTART_LISTENING = restart;
}

// ------------------------=
// FUNC: recover_replaced_turn
// DESC: Retires only the old reply while preserving continuous capture and independently owned application narration.
// ------------------=
unsafe fn recover_replaced_turn() {
    if !CONTINUOUS || !active_owner(OWNER) || !voice_input::prepared() {recover_reply();return;}
    let _=voice_output::stop_request(OWNER,REPLY_OUTPUT_REQUEST);
    duplex::clear();clear_wake_command();
    (&mut *(&raw mut REPLY)).fill(0);REPLY_LENGTH=0;REPLY_AT=0;SYNC_VISIBLE_AT=0;
    REPLY_COMPLETE=true;REPLY_OUTPUT_REQUEST=0;
    report_timing();TURN_TIMING_ACTIVE=false;
    if !listen(){recover_reply();}
}

// ------------------------=
// FUNC: recover_dismissed_image_failure
// DESC: Restarts existing continuous listening only for the dismissed failed image turn, preserving newer prompts and independent jobs.
// ------------------=
pub fn recover_dismissed_image_failure(owner:SecurityIdentity,turn:u64)->bool {
    unsafe {
        if owner!=OWNER || CHAT_TURN!=turn || !CONTINUOUS || !active_owner(owner)
            || !matches!(STATE,State::Listening|State::Thinking|State::Speaking)
            || PENDING_PROMPT_LENGTH!=0 || duplex::pending() || duplex::capturing()
            || !super::with_ai_runtime(|ai|ai.chat.turn_id()==turn
                && ai.chat.generation_state==GenerationState::Complete && ai.chat.input().is_empty()) {return false;}
        recover_reply();true
    }
}

// ------------------------=
// FUNC: resume_background_listening
// DESC: Gives a continuous microphone back to the user when a completed acknowledgment is waiting behind independently owned workflow narration.
// ------------------=
unsafe fn resume_background_listening() -> bool {
    if duplex::pending() || duplex::capturing() || !CONTINUOUS || !matches!(STATE, State::Thinking | State::Speaking)
        || !super::with_ai_runtime(|ai| ai.chat.turn_id() == CHAT_TURN
            && ai.chat.generation_state == GenerationState::Complete)
        || voice_output::request_id(OWNER) == Some(REPLY_OUTPUT_REQUEST)
        || voice_output::request_id(OWNER) == OUTPUT_AT_SUBMIT
        || !matches!(voice_output::status().state,
            voice_output::OutputState::Queued | voice_output::OutputState::Synthesizing
                | voice_output::OutputState::Ready | voice_output::OutputState::Speaking
                | voice_output::OutputState::Buffered)
    {
        return false;
    }
    // Output ownership, not the inference lease, determines this handoff:
    // a workflow can release its lease before its final narration drains.
    // Waiting for that lease would mute the next wake until synthesis ends.
    // The workflow already narrates its own phase. Do not cancel that exact
    // output request, append the acknowledgment to it, or keep discarding new
    // microphone input while it waits for an inference worker. Listening uses
    // the normal playback echo suppression and wake authorization below.
    REPLY_AT = REPLY_LENGTH;
    SYNC_VISIBLE_AT = REPLY_LENGTH;
    REPLY_COMPLETE = true;
    REPLY_OUTPUT_REQUEST = 0;
    clear_wake_command();
    report_timing();
    TURN_TIMING_ACTIVE = false;
    if !listen() {
        recover_reply();
    }
    true
}
// ------------------------=
// FUNC: speak_next
// DESC: Queues a complete sentence or bounded word-aligned segment from the visible response.
// ------------------=
unsafe fn speak_next() -> bool {
    let enabled = crate::runtime::with_runtime(|r| {
        (0..crate::runtime::identity::MAX_SESSIONS)
            .filter_map(|i| r.identity.session_nth(i))
            .find(|s| s.id.0 == OWNER.0 && s.state == SessionState::Active)
            .and_then(|s| r.identity.ai_profile(s.user))
            .map(|p| p.speech_output_enabled)
            .unwrap_or(false)
    })
    .unwrap_or(false);
    if !enabled {
        trace(b"speech output disabled by profile");
        REPLY_AT = REPLY_LENGTH;
        SYNC_VISIBLE_AT = REPLY_LENGTH;
    }
    while REPLY_AT < REPLY_LENGTH && REPLY[REPLY_AT] == b' ' {
        REPLY_AT += 1;
    }
    if REPLY_AT >= REPLY_LENGTH {
        if !REPLY_COMPLETE {
            STATE = State::Thinking;
            return true;
        }
        if voice_output::status().state == voice_output::OutputState::Buffered {
            return voice_output::seal_buffered(OWNER);
        }
        if matches!(
            voice_output::status().state,
            voice_output::OutputState::Queued
                | voice_output::OutputState::Synthesizing
                | voice_output::OutputState::Ready
                | voice_output::OutputState::Speaking
        ) {
            STATE = State::Speaking;
            return true;
        }
        trace(b"reply drained");
        if TURN_TIMING_ACTIVE && timing_snapshot().at(Milestone::FirstAudio).is_some() {
            (&mut *(&raw mut TURN_TIMING))
                .observe(Milestone::Drained, super::qwen::workers::clock_ns());
        }
        report_timing();
        TURN_TIMING_ACTIVE = false;
        SYNC_VISIBLE_AT = REPLY_LENGTH;
        if CONTINUOUS {
            // Finish an in-flight interruption before changing its capture
            // context or releasing its recognition authority.
            if duplex::pending() || duplex::capturing() {STATE=State::Thinking;return true;}
            if voice_input::prepared() {
                // Only the user's explicit wake-only utterance may authorize a later unaddressed segment.
                clear_wake_command();
                return listen();
            }
            let _ = voice_input::prepare();
            STATE = State::Starting;
            trace(b"conversation waiting for recognizer rewarm");
            return true;
        }
        STATE = State::Off;
        (&mut *(&raw mut REPLY)).fill(0);
        return true;
    }
    // Recognition and synthesis contend for native speech workers. Let an
    // admitted interruption finish before submitting another synthesis span.
    if duplex::pending() { return true; }
    let remaining = &(&*(&raw const REPLY))[REPLY_AT..REPLY_LENGTH];
    let count = speech_chunk::next(remaining, REPLY_COMPLETE, REPLY_AT == 0);
    if count == 0 {
        STATE = State::Thinking;
        return true;
    }
    // Compilation and generation narration share this single native output
    // owner. Contention is admission backpressure, not a microphone failure.
    // Do not treat a background phrase as lookahead for this reply.
    let available = matches!(voice_output::status().state,
        voice_output::OutputState::Idle | voice_output::OutputState::Complete
            | voice_output::OutputState::Failed | voice_output::OutputState::Cancelled
            | voice_output::OutputState::Buffered)
        || (REPLY_AT != 0 && voice_output::can_prefetch());
    if !available {
        STATE = State::Thinking;
        return true;
    }
    let Some(cap) = grant(
        OWNER,
        CapabilityType::AudioOutput,
        voice_output::OUTPUT_LEASE_SECONDS,
    ) else {
        trace(b"speech output lease denied");
        return false;
    };
    let start = REPLY_AT;
    let end = REPLY_AT + count;
    let final_chunk = REPLY_COMPLETE && end >= REPLY_LENGTH;
    let submit = if speech_chunk::playback_boundary(&remaining[..count], final_chunk) {
        voice_output::submit_progressive_span
    } else {
        voice_output::submit_span
    };
    if submit(
        OWNER,
        cap,
        &remaining[..count],
        start,
        end,
        final_chunk,
    )
    .is_err()
    {
        trace(b"speech submission rejected");
        retire(cap);
        return false;
    }
    trace(b"speech queued");
    REPLY_OUTPUT_REQUEST = voice_output::request_id(OWNER).unwrap_or(0);
    if TURN_TIMING_ACTIVE {
        (&mut *(&raw mut TURN_TIMING))
            .observe(Milestone::SpeechQueued, super::qwen::workers::clock_ns());
    }
    REPLY_AT += count;
    STATE = State::Speaking;
    true
}
// ------------------------=
// FUNC: refresh_reply
// DESC: Mirrors cumulative visible model output while preserving the already queued speech cursor.
// ------------------=
unsafe fn refresh_reply() {
    super::with_ai_runtime(|ai| {
        REPLY_COMPLETE = ai.chat.generation_state == GenerationState::Complete;
        if let Some(message) = ai
            .chat
            .message(ai.chat.message_count().saturating_sub(1))
            .filter(|m| m.role == ChatRole::Assistant)
        {
            REPLY_LENGTH = 0;
            for &byte in message.text() {
                if REPLY_LENGTH == 16384 {
                    break;
                }
                if byte.is_ascii() {
                    REPLY[REPLY_LENGTH] = if (32..=126).contains(&byte) {
                        byte
                    } else {
                        b' '
                    };
                    REPLY_LENGTH += 1;
                }
            }
        }
    });
    if TURN_TIMING_ACTIVE && REPLY_LENGTH != 0 {
        (&mut *(&raw mut TURN_TIMING))
            .observe(Milestone::FirstText, super::qwen::workers::clock_ns());
        if REPLY_COMPLETE {
            (&mut *(&raw mut TURN_TIMING)).observe(Milestone::GenerationDone, super::qwen::workers::clock_ns());
        }
    }
}
// ------------------------=
// FUNC: speak_visible_reply
// DESC: Starts sentence buffering as visible output arrives, preserving an enabled conversation's listening preference.
// ------------------=
pub fn speak_visible_reply(owner: SecurityIdentity, turn: u64) {
    unsafe {
        if INTERRUPTED_REPLY == Some((owner, turn)) { return; }
        if !matches!(STATE, State::Off | State::Failed | State::Listening) || !active_owner(owner) {
            return;
        }
        if STATE == State::Listening && OWNER != owner {
            return;
        }
        if !super::with_ai_runtime(|ai| ai.chat.turn_id() == turn
            && matches!(ai.chat.generation_state,GenerationState::Running|GenerationState::Complete)) {
            return;
        }
        let continuous = STATE == State::Listening;
        report_timing();
        TURN_TIMING_ACTIVE = false;
        if continuous && INPUT_CAP != 0 {
            (&mut *(&raw mut UTTERANCE)).clear_with_continuation(
                (&*(&raw const NOISE_FLOOR)).threshold(),
                (&*(&raw const NOISE_FLOOR)).continuation_threshold());
            (&mut *(&raw mut RESAMPLER)).clear();
            (&mut *(&raw mut RAW)).fill(0);
            (&mut *(&raw mut MONO)).fill(0);
            (&mut *(&raw mut ECHO)).fill(0);
            (&mut *(&raw mut ECHO_CANCELLER)).clear();
            ECHO_VALID_UNTIL = 0;
            LEVEL = 0;
        }
        OWNER = owner;
        CONTINUOUS = continuous;
        clear_wake_command();
        REPLY_AT = 0;
        REPLY_LENGTH = 0;
        REPLY_COMPLETE = false;
        SYNC_VISIBLE_AT = 0;
        RESTART_LISTENING = false;
        CHAT_TURN = turn;
        REPLY_OUTPUT_REQUEST = 0;
        STATE = State::Thinking;
    }
}

// ------------------------=
// FUNC: renew_capture_authority
// DESC: Extends live DMA and rotates its expiring capability without closing the host microphone stream.
// ------------------=
unsafe fn renew_capture_authority(now: u64) -> bool {
    if INPUT_CAP == 0 {
        return false;
    }
    if now >= CAPABILITY_REPLACE_AT {
        if let Some(next) = grant(
            OWNER,
            CapabilityType::AudioInput,
            CAPTURE_CAPABILITY_SECONDS,
        ) {
            if crate::drivers::audio::renew_capture(OWNER, next) {
                INPUT_CAP = next;
                CAPABILITY_REPLACE_AT = now.saturating_add(CAPTURE_CAPABILITY_REPLACE_NS);
                RENEW_AT = now.saturating_add(1_000_000_000);
                trace(b"capture authority rotated");
                return true;
            }
            retire(next);
        }
        trace(b"capture authority rotation retry");
        RENEW_AT = now.saturating_add(10_000_000);
        return true;
    }
    if crate::drivers::audio::renew_capture(OWNER, INPUT_CAP) {
        RENEW_AT = now.saturating_add(1_000_000_000);
        true
    } else {
        trace(b"capture renewal retry");
        RENEW_AT = now.saturating_add(10_000_000);
        true
    }
}

// ------------------------=
// FUNC: drain_muted_capture
// DESC: Keeps continuous microphone DMA healthy while recognition, inference, and uninterruptible speech own the turn.
// ------------------=
unsafe fn drain_muted_capture() -> bool {
    use crate::runtime::audio::CaptureState;
    if INPUT_CAP == 0 {
        return true;
    }
    let now = super::qwen::workers::clock_ns();
    let Some(status) = crate::drivers::audio::capture_status() else {
        return true;
    };
    if status.state != CaptureState::Recording {
        if matches!(status.state, CaptureState::Overrun | CaptureState::Complete) {
            retire(INPUT_CAP);
            INPUT_CAP = 0;
            CAPABILITY_REPLACE_AT = 0;
            trace(b"muted capture ended; defer reopen");
            return true;
        }
        trace(b"muted capture terminal failure");
        return false;
    }
    if now >= RENEW_AT && !renew_capture_authority(now) {
        return false;
    }
    // Muted input has no consumer. Advance to the hardware boundary rather
    // than consuming one RAW chunk: inference can delay service passes long
    // enough for several chunks to accumulate. Retain DMA and its authority;
    // contention retries on the next pass without blocking the UI thread.
    if crate::drivers::audio::discard_capture_pending(OWNER) == Some(false) {
        return false;
    }
    (&mut *(&raw mut RAW)).fill(0);
    (&mut *(&raw mut MONO)).fill(0);
    LEVEL = 0;
    true
}
// ------------------------=
// FUNC: synchronize_visible_reply
// DESC: Advances presentation at completed word boundaries from the resident playback cursor and promotes prefetched phrases only when hardware begins them.
// ------------------=
unsafe fn synchronize_visible_reply() -> bool {
    let before = SYNC_VISIBLE_AT;
    if TURN_TIMING_ACTIVE && matches!(STATE, State::Thinking | State::Speaking) {
        let first = voice_output::status().first_playback_ns;
        if first != 0
            && timing_snapshot()
                .at(Milestone::SpeechQueued)
                .is_some_and(|queued| first >= queued)
        {
            (&mut *(&raw mut TURN_TIMING)).observe(Milestone::FirstAudio, first);
        }
    }
    if let Some(progress) = voice_output::playback_progress(OWNER) {
        let mut target = progress.content_position.min(REPLY_LENGTH);
        if target < REPLY_LENGTH && !progress.content_boundary {
            while target > SYNC_VISIBLE_AT && !REPLY[target - 1].is_ascii_whitespace() {
                target -= 1;
            }
        }
        SYNC_VISIBLE_AT = SYNC_VISIBLE_AT.max(target);
    } else if voice_output::status().state == voice_output::OutputState::Complete {
        SYNC_VISIBLE_AT = SYNC_VISIBLE_AT.max(REPLY_AT.min(REPLY_LENGTH));
    }
    before != SYNC_VISIBLE_AT
}
// ------------------------=
// FUNC: capture_frame
// DESC: Renews explicit microphone authority and feeds bounded echo-reduced input during listening and spoken replies.
// ------------------=
unsafe fn capture_frame(duplex: bool) -> bool {
    use crate::runtime::audio::CaptureState;
    let now = super::qwen::workers::clock_ns();
    if INPUT_CAP == 0 && CONTINUOUS {
        if now < REOPEN_AT {
            return true;
        }
        if reopen_capture() {
            trace(b"capture recovered");
        } else {
            // A long model poll may consume the recovery window before the
            // next capture poll. Expire only after a real, authorized attempt.
            if REOPEN_DEADLINE != 0 && now >= REOPEN_DEADLINE {
                trace(match REOPEN_FAILURE {
                    1 => b"capture recovery expired grant",
                    2 => b"capture recovery expired open",
                    3 => b"capture recovery expired sample rate",
                    _ => b"capture recovery expired unknown",
                });
                return false;
            }
            if REOPEN_DEADLINE == 0 {
                REOPEN_DEADLINE = now.saturating_add(2_000_000_000);
            }
            REOPEN_AT = now.saturating_add(100_000_000);
        }
        return true;
    }
    let Some(status) = crate::drivers::audio::capture_status() else {
        return true;
    };
    if status.state != CaptureState::Recording {
        // A bounded DMA overrun or expired capture window is not a user mute.
        // Preserve the accepted utterance and retry hardware re-open across the
        // codec reset boundary. Permission/device failures stay fatal.
        if CONTINUOUS && matches!(status.state, CaptureState::Overrun | CaptureState::Complete) {
            retire(INPUT_CAP);
            INPUT_CAP = 0;
            REOPEN_AT = now;
            REOPEN_DEADLINE = now.saturating_add(2_000_000_000);
            trace(if status.state == CaptureState::Overrun {
                b"capture overrun recovery"
            } else {
                b"capture window recovery"
            });
            return true;
        }
        trace(match status.state {
            CaptureState::Idle => b"capture terminal idle",
            CaptureState::Cancelled => b"capture terminal cancelled",
            CaptureState::Denied => b"capture terminal denied",
            CaptureState::DeviceLost => b"capture terminal device-lost",
            _ => b"capture terminal unknown",
        });
        return false;
    }
    if now >= RENEW_AT {
        if !renew_capture_authority(now) {
            return false;
        }
    }
    if CAPTURE_BOUNDARY_PENDING {
        match crate::drivers::audio::discard_capture_pending(OWNER) {
            Some(true) => {
                CAPTURE_BOUNDARY_PENDING = false;
                (&mut *(&raw mut RESAMPLER)).clear();
            }
            Some(false) => return false,
            None => {}
        }
        // A contended adapter must not let old-context FIFO samples become a
        // fresh command. Retry the atomic boundary before accepting any PCM.
        return true;
    }
    // Recognition may finish after the retained following utterance has already
    // ended. Reading here used to erase every later microphone frame, including
    // a fresh wake word. Leave those samples in the existing bounded, authorized
    // capture FIFO until the retained segment is submitted. DMA polling and
    // lease checks continue; device overrun and revocation still fail closed.
    if STATE == State::Recognizing
        && RECOGNITION_CONTEXT_VALID
        && (&*(&raw const UTTERANCE)).state() == VadState::Complete
    {
        return true;
    }
    let count = crate::drivers::audio::read_capture(OWNER, &mut *(&raw mut RAW));
    if count == 0 {
        if STATE != State::Listening {
            CAPTURE_EMPTY_SINCE = now;
            return true;
        }
        if !CAPTURE_EMPTY_REPORTED && now.saturating_sub(CAPTURE_EMPTY_SINCE) >= 1_000_000_000 {
            trace(b"capture recording but no samples 1s");
            CAPTURE_EMPTY_REPORTED = true;
        }
        // A host ADC can report Recording without ever advancing DMA. Do
        // not leave the widget permanently listening to an empty stream.
        if CONTINUOUS && now.saturating_sub(CAPTURE_EMPTY_SINCE) >= 3_000_000_000 {
            if CAPTURE_EMPTY_RETRIES >= 2 { return false; }
            CAPTURE_EMPTY_RETRIES += 1;
            crate::drivers::audio::stop_capture(OWNER);
            retire(INPUT_CAP);
            INPUT_CAP = 0;
            REOPEN_AT = now;
            REOPEN_DEADLINE = now.saturating_add(2_000_000_000);
            clear_captured_turn();
            trace(b"empty microphone stream recovery");
        }
        return true;
    }
    CAPTURE_EMPTY_RETRIES = 0;
    if !CAPTURE_FRAME_SEEN {
        trace(b"capture samples received");
        CAPTURE_FRAME_SEEN = true;
    } else if CAPTURE_EMPTY_REPORTED {
        trace(b"capture samples resumed");
    }
    CAPTURE_EMPTY_SINCE = now;
    CAPTURE_EMPTY_REPORTED = false;
    let (used, n) =
        (&mut *(&raw mut RESAMPLER)).process(&(&*(&raw const RAW))[..count], &mut *(&raw mut MONO));
    if used != count {
        trace(b"capture resampler backpressure");
        return false;
    }
    if voice_output::echo_reference(OWNER, &mut *(&raw mut ECHO)) {
        // Include queued microphone frames and room decay after a spoken span.
        ECHO_VALID_UNTIL = now.saturating_add(800_000_000);
    }
    // Without a playback reference, speaker audio cannot safely authorize a
    // wake. Drain this chunk while keeping DMA and the active reply alive.
    if duplex && now >= ECHO_VALID_UNTIL {
        (&mut *(&raw mut RAW)).fill(0);(&mut *(&raw mut MONO)).fill(0);
        clear_captured_turn();LEVEL=0;
        return crate::drivers::audio::discard_capture_pending(OWNER)!=Some(false);
    }
    if now < ECHO_VALID_UNTIL {
        (&mut *(&raw mut ECHO_CANCELLER)).process(&mut (&mut *(&raw mut MONO))[..n], &*(&raw const ECHO));
    } else {
        (&mut *(&raw mut ECHO)).fill(0);
        (&mut *(&raw mut ECHO_CANCELLER)).clear();
    }
    if !(&*(&raw const NOISE_FLOOR)).ready() {
        // Login audio is output, not an ambient microphone baseline. Keep the
        // DMA drained and the veil visible until the real output cursor stops.
        let playback = crate::drivers::audio::playback_state();
        if playback.as_ref().is_some_and(|state| *state != crate::runtime::audio::PlaybackState::Playing)
        {
            let floor = &mut *(&raw mut NOISE_FLOOR);
            let offset = floor.sample_count();
            let mono = &(&*(&raw const MONO))[..n];
            let prefix = &mut *(&raw mut CALIBRATION_PCM);
            let retain = !duplex && now >= ECHO_VALID_UNTIL;
            #[cfg(all(feature="native-face",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
            let retain = retain && OWNER != LOGIN_OWNER;
            let consumed = floor.push_calibration(mono, retain);
            if retain { prefix[offset..offset + consumed].copy_from_slice(&mono[..consumed]); }
            else { prefix.fill(0); }
            if floor.ready() {
                reset_endpoint();
                let utterance = &mut *(&raw mut UTTERANCE);
                if retain { utterance.push(prefix); }
                prefix.fill(0);
                utterance.push(&mono[consumed..]);
                if utterance.state() == VadState::Speech {
                    UTTERANCE_STARTED_AT = now.max(1);
                }
                trace(b"microphone calibration ready");
                #[cfg(not(test))]
                voice_trace::capture(
                    now,
                    0,
                    (&*(&raw const NOISE_FLOOR)).threshold(),
                    &(&*(&raw const MONO))[..n],
                );
            }
        } else if playback == Some(crate::runtime::audio::PlaybackState::Playing) {
            (&mut *(&raw mut CALIBRATION_PCM)).fill(0);
            NOISE_FLOOR = voice_noise_floor::NoiseFloor::new();
        }
        (&mut *(&raw mut RAW)).fill(0);
        (&mut *(&raw mut MONO)).fill(0);
        LEVEL = 0;
        return true;
    }
    LEVEL = (&*(&raw const MONO))[..n]
        .iter()
        .map(|x| x.unsigned_abs())
        .max()
        .unwrap_or(0);
    // Keep one following utterance during ASR. Once it completes, backpressure
    // leaves further samples in the already bounded native capture FIFO.
    let accept = STATE != State::Recognizing
        || (RECOGNITION_CONTEXT_VALID && (UTTERANCE_STARTED_AT != 0 || now < FOLLOWUP_ONSET_UNTIL));
    if STATE == State::Recognizing
        && UTTERANCE_STARTED_AT == 0
        && FOLLOWUP_ONSET_UNTIL != 0
        && now >= FOLLOWUP_ONSET_UNTIL
    {
        clear_captured_turn();
        FOLLOWUP_ONSET_UNTIL = 0;
    }
    let wake_capture = !duplex && !WAKE_ARMED && now >= ECHO_VALID_UNTIL;
    #[cfg(all(feature="native-face",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
    let wake_capture = wake_capture && OWNER != LOGIN_OWNER;
    (&mut *(&raw mut UTTERANCE)).idle_wake_gate(STATE == State::Listening && wake_capture);
    // Keep the next wake prefix while an unrelated segment is decoded, without
    // enabling idle threshold adaptation during recognition or playback.
    (&mut *(&raw mut UTTERANCE)).wake_prefix_retention(wake_capture);
    let consumed = if accept {
        (&mut *(&raw mut UTTERANCE)).push(&(&*(&raw const MONO))[..n])
    } else {
        n
    };
    let vad = (&*(&raw const UTTERANCE)).state();
    if UTTERANCE_STARTED_AT == 0 && matches!(vad, VadState::Speech | VadState::Complete) {
        UTTERANCE_STARTED_AT = now.max(1);
    }
    if UTTERANCE_ENDED_AT == 0 && vad == VadState::Complete {
        UTTERANCE_ENDED_AT = now.max(1);
    }
    // VAD can finish part way through a driver chunk. Preserve that suffix
    // before clearing MONO so the next command's onset is not silently lost.
    if matches!(STATE, State::Listening | State::Recognizing)
        && vad == VadState::Complete && consumed < n
    {
        HANDOFF_LENGTH = n - consumed;
        (&mut *(&raw mut HANDOFF_PCM))[..HANDOFF_LENGTH]
            .copy_from_slice(&(&*(&raw const MONO))[consumed..n]);
    }
    #[cfg(not(test))]
    {
        static mut LAST_CAPTURE_LOG_NS:u64=0;
        if vad != LAST_VAD_STATE || now.saturating_sub(LAST_CAPTURE_LOG_NS)>=1_000_000_000 {
            LAST_CAPTURE_LOG_NS=now;
            voice_trace::capture(now,match vad {VadState::Waiting=>1,VadState::Speech=>2,VadState::Complete=>3,VadState::NoSpeech=>4,VadState::Limit=>5,VadState::Cancelled=>6},
                (&*(&raw const UTTERANCE)).onset_threshold(),&(&*(&raw const MONO))[..n]);
        }
    }
    if vad != LAST_VAD_STATE {
        trace(match vad {
            VadState::Waiting => b"vad waiting",
            VadState::Speech => b"vad speech onset",
            VadState::Complete => b"vad utterance complete",
            VadState::NoSpeech => b"vad no speech limit",
            VadState::Limit => b"vad sample limit",
            VadState::Cancelled => b"vad cancelled",
        });
        LAST_VAD_STATE = vad;
    }
    (&mut *(&raw mut RAW)).fill(0);
    (&mut *(&raw mut MONO)).fill(0);
    if duplex
        && matches!(
            (&*(&raw const UTTERANCE)).state(),
            VadState::NoSpeech | VadState::Limit
        )
    {
        (&mut *(&raw mut UTTERANCE)).clear_with_continuation(
            (&*(&raw const NOISE_FLOOR)).threshold(),
            (&*(&raw const NOISE_FLOOR)).continuation_threshold());
    }
    true
}
// ------------------------=
// FUNC: poll
// DESC: Advances bounded capture, native recognition, Hermes, and speech states without decoding on the UI thread.
// ------------------=
pub fn poll() -> bool {
    unsafe {
        let previous_phase=phase();
        let phase_changed=LAST_PHASE!=Some(previous_phase);
        record_phase();
        let previous = STATE;
        let was_waiting_for_pause = waiting_for_pause();
        let was_calibrating = calibrating();
        let mut presentation_changed = synchronize_visible_reply();
        if matches!(STATE, State::Off | State::Failed) {
            return phase_changed;
        }
        if STATE != State::Stopping && !active_owner(OWNER) {
            trace(b"conversation stopped inactive owner");
            stop(OWNER);
        }
        if STATE == State::Recognizing
            && RECOGNITION_CONTEXT_VALID
            && (configured_wake_word(OWNER) != RECOGNITION_WORD
                || super::with_ai_runtime(|ai| {
                    ai.chat.selected_model() != RECOGNITION_MODEL
                        || (RECOGNITION_MODEL_WAS_READY && !ai.chat.selected_model_ready())
                        || (ai.chat.generation_state == GenerationState::Running && ai.app_turn_owner().is_none())
                }))
        {
            RECOGNITION_CONTEXT_VALID = false;
            RECOGNITION_WAKE_AUTHORIZED = false;
            CAPTURE_BOUNDARY_PENDING = true;
            clear_wake_command();
            clear_captured_turn();
            trace(b"recognition context changed; pending audio erased");
        }
        if WAKE_ARMED
            && (configured_wake_word(OWNER) != WAKE_ARMED_WORD
                || super::with_ai_runtime(|ai| {
                    ai.chat.selected_model() != WAKE_ARMED_MODEL
                        || !ai.chat.selected_model_ready()
                        || (ai.chat.generation_state == GenerationState::Running && ai.app_turn_owner().is_none())
                }))
        {
            clear_wake_command();
            trace(b"wake command revoked by context change");
        }
        if matches!(STATE, State::Thinking | State::Speaking) {
            let (turn, generation) = super::with_ai_runtime(|ai|
                (ai.chat.turn_id(), ai.chat.generation_state));
            if turn != CHAT_TURN {
                trace(b"conversation recovering replaced turn");
                recover_replaced_turn();
            } else if matches!(generation, GenerationState::Failed
                | GenerationState::Cancelled | GenerationState::ContextFull) {
                trace(b"conversation recovering failed turn");
                recover_reply();
            }
        }
        presentation_changed |= resume_background_listening();
        // Recognition retains one following utterance. During a reply a
        // separate bounded recognizer admits only an addressed interruption.
        let narration_playing = voice_output::playback_active(OWNER);
        if STATE == State::Recognizing && !capture_frame(narration_playing) {
            trace(b"conversation stopped recognition capture");
            stop(OWNER);
            return true;
        }
        if matches!(STATE,State::Thinking|State::Speaking) && duplex::poll(narration_playing) {
            return true;
        }
        if STATE == State::Submitting
            && !drain_muted_capture()
        {
            trace(b"conversation stopped muted capture");
            stop(OWNER);
            return true;
        }
        match STATE {
            State::Starting => {
                if voice_input::prepare_failed() {
                    if !voice_input::recover_engine() {
                        stop(OWNER);
                        STATE = State::Failed;
                        trace(b"speech recovery limit reached");
                    }
                } else if ready() {
                    if listen() {
                        trace(b"conversation listening after warmup");
                    } else {
                        STATE = State::Failed;
                        trace(b"capture failed after warmup");
                    }
                } else {
                    let _ = voice_input::prepare();
                }
            }
            State::Listening => {
                if WAKE_ARMED
                    && super::qwen::workers::clock_ns() >= WAKE_ARMED_UNTIL
                    && (UTTERANCE_STARTED_AT == 0 || UTTERANCE_STARTED_AT >= WAKE_ARMED_UNTIL)
                {
                    clear_wake_command();
                    trace(b"wake command window expired");
                }
                if (&*(&raw const UTTERANCE)).state() != VadState::Complete
                    && !capture_frame(narration_playing)
                {
                    trace(b"conversation stopped capture frame");
                    stop(OWNER);
                    return true;
                }
                match (&*(&raw const UTTERANCE)).state() {
                    VadState::Complete => {
                        // Recognition receives separate bounded authority; the
                        // same capture stream retains one following utterance.
                        RECOGNIZE_CAP = grant(
                            OWNER,
                            CapabilityType::AudioInput,
                            CAPTURE_CAPABILITY_SECONDS,
                        )
                        .unwrap_or(0);
                        let submitted = (&*(&raw const UTTERANCE))
                            .speech()
                            .map(|pcm| voice_input::submit(OWNER, RECOGNIZE_CAP, pcm).is_ok())
                            .unwrap_or(false);
                        if submitted {
                            report_timing();
                            (&mut *(&raw mut TURN_TIMING)).begin(UTTERANCE_ENDED_AT);
                            if UTTERANCE_STARTED_AT != 0 {
                                (&mut *(&raw mut TURN_TIMING)).observe(Milestone::CaptureStarted, UTTERANCE_STARTED_AT);
                            }
                            TURN_TIMING_ACTIVE = true;
                        }
                        RECOGNITION_MODEL = super::with_ai_runtime(|ai| ai.chat.selected_model());
                        RECOGNITION_WORD = configured_wake_word(OWNER);
                        RECOGNITION_CONTEXT_VALID = submitted;
                        RECOGNITION_MODEL_WAS_READY =
                            super::with_ai_runtime(|ai| ai.chat.selected_model_ready());
                        RECOGNITION_WAKE_AUTHORIZED = WAKE_ARMED
                            && UTTERANCE_STARTED_AT != 0
                            && UTTERANCE_STARTED_AT < WAKE_ARMED_UNTIL;
                        FOLLOWUP_ONSET_UNTIL =
                            super::qwen::workers::clock_ns().saturating_add(WAKE_COMMAND_WINDOW_NS);
                        if submitted && !narration_playing && super::qwen::workers::clock_ns() >= ECHO_VALID_UNTIL {
                            (&mut *(&raw mut UTTERANCE)).begin_command_handoff();
                        } else {
                            (&mut *(&raw mut UTTERANCE)).clear_with_continuation(
                                (&*(&raw const NOISE_FLOOR)).threshold(),
                                (&*(&raw const NOISE_FLOOR)).continuation_threshold());
                        }
                        UTTERANCE_STARTED_AT = 0;
                        UTTERANCE_ENDED_AT = 0;
                        LAST_VAD_STATE = VadState::Waiting;
                        if submitted && HANDOFF_LENGTH != 0 {
                            (&mut *(&raw mut UTTERANCE))
                                .push(&(&*(&raw const HANDOFF_PCM))[..HANDOFF_LENGTH]);
                            if (&*(&raw const UTTERANCE)).state() == VadState::Speech {
                                UTTERANCE_STARTED_AT = super::qwen::workers::clock_ns().max(1);
                            }
                        }
                        (&mut *(&raw mut HANDOFF_PCM)).fill(0);
                        HANDOFF_LENGTH = 0;
                        LEVEL = 0;
                        if submitted {
                            trace(b"recognition queued");
                            STATE = State::Recognizing;
                        } else {
                            trace(b"conversation stopped recognition submit");
                            stop(OWNER);
                        }
                    }
                    VadState::NoSpeech => {
                        clear_wake_command();
                        clear_captured_turn();
                    }
                    VadState::Limit => {
                        clear_wake_command();
                        let now = super::qwen::workers::clock_ns();
                        if LIMIT_WAIT_SINCE == 0 { LIMIT_WAIT_SINCE = now.max(1); }
                        // Cold ADC gain can settle above the startup floor. The
                        // rejected utterance is already erased; retaining its
                        // old gate forever makes Stop the only way to recover.
                        // Recalibrate fresh samples after a bounded pause wait,
                        // preserving permission and requiring a new wake word.
                        if now.saturating_sub(LIMIT_WAIT_SINCE) >= 3_000_000_000 {
                            NOISE_FLOOR = voice_noise_floor::NoiseFloor::new();
                            reset_listening_state();
                            CAPTURE_BOUNDARY_PENDING = true;
                            trace(b"overlong capture recovery; recalibrating microphone");
                        }
                    }
                    _ => {}
                }
            }
            State::Recognizing => match voice_input::status().state {
                voice_input::InputState::Ready => {
                    (&mut *(&raw mut TURN_TIMING)).observe(Milestone::RecognitionReady, super::qwen::workers::clock_ns());
                    let result = voice_input::take(OWNER, &mut *(&raw mut TRANSCRIPT));
                    let result_was_empty = matches!(&result, Ok(0));
                    let result_failed = result.is_err();
                    retire(RECOGNIZE_CAP);
                    RECOGNIZE_CAP = 0;
                    if result_failed {
                        (&mut *(&raw mut TRANSCRIPT)).fill(0);
                        stop(OWNER);
                        STATE = State::Failed;
                        trace(b"recognition result authority failed");
                        return true;
                    }
                    #[cfg(all(feature="native-face",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
                    if OWNER==LOGIN_OWNER {
                        if let (Some(account),Ok(length))=(LOGIN_USER,result) {
                            if crate::runtime::face_login::greeting(&(&*core::ptr::addr_of!(TRANSCRIPT))[..length]) {
                                let _=crate::runtime::face_setup_host::start_login(crate::runtime::identity::StableId(account));
                            }
                        }
                        (&mut *core::ptr::addr_of_mut!(TRANSCRIPT)).fill(0);
                        clear_captured_turn();reset_listening_state();return true;
                    }
                    if !RECOGNITION_CONTEXT_VALID {
                        (&mut *(&raw mut TRANSCRIPT)).fill(0);
                        clear_captured_turn();
                        resume_captured_turn();
                        return true;
                    }
                    if let Ok(n) = result {
                        let transcript=&(&*(&raw const TRANSCRIPT))[..n];
                        if addressed_stop_with_echo(transcript, &(&*(&raw const REPLY))[..REPLY_LENGTH], configured_wake_word(OWNER),configured_interrupt(OWNER)) {
                            stop_spoken_reply(); (&mut *(&raw mut TRANSCRIPT)).fill(0); return true;
                        }
                        if playback_transcript(transcript) {
                            (&mut *(&raw mut TRANSCRIPT)).fill(0); clear_captured_turn(); resume_captured_turn();
                            trace(b"recognized playback fragment discarded"); return true;
                        }
                    }
                    let mut command = None;
                    let mut wake_only = false;
                    let mut unaddressed = false;
                    if let Ok(n) = result {
                        if n != 0 {
                            match wake_word::classify(
                                &(&*(&raw const TRANSCRIPT))[..n],
                                configured_wake_word(OWNER),
                            ) {
                                wake_word::Match::Absent if RECOGNITION_WAKE_AUTHORIZED => {
                                    command = Some((0, n))
                                }
                                wake_word::Match::Absent => unaddressed = true,
                                wake_word::Match::WakeOnly => wake_only = true,
                                wake_word::Match::Command { start } => {
                                    command = Some((
                                        start,
                                        wake_word::deduplicated_command_end(
                                            &(&*(&raw const TRANSCRIPT))[..n],
                                            configured_wake_word(OWNER),
                                            start,
                                        ),
                                    ));
                                }
                            }
                        }
                    }
                    if command.is_some_and(|(start,end)| stop_speech_command(&(&*(&raw const TRANSCRIPT))[start..end],configured_interrupt(OWNER))) {
                        stop_spoken_reply();
                        (&mut *(&raw mut TRANSCRIPT)).fill(0);
                        return true;
                    }
                    let queued = command
                        .map(|(start, end)| {
                            clear_wake_command();
                            queue_command(&(&*(&raw const TRANSCRIPT))[start..end])
                        })
                        .unwrap_or(false);
                    (&mut *(&raw mut TRANSCRIPT)).fill(0);
                    if queued {
                        (&mut *(&raw mut TURN_TIMING))
                            .observe(Milestone::Transcript, super::qwen::workers::clock_ns());
                        clear_captured_turn();
                        RECOGNITION_CONTEXT_VALID = false;
                        RECOGNITION_WAKE_AUTHORIZED = false;
                        trace(b"transcript ready");
                        STATE = if submit_pending_transcript() {
                            trace(b"transcript submitted");
                            State::Thinking
                        } else {
                            State::Submitting
                        };
                    } else if wake_only {
                        if matches!(
                            (&*(&raw const UTTERANCE)).state(),
                            VadState::Limit | VadState::NoSpeech
                        ) {
                            clear_wake_command();
                        } else {
                            arm_explicit_wake();
                        }
                        trace(b"wake phrase armed command capture");
                        resume_captured_turn();
                    } else if unaddressed {
                        trace(b"unaddressed speech ignored");
                        resume_captured_turn();
                    } else {
                        trace(match (result_was_empty, result_failed) {
                            (true, _) => b"recognition returned empty transcript",
                            (_, true) => b"recognition result take failed",
                            _ => b"transcript rejected by chat state",
                        });
                        clear_wake_command();
                        resume_captured_turn();
                    }
                }
                voice_input::InputState::Failed | voice_input::InputState::Cancelled => {
                    let status = voice_input::status();
                    trace(if status.state == voice_input::InputState::Cancelled {
                        b"recognition cancelled"
                    } else {
                        match status.error {
                            1 => b"recognition invalid request",
                            2 => b"recognition deadline or cancellation",
                            3 => b"recognition model initialization failed",
                            4 => b"recognition decode failed",
                            5 => b"recognition no hypothesis",
                            6 => b"recognition transcript overflow",
                            7 => b"recognition engine fatal state",
                            _ => b"recognition provider failure",
                        }
                    });
                    retire(RECOGNIZE_CAP);
                    RECOGNIZE_CAP = 0;
                    // Empty/oversized hypotheses are failed utterances, not failed
                    // microphone devices. Discard them without cycling host DMA.
                    // Cancellation and revoked authority never obtain a fresh
                    // lease. Provider failures use bounded engine recovery.
                    if status.state == voice_input::InputState::Failed
                        && matches!(status.error, 2 | 5 | 6)
                    {
                        if matches!(status.error, 2 | 6) {
                            (&mut *(&raw mut TRANSCRIPT)).fill(0);
                            clear_wake_command();
                            clear_captured_turn();
                        }
                        if !RECOGNITION_CONTEXT_VALID {
                            clear_captured_turn();
                        }
                        resume_captured_turn();
                    } else if status.state == voice_input::InputState::Failed
                        && matches!(status.error, 3 | 4 | 7) {
                        recover_reply();
                    } else {
                        stop(OWNER);
                        STATE = State::Failed;
                    }
                }
                _ => {}
            },
            State::Submitting => {
                if !pending_prompt_valid() {
                    clear_pending_prompt(true);
                    clear_wake_command();
                    clear_captured_turn();
                    resume_captured_turn();
                    trace(b"queued transcript expired or context changed");
                } else if submit_pending_transcript() {
                    STATE = State::Thinking;
                }
            }
            State::Thinking => {
                if super::with_ai_runtime(|ai| ai.chat.turn_id() != CHAT_TURN) {
                    recover_replaced_turn();
                    return true;
                }
                let generation = super::with_ai_runtime(|ai| ai.chat.generation_state);
                if matches!(
                    generation,
                    GenerationState::Running | GenerationState::Complete
                ) {
                    refresh_reply();
                    if !speak_next() {
                        recover_reply();
                    }
                } else if matches!(
                    generation,
                    GenerationState::Failed
                        | GenerationState::Cancelled
                        | GenerationState::ContextFull
                ) {
                    recover_reply();
                }
            }
            State::Speaking => match voice_output::status().state {
                voice_output::OutputState::Complete => {
                    presentation_changed |= synchronize_visible_reply();
                    refresh_reply();
                    if !speak_next() {
                        recover_reply();
                    }
                }
                voice_output::OutputState::Buffered => {
                    refresh_reply();
                    if !speak_next() {
                        recover_reply();
                    }
                }
                voice_output::OutputState::Speaking if voice_output::can_prefetch() => {
                    refresh_reply();
                    if !speak_next() {
                        recover_reply();
                    }
                }
                voice_output::OutputState::Failed | voice_output::OutputState::Cancelled => {
                    trace(b"speech output failed or cancelled");
                    recover_reply();
                }
                _ => {}
            },
            State::Stopping => {
                if !matches!(
                    voice_input::status().state,
                    voice_input::InputState::Queued | voice_input::InputState::Recognizing
                ) && (!(STOP_ALL_OUTPUT || voice_output::request_id(OWNER) == Some(REPLY_OUTPUT_REQUEST)) || !matches!(
                    voice_output::status().state,
                    voice_output::OutputState::Queued
                        | voice_output::OutputState::Synthesizing
                        | voice_output::OutputState::Ready
                        | voice_output::OutputState::Speaking
                        | voice_output::OutputState::Buffered
                )) {
                    STATE = State::Off;
                    if RESTART_LISTENING {
                        RESTART_LISTENING = false;
                        if !active_owner(OWNER) || !voice_input::recover_engine() || !start(OWNER) {
                            STATE = State::Failed;
                        }
                    }
                }
            }
            _ => {}
        }
        presentation_changed |= synchronize_visible_reply();
        report_timing();
        record_phase();
        STATE != previous
            || phase_changed
            || phase()!=previous_phase
            || presentation_changed
            || was_waiting_for_pause != waiting_for_pause()
            || was_calibrating != calibrating()
    }
}

#[cfg(test)]
#[test]
// ------------------------=
// FUNC: speech_stop_requires_a_complete_control_request
// DESC: Rejects ordinary questions, negation and application stop commands.
// ------------------=
fn speech_stop_requires_a_complete_control_request() {
    for command in [b"STOP!" as &[u8], b"please stop.", b"Stop speaking", b"stop talking"] { assert!(stop_speech_command(command,None)); }
    for command in [b"do not stop" as &[u8], b"don't stop", b"what does stop mean?", b"stop the browser", b"stopwatch"] { assert!(!stop_speech_command(command,None)); }
}

#[cfg(test)]
#[test]
// ------------------------=
// FUNC: mixed_stop_and_playback_fragments
// DESC: Exercises echo-prefixed and suffixed stop requests while rejecting spoken instructions and unrelated speech.
// ------------------=
fn mixed_stop_and_playback_fragments() {
    let reply=b"Here is the next phrase of the response. Say Infinity stop to interrupt.";
    for input in [b"the next phrase Infinity stop" as &[u8],b"Infinity stop the response",b"the next phrase Infinity please stop the response",b"Infinity STOP!"] {
        assert!(addressed_stop_with_echo(input,b"Here is the next phrase of the response.",WakeWord::Infinity,None),"{:?}",input);
    }
    for input in [b"Say Infinity stop to interrupt" as &[u8],b"don't Infinity stop",b"Infinity stop the browser",b"Computer stop",b"Infinity what does stop mean"] {
        assert!(!addressed_stop_with_echo(input,reply,WakeWord::Infinity,None));
    }
    assert!(reply_fragment(b"NEXT phrase of the response!",reply));
    assert!(!reply_fragment(b"next phrase of the browser",reply));
}
