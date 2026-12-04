//! One local generation job, owned by the AI service and advanced cooperatively.
use super::{
    gguf::{Error, Model},
    tokenizer::{Entry, Tokenizer},
    transformer::{Engine, Progress, Weights, CONTEXT, KV_FLOATS, WORK_FLOATS},
};
pub struct Service {
    spare: &'static mut [u8],
    ministral: bool,
    hermes: bool,
    engine: Engine<'static, 'static>,
    tokenizer: Tokenizer<'static, 'static>,
    prompt: [u32; CONTEXT],
    prompt_count: usize,
    consumed: usize,
    output: [u8; 16384],
    output_count: usize,
    generated: usize,
    busy: bool,
    priming: bool,
    completed: bool,
    stop_reason: StopReason,
    desktop_context: bool,
    preferences_key: Option<u64>,
    tool_grammar: Option<fn(&[u8], bool) -> bool>,
    decision_grammar: Option<fn(&[u8], bool) -> bool>,
    turn_start: usize,
    turn_desktop_context: bool,
    personal_context: [u8; 1792],
    personal_context_len: usize,
    profile_len: usize,
    pub reused_tokens: usize,
    pub prefill_tokens: usize,
    pub allocated_bytes: usize,
    worker_start: [u64; 3],
}
pub struct Conversation {
    prompt: [u32; CONTEXT],
    count: usize,
    desktop_context: bool,
    preferences_key: Option<u64>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InferenceProgress {
    pub prompt_tokens: usize,
    pub processed_tokens: usize,
    pub generated_tokens: usize,
    pub output_bytes: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubmissionKind { Conversation, ApplicationSource, ApplicationContinuation }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopReason { None, EndToken, ContextLimit, OutputLimit, Cancelled }

impl StopReason {
    // ------------------------=
    // FUNC: permits_source_continuation
    // DESC: Allows bounded source recovery only for normal end or capacity boundaries, never cancellation or an inference error.
    // ------------------=
    pub const fn permits_source_continuation(self) -> bool {
        matches!(self, Self::EndToken | Self::ContextLimit | Self::OutputLimit)
    }
}

// ------------------------=
// FUNC: submission_fits
// DESC: Reserves a bounded source-rewrite budget plus an end token without changing the conversation context or ordinary chat policy.
// ------------------=
pub fn submission_fits(prompt_tokens:usize,kind:SubmissionKind)->bool {
    let reserve=match kind {SubmissionKind::Conversation=>0,SubmissionKind::ApplicationSource=>1536,
        SubmissionKind::ApplicationContinuation=>256};
    prompt_tokens.checked_add(reserve).is_some_and(|total|total<CONTEXT)
}
impl Service {
    // ------------------------=
    // FUNC: progress
    // DESC: Reports actual inference work independently of generated prose for UI checkpoints and behavioral diagnostics.
    // ------------------=
    pub fn progress(&self) -> InferenceProgress {
        let prompt_tokens = self.prompt_count.saturating_sub(self.generated);
        InferenceProgress { prompt_tokens, processed_tokens: self.consumed.min(prompt_tokens),
            generated_tokens: self.generated, output_bytes: self.output_count }
    }
    // ------------------------=
    // FUNC: suspend_conversation
    // DESC: Retains idle desktop tokens while an isolated app turn temporarily borrows this model's cache.
    // ------------------=
    pub fn suspend_conversation(&mut self) -> Option<Conversation> {
        self.interrupt_priming();
        if self.busy {
            return None;
        }
        let saved = Conversation {
            prompt: self.prompt,
            count: self.prompt_count,
            desktop_context: self.desktop_context,
            preferences_key: self.preferences_key,
        };
        self.clear_conversation();
        Some(saved)
    }

    // ------------------------=
    // FUNC: restore_conversation
    // DESC: Restores trusted token history and rebuilds its KV prefix on the next desktop turn, excluding app data.
    // ------------------=
    pub fn restore_conversation(&mut self, saved: Conversation) {
        self.clear_conversation();
        self.prompt = saved.prompt;
        self.prompt_count = saved.count;
        self.desktop_context = saved.desktop_context;
        self.preferences_key = saved.preferences_key;
    }

    // ------------------------=
    // FUNC: load
    // DESC: Verifies the pinned artifact before binding an exclusively owned boot-reserved arena.
    // ------------------=
    pub fn load(bytes: &'static [u8], arena: &'static mut [u8]) -> Result<Self, Error> {
        Self::load_checked(bytes, arena, false)
    }
    // ------------------------=
    // FUNC: load_hermes
    // DESC: Loads Hermes through its dedicated pinned-artifact entry point.
    // ------------------=
    pub fn load_hermes(bytes: &'static [u8], arena: &'static mut [u8]) -> Result<Self, Error> {
        Self::load_checked(bytes, arena, true)
    }
    // ------------------------=
    // FUNC: load_checked
    // DESC: Binds isolated persistent model memory after exact artifact validation.
    // ------------------=
    fn load_checked(
        bytes: &'static [u8],
        arena: &'static mut [u8],
        hermes: bool,
    ) -> Result<Self, Error> {
        use sha2::{Digest, Sha256};
        let ministral = bytes.len() == 2_147_023_008;
        let expected = if hermes {
            [
                0x91, 0x77, 0x6f, 0xe0, 0xf6, 0xcd, 0x74, 0x83, 0xd9, 0xd5, 0xe0, 0x61, 0x62, 0xfd,
                0xd1, 0xf8, 0xf0, 0x26, 0x2c, 0x15, 0xce, 0xd2, 0x69, 0x79, 0x1b, 0x4d, 0x96, 0xa6,
                0x55, 0xe8, 0xa5, 0xa2,
            ]
        } else if ministral {
            [
                0x9e, 0xd1, 0x50, 0xd4, 0x36, 0x7e, 0x68, 0xdf, 0x0a, 0xc8, 0xe1, 0x54, 0x0f, 0x6d,
                0xdc, 0x65, 0xb4, 0x2d, 0x0e, 0xe2, 0x63, 0x78, 0x32, 0x9d, 0x1e, 0xcb, 0xca, 0x60,
                0xf9, 0x3f, 0xc5, 0xf8,
            ]
        } else {
            return Err(Error::Unsupported);
        };
        if (hermes && bytes.len() != 2_019_373_888)
            || (!hermes && !ministral)
            || Sha256::digest(bytes).as_slice() != expected
        {
            return Err(Error::Format);
        }
        let model = Model::parse(bytes)?;
        let weights = if hermes {
            Weights::load_hermes(model)?
        } else {
            Weights::load(model)?
        };
        let count = |key| -> Result<usize, Error> {
            let (kind, mut values) = model.metadata(key)?;
            if kind != 9 || values.u32()? != 8 {
                return Err(Error::Format);
            }
            usize::try_from(values.u64()?).map_err(|_| Error::Overflow)
        };
        let tokens = count(b"tokenizer.ggml.tokens")?;
        let merges = count(b"tokenizer.ggml.merges")?;
        let floats = KV_FLOATS + WORK_FLOATS;
        let required = floats
            .checked_mul(4)
            .and_then(|n| n.checked_add((tokens + merges) * core::mem::size_of::<Entry>()))
            .ok_or(Error::Overflow)?;
        if arena.len() < ((required + 15) & !15) || arena.as_ptr() as usize % 16 != 0 {
            return Err(Error::Format);
        }
        // Initialization occurs once at boot, never in generation or paint paths.
        arena[..floats * 4].fill(0);
        let arena_bytes = arena.len();
        let (arena, spare) = arena.split_at_mut((required + 15) & !15);
        let pointer = arena.as_mut_ptr();
        // SAFETY: arena is exclusively owned for the service lifetime; the checked
        // regions are aligned, disjoint, and remain inside this boot allocation.
        let kv = unsafe { core::slice::from_raw_parts_mut(pointer.cast::<f32>(), KV_FLOATS) };
        let work = unsafe {
            core::slice::from_raw_parts_mut(pointer.add(KV_FLOATS * 4).cast::<f32>(), WORK_FLOATS)
        };
        let entries = unsafe { pointer.add(floats * 4).cast::<Entry<'static>>() };
        for i in 0..tokens + merges {
            unsafe {
                entries.add(i).write(super::tokenizer::EMPTY);
            }
        }
        let vocabulary = unsafe { core::slice::from_raw_parts_mut(entries, tokens) };
        let merge_index = unsafe { core::slice::from_raw_parts_mut(entries.add(tokens), merges) };
        let tokenizer = Tokenizer::load(model, vocabulary, merge_index)?;
        let engine = Engine::new(weights, kv, work)?;
        Ok(Self::from_engine(ministral, hermes, engine, tokenizer, spare, bytes.len() + arena_bytes))
    }
    // ------------------------=
    // FUNC: from_engine
    // DESC: Initializes a private generation state over an exclusively owned engine.
    // ------------------=
    fn from_engine(ministral: bool, hermes: bool, engine: Engine<'static, 'static>, tokenizer: Tokenizer<'static, 'static>, spare: &'static mut [u8], allocated: usize) -> Self {
        Self {
            spare,
            ministral,
            hermes,
            engine,
            tokenizer,
            prompt: [0; CONTEXT],
            prompt_count: 0,
            consumed: 0,
            output: [0; 16384],
            output_count: 0,
            generated: 0,
            busy: false,
            priming: false,
            completed: false,
            stop_reason: StopReason::None,
            desktop_context: false,
            preferences_key: None,
            tool_grammar: None,
            decision_grammar: None,
            turn_start: 0,
            turn_desktop_context: false,
            personal_context: [0; 1792],
            personal_context_len: 0,
            profile_len: 0,
            reused_tokens: 0,
            prefill_tokens: 0,
            allocated_bytes: allocated + core::mem::size_of::<Self>(),
            worker_start: [0; 3],
        }
    }
    // ------------------------=
    // FUNC: child_engine
    // DESC: Shares verified weights and token indexes while carving a private cache from the unused model allocation.
    // ------------------=
    pub(crate) fn child_engine(&mut self) -> Option<Self> {
        const CACHE: usize = super::transformer::LAYERS * 768 * super::transformer::KV_WIDTH * 2;
        const BYTES: usize = (CACHE + WORK_FLOATS) * 4;
        if self.spare.len() < BYTES { return None; }
        let (arena, remaining) = core::mem::take(&mut self.spare).split_at_mut(BYTES);
        self.spare = remaining;
        // The parent allocation and split boundaries are aligned; each child permanently owns a disjoint region.
        let floats = unsafe { core::slice::from_raw_parts_mut(arena.as_mut_ptr().cast::<f32>(), BYTES / 4) };
        let (kv, work) = floats.split_at_mut(CACHE);
        let engine = Engine::new(self.engine.weights, kv, work).ok()?;
        Some(Self::from_engine(self.ministral, self.hermes, engine, self.tokenizer, &mut [], BYTES))
    }
    // ------------------------=
    // FUNC: uncertain_spoken_name
    // DESC: Flags an isolated name the recognizer capitalized but the model can only spell in small fragments.
    // ------------------=
    pub(crate) fn uncertain_spoken_name(&self, transcript: &[u8]) -> Option<core::ops::Range<usize>> {
        let mut offset = 0;
        for word in transcript.split(|byte| !byte.is_ascii_alphabetic()) {
            let start = offset;
            offset += word.len() + 1;
            if !(7..=48).contains(&word.len()) || !word[0].is_ascii_uppercase()
                || !word[1..].iter().all(u8::is_ascii_lowercase) {
                continue;
            }
            let mut spelling = [b' '; 49];
            spelling[1..=word.len()].copy_from_slice(word);
            spelling.make_ascii_lowercase();
            let mut tokens = [0; 50];
            let text = core::str::from_utf8(&spelling[..=word.len()]).ok()?;
            if self.tokenizer.encode(text, &mut tokens).ok()? >= 4
                && !transcript[offset.min(transcript.len())..].split(|byte| !byte.is_ascii_alphabetic())
                    .any(|other| other.eq_ignore_ascii_case(word)) {
                return Some(start..start + word.len());
            }
        }
        None
    }
    // ------------------------=
    // FUNC: set_tool_grammar
    // DESC: Attaches the owner's registered protocol grammar without coupling inference to desktop services.
    // ------------------=
    pub fn set_tool_grammar(&mut self, grammar: fn(&[u8], bool) -> bool) {
        self.tool_grammar = Some(grammar);
    }
    // ------------------------=
    // FUNC: constrain_decision
    // DESC: Bounds only an explicitly admitted classification turn to its typed outcomes before any output is generated.
    // ------------------=
    pub fn constrain_decision(&mut self,grammar:fn(&[u8],bool)->bool)->bool {
        if !self.busy || self.generated!=0 || self.output_count!=0 {return false;}
        self.decision_grammar=Some(grammar);true
    }
    // ------------------------=
    // FUNC: submit_personal
    // DESC: Inserts selected personal facts only when changed; identical facts remain in the retained KV history instead of being prefetched every turn.
    // ------------------=
    pub fn submit_personal(&mut self, text: &[u8], context: &[u8], tools: Option<&[u8]>) -> Result<(), Error> {
        self.submit_recalled(text, context, &[], tools)
    }
    // ------------------------=
    // FUNC: submit_recalled
    // DESC: Reuses the primed profile and retained recall independently; changed facts enter only the user turn.
    // ------------------=
    pub fn submit_recalled(&mut self, text: &[u8], profile: &[u8], facts: &[u8], tools: Option<&[u8]>) -> Result<(), Error> {
        let size = profile.len().checked_add(facts.len()).ok_or(Error::Overflow)?;
        if size > self.personal_context.len() { return Err(Error::Overflow); }
        let previous = &self.personal_context[..self.personal_context_len];
        let (old_profile, old_facts) = previous.split_at(self.profile_len);
        let mut prompt = [0u8; 8192];
        let mut used = 0usize;
        for part in [if profile == old_profile { &[] } else { profile },
                     if facts == old_facts { &[] } else { facts }, text] {
            let end = used.checked_add(part.len()).ok_or(Error::Overflow)?;
            prompt.get_mut(used..end).ok_or(Error::Overflow)?.copy_from_slice(part);
            used = end;
        }
        match tools { Some(prefix) => self.submit_desktop(&prompt[..used],prefix)?, None => self.submit(&prompt[..used])? }
        self.personal_context.fill(0);
        self.personal_context[..profile.len()].copy_from_slice(profile);
        self.personal_context[profile.len()..size].copy_from_slice(facts);
        self.personal_context_len = size;
        self.profile_len = profile.len();
        Ok(())
    }
    // ------------------------=
    // FUNC: submit_desktop
    // DESC: Retains the tool instructions in the conversation prefix instead of re-encoding them on every request.
    // ------------------=
    pub fn submit_desktop(&mut self, text: &[u8], prefix: &[u8]) -> Result<(), Error> {
        if self.desktop_context {
            return self.submit(text);
        }
        let mut prompt = [0; 8192];
        if text.is_empty()
            || prefix.len() > prompt.len()
            || text.len() > prompt.len() - prefix.len()
        {
            return Err(Error::Overflow);
        }
        prompt[..prefix.len()].copy_from_slice(prefix);
        prompt[prefix.len()..prefix.len() + text.len()].copy_from_slice(text);
        self.submit(&prompt[..prefix.len() + text.len()])?;
        self.desktop_context = true;
        Ok(())
    }

    // ------------------------=
    // FUNC: submit
    // DESC: Formats an explicit non-thinking user turn and schedules native generation.
    // ------------------=
    pub fn submit(&mut self, text: &[u8]) -> Result<(), Error> {
        self.submit_with_kind(text,SubmissionKind::Conversation)
    }

    // ------------------------=
    // FUNC: submit_with_kind
    // DESC: Admits a typed inference purpose only when its complete tokenized prompt leaves the required output budget.
    // ------------------=
    pub fn submit_with_kind(&mut self, text: &[u8],kind:SubmissionKind) -> Result<(), Error> {
        #[cfg(target_os = "none")]
        let mut file = [0u8; 1536];
        #[cfg(target_os = "none")]
        let preferences = {
            use crate::storage::object::{DEFAULT_PROMPT_CONTEXT, PROMPT_CONTEXT_PATH};
            crate::storage::object_read_path(PROMPT_CONTEXT_PATH, None, &mut file)
                .ok().and_then(|(_, n)| file.get(..n))
                .and_then(|bytes| crate::runtime::ai::hermes_profile::prompt_preferences(bytes).ok())
                .unwrap_or(core::str::from_utf8(DEFAULT_PROMPT_CONTEXT).map_err(|_| Error::Format)?.trim())
        };
        #[cfg(not(target_os = "none"))]
        let preferences = include_str!("../../../../system/ai/custom-instructions.json").trim();
        self.submit_with_preferences(text, kind, preferences)
    }

    // ------------------------=
    // FUNC: submit_with_preferences
    // DESC: Tokenizes the current preferences once per change alongside the actual request.
    // ------------------=
    pub(crate) fn submit_with_preferences(&mut self, text: &[u8], kind: SubmissionKind, preferences: &str) -> Result<(), Error> {
        self.interrupt_priming();
        if self.busy || text.is_empty() {
            return Err(Error::Unsupported);
        }
        self.decision_grammar=None;
        self.completed = false;
        self.stop_reason = StopReason::None;
        let text = core::str::from_utf8(text).map_err(|_| Error::Format)?;
        self.engine.profile = super::metrics::Profile::new();
        self.worker_start = super::workers::kernel_profile_ns();
        let previous = self.prompt_count;
        self.turn_start = previous;
        self.turn_desktop_context = self.desktop_context;
        let key = preferences.bytes().fold(0xcbf29ce484222325u64, |hash, byte|
            (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3));
        let changed = self.preferences_key != Some(key);
        let result = self.append_turn(text, changed.then_some(preferences)).and_then(|()| {
            if self.prompt_count < self.engine.capacity && submission_fits(self.prompt_count,kind) {Ok(())} else {Err(Error::Overflow)}
        });
        if let Err(error) = result {
            self.prompt_count = previous;
            return Err(error);
        }
        // Completed positions are an immutable prefix of the retained token history.
        // An interrupted token may have partially written KV rows; begin overwrites
        // that position across every layer before it becomes visible to attention.
        self.consumed = self.engine.resume_prefix();
        self.reused_tokens = self.consumed;
        self.prefill_tokens = self.prompt_count - self.consumed;
        self.output_count = 0;
        self.generated = 0;
        self.engine.begin_with_prediction(
            self.prompt[self.consumed],
            self.consumed + 1 == self.prompt_count,
        )?;
        self.preferences_key = Some(key);
        self.consumed += 1;
        self.busy = true;
        Ok(())
    }
    // ------------------------=
    // FUNC: profile
    // DESC: Returns request-local BSP phase and AP kernel timings without allocation.
    // ------------------=
    pub fn profile(&self) -> (super::metrics::Profile, [u64; 3]) {
        let now = super::workers::kernel_profile_ns();
        (
            self.engine.profile,
            core::array::from_fn(|i| now[i].saturating_sub(self.worker_start[i])),
        )
    }
    // ------------------------=
    // FUNC: append_turn
    // DESC: Retains prior turns as tokens and bounds the complete conversation to the context window.
    // ------------------=
    fn append_turn(&mut self, text: &str, preferences: Option<&str>) -> Result<(), Error> {
        if self.ministral {
            self.control(if self.prompt_count == 0 { b"<s>" } else { b"</s>" })?;
            self.control(b"[INST]")?;
        } else {
            if self.prompt_count != 0 {
                self.control(b"<|im_end|>")?;
                self.text("\n")?;
            }
            self.control(b"<|im_start|>")?;
            self.text("user\n")?;
        }
        if let Some(current) = preferences {
            self.text("Current response preferences (replace previous preferences):\n")?;
            self.text(current)?;
            self.text("\nRequest:\n")?;
        }
        self.text(text)?;
        if self.ministral {
            self.control(b"[/INST]")?;
            return if self.prompt_count < CONTEXT - 1 { Ok(()) } else { Err(Error::Overflow) };
        }
        self.control(b"<|im_end|>")?;
        self.text("\n")?;
        self.control(b"<|im_start|>")?;
        self.text("assistant\n")?;
        if self.prompt_count >= CONTEXT - 1 {
            return Err(Error::Overflow);
        }
        Ok(())
    }
    // ------------------------=
    // FUNC: control
    // DESC: Appends a trusted chat-template control token.
    // ------------------=
    fn control(&mut self, value: &[u8]) -> Result<(), Error> {
        let token = self.tokenizer.special(value)?;
        *self
            .prompt
            .get_mut(self.prompt_count)
            .ok_or(Error::Overflow)? = token;
        self.prompt_count += 1;
        Ok(())
    }
    // ------------------------=
    // FUNC: text
    // DESC: Appends tokenized ordinary template or user text.
    // ------------------=
    fn text(&mut self, value: &str) -> Result<(), Error> {
        self.prompt_count += self
            .tokenizer
            .encode(value, &mut self.prompt[self.prompt_count..])?;
        Ok(())
    }
    // ------------------------=
    // FUNC: cancel
    // DESC: Stops the active job without emitting a fabricated response.
    // ------------------=
    pub fn cancel(&mut self) {
        self.decision_grammar=None;
        if self.busy {
            self.prompt[self.turn_start..self.prompt_count].fill(0);
            self.prompt_count = self.turn_start;
            self.desktop_context = self.turn_desktop_context;
            self.preferences_key = None;
            self.engine.rewind_prefix(self.turn_start);
            self.personal_context.fill(0);
            self.personal_context_len = 0;
            self.profile_len = 0;
        }
        self.completed = false;
        self.stop_reason = StopReason::Cancelled;
        self.engine.cancel();
        self.busy = false;
        self.priming = false;
    }
    // ------------------------=
    // FUNC: clear_conversation
    // DESC: Discards conversation tokens and output when the authenticated principal changes.
    // ------------------=
    pub fn clear_conversation(&mut self) {
        self.cancel();
        self.prompt.fill(0);
        self.personal_context.fill(0);
        self.personal_context_len = 0;
        self.profile_len = 0;
        self.desktop_context = false;
        self.preferences_key = None;
        self.prompt_count = 0;
        self.output.fill(0);
        self.output_count = 0;
        self.engine.reset();
    }
    // ------------------------=
    // FUNC: busy
    // DESC: Reports whether bounded inference work remains queued.
    // ------------------=
    pub fn busy(&self) -> bool {
        self.busy && !self.priming
    }
    // ------------------------=
    // FUNC: priming
    // DESC: Reports optional idle prefix work which never blocks a submitted user turn.
    // ------------------=
    pub fn priming(&self) -> bool { self.priming }
    // ------------------------=
    // FUNC: needs_desktop_prime
    // DESC: Avoids rebuilding personal context on idle ticks once token history exists.
    // ------------------=
    pub fn needs_desktop_prime(&self) -> bool { self.hermes && !self.busy && self.prompt_count == 0 }
    // ------------------------=
    // FUNC: interrupt_priming
    // DESC: Stops idle work at its last complete KV position while retaining the trusted prefix tokens.
    // ------------------=
    fn interrupt_priming(&mut self) {
        if self.priming {
            self.engine.resume_prefix();
            self.priming = false;
            self.busy = false;
        }
    }
    // ------------------------=
    // FUNC: prime_desktop
    // DESC: Prefills stable authenticated context in cooperative idle slices without predicting or publishing a response.
    // ------------------=
    pub fn prime_desktop(&mut self, guidance: &[u8], context: &[u8]) -> Result<bool, Error> {
        if !self.hermes || self.busy || self.prompt_count != 0 { return Ok(false); }
        if context.len() > self.personal_context.len() { return Err(Error::Overflow); }
        let guidance = core::str::from_utf8(guidance).map_err(|_| Error::Format)?;
        let facts = core::str::from_utf8(context).map_err(|_| Error::Format)?;
        let encoded = self.control(b"<|im_start|>").and_then(|()| self.text("system\n"))
            .and_then(|()| self.text(guidance)).and_then(|()| self.text(facts));
        if let Err(error) = encoded { self.prompt_count = 0; return Err(error); }
        if let Err(error) = self.engine.begin_with_prediction(self.prompt[0], false) {
            self.clear_conversation();
            return Err(error);
        }
        self.consumed = 1;
        self.turn_start = 0;
        self.turn_desktop_context = false;
        self.desktop_context = true;
        self.personal_context[..context.len()].copy_from_slice(context);
        self.personal_context_len = context.len();
        self.profile_len = context.len();
        self.priming = true;
        self.busy = true;
        Ok(true)
    }
    // ------------------------=
    // FUNC: completed
    // DESC: Distinguishes a model end token from cancellation, output exhaustion and context exhaustion.
    // ------------------=
    pub fn completed(&self) -> bool {
        self.completed
    }
    // ------------------------=
    // FUNC: stop_reason
    // DESC: Reports the typed inference boundary so source workflows can resume without treating cancellation as recoverable work.
    // ------------------=
    pub const fn stop_reason(&self) -> StopReason { self.stop_reason }
    // ------------------------=
    // FUNC: output
    // DESC: Exposes only bytes produced by model-selected tokens.
    // ------------------=
    pub fn output(&self) -> &[u8] {
        &self.output[..self.output_count]
    }
    #[cfg(not(target_os = "none"))]
    // ------------------------=
    // FUNC: acceptance_prompt_contains
    // DESC: Compares synthetic evidence against decoded production input tokens without publishing the prompt.
    // ------------------=
    pub fn acceptance_prompt_contains(&self, value: &[u8]) -> bool {
        if value.is_empty() || value.len()>512 {return false;}
        let mut window=[0;512];
        let mut used=0;
        for &token in &self.prompt[..self.prompt_count] {
            let mut piece=[0;1024];
            if let Ok(n)=self.tokenizer.decode(token,&mut piece) {
                for &b in &piece[..n] {
                    if used==value.len() {window.copy_within(1..used,0);used-=1;}
                    window[used]=b; used+=1;
                    if &window[..used]==value {return true;}
                }
            }
        }
        false
    }
    // ------------------------=
    // FUNC: acceptance_context_limit
    // DESC: Injects one bounded inference boundary into an already loaded active host model so tests can exercise real runtime recovery without claiming natural model output.
    // ------------------=
    #[cfg(not(target_os = "none"))]
    pub fn acceptance_context_limit(&mut self, output: &[u8]) -> bool {
        if !self.busy || output.len() > self.output.len() { return false; }
        self.engine.cancel();
        self.output.fill(0);
        self.output[..output.len()].copy_from_slice(output);
        self.output_count = output.len();
        self.completed = false;
        self.stop_reason = StopReason::ContextLimit;
        self.busy = false;
        true
    }
    // ------------------------=
    // FUNC: acceptance_context
    // DESC: Exposes immutable token history and its desktop-context bit to host restoration tests; no guest introspection interface is compiled.
    // ------------------=
    #[cfg(not(target_os = "none"))]
    pub fn acceptance_context(&self) -> (&[u32], bool) {
        (&self.prompt[..self.prompt_count], self.desktop_context)
    }
    // ------------------------=
    // FUNC: progress_tokens
    // DESC: Reports monotonic token work within this request, including prompt prefill before visible output exists.
    // ------------------=
    pub fn progress_tokens(&self) -> usize {
        self.consumed
    }
    // ------------------------=
    // FUNC: poll
    // DESC: Advances one bounded engine slice and returns whether visible output changed.
    // ------------------=
    pub fn poll(&mut self) -> Result<bool, Error> {
        if !self.busy {
            return Ok(false);
        }
        let mut next = match self.engine.step()? {
            Progress::Token(next) => next,
            Progress::Prefilled => {
                if self.priming && self.consumed == self.prompt_count {
                    self.priming = false;
                    self.busy = false;
                    return Ok(false);
                }
                self.engine.begin_with_prediction(
                    self.prompt[self.consumed],
                    !self.priming && self.consumed + 1 == self.prompt_count,
                )?;
                self.consumed += 1;
                return Ok(false);
            }
            _ => return Ok(false),
        };
        if self.consumed < self.prompt_count {
            self.engine.begin(self.prompt[self.consumed])?;
            self.consumed += 1;
            return Ok(false);
        }
        // Ordinary turns constrain only actual tool records. An explicitly
        // admitted decision turn selects among its own complete typed outcomes.
        let decision=self.decision_grammar.is_some();
        if let Some(grammar) = self.decision_grammar.or(self.tool_grammar.filter(|_| self.desktop_context)) {
            let mut candidate = [0u8; 1024];
            let length = self.tokenizer.decode(next, &mut candidate).unwrap_or(0);
            let current = &self.output[..self.output_count];
            let mut record = [0u8; 2048];
            if current.len() + length <= record.len() {
                record[..current.len()].copy_from_slice(current);
                record[current.len()..current.len() + length].copy_from_slice(&candidate[..length]);
                if decision || record[..current.len() + length].trim_ascii_start().starts_with(b"OS_") {
                    let end = if self.hermes { 128039 } else { 2 };
                    let tokenizer = &self.tokenizer;
                    let mut permitted = |token| {
                        if token == end {
                            return grammar(current, true);
                        }
                        let Ok(count) = tokenizer.decode(token, &mut candidate) else { return false; };
                        if count == 0 || current.len() + count > record.len() { return false; }
                        record[current.len()..current.len() + count].copy_from_slice(&candidate[..count]);
                        let combined = if decision {&record[..current.len()+count]}
                            else {record[..current.len()+count].trim_ascii_start()};
                        (decision || combined.starts_with(b"OS_")) && grammar(combined, false)
                    };
                    if !permitted(next) {
                        next = self.engine.constrained_token(permitted).ok_or(Error::Format)?;
                    }
                }
            }
        }
        if (self.ministral && next == 2)
            || (self.hermes && next == 128039)
            || self.prompt_count >= self.engine.capacity
        {
            self.completed = (self.ministral && next == 2) || (self.hermes && next == 128039);
            self.stop_reason = if self.completed { StopReason::EndToken } else { StopReason::ContextLimit };
            self.busy = false;
            return Ok(false);
        }
        let mut piece = [0u8; 1024];
        let length = self.tokenizer.decode(next, &mut piece)?;
        if length > self.output.len() - self.output_count {
            self.stop_reason = StopReason::OutputLimit;
            self.busy = false;
            return Ok(false);
        }
        self.output[self.output_count..self.output_count + length]
            .copy_from_slice(&piece[..length]);
        self.output_count += length;
        self.generated += 1;
        self.prompt[self.prompt_count] = next;
        self.prompt_count += 1;
        self.consumed = self.prompt_count;
        if self.engine.begin(next)? == Progress::ContextFull {
            self.stop_reason = StopReason::ContextLimit;
            self.busy = false;
        }
        Ok(true)
    }
}
