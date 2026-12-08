//! One local generation job, owned by the AI service and advanced cooperatively.
use super::{
    gguf::{Error, Model},
    tokenizer::{Entry, Tokenizer},
    transformer::{Engine, Progress, Weights, CONTEXT, KV_FLOATS, WORK_FLOATS},
};
// Engines retain independent caches; Hermes continues using its accepted worker path.
enum NativeEngine {
    Coder(Engine<'static, 'static>),
    Hermes(Engine<'static, 'static>),
    Bonsai(super::bonsai::Engine<'static, 'static>),
}
impl NativeEngine {
    // ------------------------=
    // FUNC: reset
    // DESC: Clears only the selected model cache.
    // ------------------=
    fn reset(&mut self) {
        match self { Self::Hermes(engine) | Self::Coder(engine) => engine.reset(), Self::Bonsai(engine) => engine.reset() }
    }
    // ------------------------=
    // FUNC: cancel
    // DESC: Cancels the selected engine without touching another model.
    // ------------------=
    fn cancel(&mut self) {
        match self { Self::Hermes(engine) | Self::Coder(engine) => engine.cancel(), Self::Bonsai(engine) => engine.cancel() }
    }
    // ------------------------=
    // FUNC: rewind_prefix
    // DESC: Rewinds the selected model to its supported reusable prefix.
    // ------------------=
    fn rewind_prefix(&mut self, position: usize) {
        match self { Self::Hermes(engine) | Self::Coder(engine) => engine.rewind_prefix(position), Self::Bonsai(engine) => engine.rewind_prefix(position) }
    }
    // ------------------------=
    // FUNC: resume_prefix
    // DESC: Returns the committed prefix safe to reuse for this engine.
    // ------------------=
    fn resume_prefix(&mut self) -> usize {
        match self { Self::Hermes(engine) | Self::Coder(engine) => engine.resume_prefix(), Self::Bonsai(engine) => engine.resume_prefix() }
    }
    // ------------------------=
    // FUNC: begin
    // DESC: Begins one bounded model token.
    // ------------------=
    fn begin(&mut self, token: u32) -> Result<Progress, Error> {
        match self { Self::Hermes(engine) | Self::Coder(engine) => engine.begin(token), Self::Bonsai(engine) => engine.begin(token) }
    }
    // ------------------------=
    // FUNC: begin_with_prediction
    // DESC: Begins prefill or decoding without redundant vocabulary projections.
    // ------------------=
    fn begin_with_prediction(&mut self, token: u32, predict: bool) -> Result<Progress, Error> {
        match self { Self::Hermes(engine) | Self::Coder(engine) => engine.begin_with_prediction(token, predict), Self::Bonsai(engine) => engine.begin_with_prediction(token, predict) }
    }
    // ------------------------=
    // FUNC: begin_prefill
    // DESC: Admits a bounded coding-only prompt batch; other model paths retain their existing single-token execution.
    // ------------------=
    fn begin_prefill(&mut self, tokens: &[u32]) -> Result<usize, Error> {
        match self { Self::Bonsai(engine) => engine.begin_prefill(tokens), Self::Coder(engine) => engine.begin_prefill(tokens), Self::Hermes(_) => Ok(0) }
    }
    // ------------------------=
    // FUNC: processed_prefix
    // DESC: Reports committed coding work without counting an uncommitted prompt batch as completed progress.
    // ------------------=
    fn processed_prefix(&self, consumed: usize) -> usize {
        match self { Self::Bonsai(engine) => engine.committed_prefix(), Self::Coder(engine) => engine.committed_prefix(), Self::Hermes(_) => consumed }
    }
    // ------------------------=
    // FUNC: step
    // DESC: Advances one cooperative inference slice.
    // ------------------=
    fn step(&mut self) -> Result<Progress, Error> {
        match self { Self::Hermes(engine) | Self::Coder(engine) => engine.step(), Self::Bonsai(engine) => engine.step() }
    }
    // ------------------------=
    // FUNC: constrained_token
    // DESC: Selects a token permitted by the application protocol.
    // ------------------=
    fn constrained_token(&self, permitted: impl FnMut(u32) -> bool) -> Option<u32> {
        match self { Self::Hermes(engine) | Self::Coder(engine) => engine.constrained_token(permitted), Self::Bonsai(engine) => engine.constrained_token(permitted) }
    }
    // ------------------------=
    // FUNC: capacity
    // DESC: Returns the selected engine's bounded context size.
    // ------------------=
    fn capacity(&self) -> usize {
        match self { Self::Hermes(engine) | Self::Coder(engine) => engine.capacity, Self::Bonsai(engine) => engine.capacity }
    }
    // ------------------------=
    // FUNC: profile
    // DESC: Reads the selected engine's timing counters.
    // ------------------=
    fn profile(&self) -> super::metrics::Profile {
        match self { Self::Hermes(engine) | Self::Coder(engine) => engine.profile, Self::Bonsai(engine) => engine.profile }
    }
    // ------------------------=
    // FUNC: clear_profile
    // DESC: Clears request timings without changing execution state.
    // ------------------=
    fn clear_profile(&mut self) {
        match self {
            Self::Hermes(engine) | Self::Coder(engine) => engine.profile = super::metrics::Profile::new(),
            Self::Bonsai(engine) => engine.profile = super::metrics::Profile::new(),
        }
    }
}
pub struct Service {
    spare: &'static mut [u8],
    hermes: bool,
    model_kind: u8,
    engine: NativeEngine,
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
    #[cfg(not(target_os = "none"))]
    decision_trace: [(u32,u32);2],
    #[cfg(not(target_os = "none"))]
    decision_trace_len: usize,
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
    hermes: bool,
    model_kind: u8,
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
pub enum SubmissionKind { Conversation, ApplicationSource, ApplicationContinuation, Decision }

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
    let reserve=match kind {SubmissionKind::Conversation|SubmissionKind::Decision=>0,SubmissionKind::ApplicationSource=>1536,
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
        InferenceProgress { prompt_tokens, processed_tokens: self.engine.processed_prefix(self.consumed).min(prompt_tokens),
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
            hermes: self.hermes,
            model_kind: self.model_kind,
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
        if saved.model_kind != self.model_kind || saved.hermes != self.hermes { return; }
        self.prompt = saved.prompt;
        self.prompt_count = saved.count;
        self.desktop_context = saved.desktop_context;
        self.preferences_key = saved.preferences_key;
    }

    // ------------------------=
    // FUNC: load_bonsai
    // DESC: Loads the pinned coding model into an exclusively owned boot-reserved arena.
    // ------------------=
    pub fn load_bonsai(bytes: &'static [u8], arena: &'static mut [u8]) -> Result<Self, Error> {
        Self::load_checked(bytes, arena, false, false, None)
    }
    // ------------------------=
    // FUNC: load_hermes
    // DESC: Loads Hermes through its dedicated pinned-artifact entry point.
    // ------------------=
    pub fn load_hermes(bytes: &'static [u8], arena: &'static mut [u8]) -> Result<Self, Error> {
        Self::load_checked(bytes, arena, true, false, None)
    }
    // ------------------------=
    // FUNC: load_coder
    // DESC: Admits the pinned Qwen coding artifact into an exclusively owned native arena.
    // ------------------=
    pub fn load_coder(bytes: &'static [u8], arena: &'static mut [u8]) -> Result<Self, Error> {
        Self::load_checked(bytes,arena,false,true,None)
    }
    // ------------------------=
    // FUNC: load_verified_coding
    // DESC: Admits a coding image already hashed incrementally by its exclusive memory-slot owner, without a second blocking multi-gigabyte hash.
    // ------------------=
    /// Safety: digest must be computed from exactly bytes, which must remain
    /// immutable until this service and all its native readers have been dropped.
    pub(crate) unsafe fn load_verified_coding(bytes:&'static [u8],arena:&'static mut [u8],coder:bool,digest:[u8;32])->Result<Self,Error> {
        Self::load_checked(bytes,arena,false,coder,Some(digest))
    }
    // ------------------------=
    // FUNC: is_coder
    // DESC: Identifies the actual coding engine independently of the widget selection.
    // ------------------=
    pub fn is_coder(&self)->bool {self.model_kind==3}
    // ------------------------=
    // FUNC: load_checked
    // DESC: Binds isolated persistent model memory after exact artifact validation.
    // ------------------=
    fn load_checked(
        bytes: &'static [u8],
        arena: &'static mut [u8],
        hermes: bool,
        coder: bool,
        verified_digest: Option<[u8;32]>,
    ) -> Result<Self, Error> {
        use sha2::{Digest, Sha256};
        let expected = if coder { [0x50,0x92,0x87,0xf7,0x8c,0xb4,0xd4,0xcf,0x6b,0x38,0x43,0x73,0x47,0x33,0xb9,0x14,0xb2,0xc1,0x58,0xe4,0x3e,0x22,0xa7,0xf4,0xbf,0x5e,0x96,0x38,0x0,0x89,0x4d,0x3c] } else if hermes {
            [
                0x91, 0x77, 0x6f, 0xe0, 0xf6, 0xcd, 0x74, 0x83, 0xd9, 0xd5, 0xe0, 0x61, 0x62, 0xfd,
                0xd1, 0xf8, 0xf0, 0x26, 0x2c, 0x15, 0xce, 0xd2, 0x69, 0x79, 0x1b, 0x4d, 0x96, 0xa6,
                0x55, 0xe8, 0xa5, 0xa2,
            ]
        } else {
            [0x39,0x07,0xdc,0x16,0x58,0xdb,0x1f,0x78,0xa9,0x82,0x6b,0xf8,0xd5,0xbc,0xb8,0xdc,
             0x65,0xdb,0x0d,0x46,0x63,0x88,0x93,0x7a,0xf5,0x7f,0x22,0x94,0xfa,0xe6,0x2e,0xc1]
        };
        let expected_len = if coder { 4_683_073_536 } else if hermes { 2_019_373_888 } else { 7_206_168_928 };
        if bytes.len() != expected_len || verified_digest.map_or_else(||Sha256::digest(bytes).as_slice() != expected, |digest|digest != expected) {
            return Err(Error::Format);
        }
        let model = Model::parse(bytes)?;
        let count = |key| -> Result<usize, Error> {
            let (kind, mut values) = model.metadata(key)?;
            if kind != 9 || values.u32()? != 8 {
                return Err(Error::Format);
            }
            usize::try_from(values.u64()?).map_err(|_| Error::Overflow)
        };
        let tokens = count(b"tokenizer.ggml.tokens")?;
        let merges = count(b"tokenizer.ggml.merges")?;
        let coder_kv=28*CONTEXT*512*2;
        let floats = if coder {coder_kv+super::transformer::CODER_WORK_FLOATS} else if hermes { KV_FLOATS + WORK_FLOATS } else { super::bonsai::required_floats() };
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
        let entries = unsafe { pointer.add(floats * 4).cast::<Entry<'static>>() };
        for i in 0..tokens + merges {
            unsafe {
                entries.add(i).write(super::tokenizer::EMPTY);
            }
        }
        let vocabulary = unsafe { core::slice::from_raw_parts_mut(entries, tokens) };
        let merge_index = unsafe { core::slice::from_raw_parts_mut(entries.add(tokens), merges) };
        let tokenizer = Tokenizer::load(model, vocabulary, merge_index)?;
        let memory = unsafe { core::slice::from_raw_parts_mut(pointer.cast::<f32>(), floats) };
        let engine = if coder {
            let (kv,work)=memory.split_at_mut(coder_kv);
            NativeEngine::Coder(Engine::new(Weights::load_coder(model)?,kv,work)?)
        } else if hermes {
            let (kv, work) = memory.split_at_mut(KV_FLOATS);
            NativeEngine::Hermes(Engine::new(Weights::load_hermes(model)?, kv, work)?)
        } else {
            NativeEngine::Bonsai(super::bonsai::Engine::new(model, memory)?)
        };
        Ok(Self::from_engine(hermes, engine, tokenizer, spare, bytes.len() + arena_bytes))
    }
    // ------------------------=
    // FUNC: from_engine
    // DESC: Initializes a private generation state over an exclusively owned engine.
    // ------------------=
    fn from_engine(hermes: bool, engine: NativeEngine, tokenizer: Tokenizer<'static, 'static>, spare: &'static mut [u8], allocated: usize) -> Self {
        Self {
            spare,
            model_kind:match &engine {NativeEngine::Hermes(_)=>0,NativeEngine::Bonsai(_)=>1,NativeEngine::Coder(_)=>3},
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
            #[cfg(not(target_os = "none"))]
            decision_trace: [(0,0);2],
            #[cfg(not(target_os = "none"))]
            decision_trace_len: 0,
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
        let NativeEngine::Hermes(parent) = &self.engine else { return None; };
        let weights = parent.weights;
        if self.spare.len() < BYTES { return None; }
        let (arena, remaining) = core::mem::take(&mut self.spare).split_at_mut(BYTES);
        self.spare = remaining;
        // The parent allocation and split boundaries are aligned; each child permanently owns a disjoint region.
        let floats = unsafe { core::slice::from_raw_parts_mut(arena.as_mut_ptr().cast::<f32>(), BYTES / 4) };
        let (kv, work) = floats.split_at_mut(CACHE);
        let engine = Engine::new(weights, kv, work).ok()?;
        Some(Self::from_engine(true, NativeEngine::Hermes(engine), self.tokenizer, &mut [], BYTES))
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
    // FUNC: atomic_labels
    // DESC: Verifies that each closed decision is exactly one native vocabulary token before an atomic grammar may select it.
    // ------------------=
    pub fn atomic_labels(&self,labels:&[&[u8]])->bool {
        !labels.is_empty() && labels.iter().all(|label| {
            let Ok(text)=core::str::from_utf8(label) else{return false;};
            let mut tokens=[0;2];let mut decoded=[0;64];
            self.tokenizer.encode(text,&mut tokens)==Ok(1)
                && self.tokenizer.decode(tokens[0],&mut decoded).is_ok_and(|n|&decoded[..n]==*label)
        })
    }
    // ------------------------=
    // FUNC: submit_decision
    // DESC: Submits an isolated classification task with a system schema and ordinary assistant start, excluding only conversation response preferences.
    // ------------------=
    pub fn submit_decision(&mut self,text:&[u8],schema:&[u8],labels:&[&[u8]])->Result<(),Error> {
        if !self.hermes || self.busy || self.prompt_count!=0 || !self.atomic_labels(labels) {return Err(Error::Unsupported);}
        let schema=core::str::from_utf8(schema).map_err(|_|Error::Format)?;
        let result=self.control(b"<|im_start|>").and_then(|()|self.text("system\n"))
            .and_then(|()|self.text(schema)).and_then(|()|self.submit_with_kind(text,SubmissionKind::Decision));
        if result.is_err(){self.clear_conversation();}
        result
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
        if kind==SubmissionKind::Decision {return self.submit_with_preferences(text,kind,"");}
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
        #[cfg(not(target_os = "none"))]
        if kind==SubmissionKind::Decision {self.decision_trace_len=0;self.decision_trace=[(0,0);2];}
        self.completed = false;
        self.stop_reason = StopReason::None;
        let text = core::str::from_utf8(text).map_err(|_| Error::Format)?;
        self.engine.clear_profile();
        self.worker_start = super::workers::kernel_profile_ns();
        let previous = self.prompt_count;
        self.turn_start = previous;
        self.turn_desktop_context = self.desktop_context;
        let key = preferences.bytes().fold(0xcbf29ce484222325u64, |hash, byte|
            (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3));
        let changed = self.preferences_key != Some(key);
        let result = self.append_turn(text, (kind!=SubmissionKind::Decision && changed).then_some(preferences)).and_then(|()| {
            if self.prompt_count < self.engine.capacity() && submission_fits(self.prompt_count,kind) {Ok(())} else {Err(Error::Overflow)}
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
        self.begin_prompt()?;
        self.preferences_key = Some(key);
        self.busy = true;
        Ok(())
    }
    // ------------------------=
    // FUNC: begin_prompt
    // DESC: Batches only nonpredictive coding tokens and leaves the final prompt token on the ordinary prediction path.
    // ------------------=
    fn begin_prompt(&mut self) -> Result<(), Error> {
        if self.consumed >= self.prompt_count { return Err(Error::Format); }
        let end = self.prompt_count - usize::from(!self.priming);
        let batch = self.engine.begin_prefill(&self.prompt[self.consumed..end])?;
        if batch != 0 {
            self.consumed += batch;
        } else {
            self.engine.begin_with_prediction(self.prompt[self.consumed],
                !self.priming && self.consumed + 1 == self.prompt_count)?;
            self.consumed += 1;
        }
        Ok(())
    }
    // ------------------------=
    // FUNC: profile
    // DESC: Returns request-local BSP phase and AP kernel timings without allocation.
    // ------------------=
    pub fn profile(&self) -> (super::metrics::Profile, [u64; 3]) {
        let now = super::workers::kernel_profile_ns();
        (
            self.engine.profile(),
            core::array::from_fn(|i| now[i].saturating_sub(self.worker_start[i])),
        )
    }
    // ------------------------=
    // FUNC: append_turn
    // DESC: Retains prior turns as tokens and bounds the complete conversation to the context window.
    // ------------------=
    fn append_turn(&mut self, text: &str, preferences: Option<&str>) -> Result<(), Error> {
        if self.prompt_count == 0 && self.model_kind == 3 {
            // Qwen2.5-Coder's pinned chat template supplies this system turn
            // when the caller has not supplied one. Other models are unchanged.
            self.control(b"<|im_start|>")?;
            self.text("system\nYou are Qwen, created by Alibaba Cloud. You are a helpful assistant.")?;
            self.control(b"<|im_end|>")?;
            self.text("\n")?;
        } else if self.prompt_count != 0 {
            self.control(b"<|im_end|>")?;
            self.text("\n")?;
        }
        self.control(b"<|im_start|>")?;
        self.text("user\n")?;
        if let Some(current) = preferences {
            self.text("Current response preferences (replace previous preferences):\n")?;
            self.text(current)?;
            self.text("\nRequest:\n")?;
        }
        self.text(text)?;
        self.control(b"<|im_end|>")?;
        self.text("\n")?;
        self.control(b"<|im_start|>")?;
        self.text("assistant\n")?;
        if !self.hermes && self.model_kind!=3 {
            // Official Qwen35 template with enable_thinking=false for source output.
            self.control(b"<think>")?;
            self.text("\n\n")?;
            self.control(b"</think>")?;
            self.text("\n\n")?;
        }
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
    // FUNC: pause_idle_prefix
    // DESC: Parks optional idle prefill at its committed KV prefix before another model borrows the existing matrix queue.
    // ------------------=
    pub(crate) fn pause_idle_prefix(&mut self) { self.interrupt_priming(); }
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
    // FUNC: acceptance_decision_trace
    // DESC: Retains the first unconstrained and grammar-selected token IDs across cleanup for host diagnosis, without changing token selection.
    // ------------------=
    #[cfg(not(target_os = "none"))]
    pub fn acceptance_decision_trace(&self)->&[(u32,u32)] {&self.decision_trace[..self.decision_trace_len]}
    // ------------------------=
    // FUNC: acceptance_token_bytes
    // DESC: Decodes an observed host diagnostic token using the actual loaded vocabulary.
    // ------------------=
    #[cfg(not(target_os = "none"))]
    pub fn acceptance_token_bytes(&self,token:u32,out:&mut [u8])->Result<usize,Error> {self.tokenizer.decode(token,out)}
    // ------------------------=
    // FUNC: progress_tokens
    // DESC: Reports monotonic token work within this request, including prompt prefill before visible output exists.
    // ------------------=
    pub fn progress_tokens(&self) -> usize {
        self.engine.processed_prefix(self.consumed)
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
                self.begin_prompt()?;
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
        #[cfg(not(target_os = "none"))]
        let predicted=next;
        if let Some(grammar) = self.decision_grammar.or(self.tool_grammar.filter(|_| self.desktop_context)) {
            let mut candidate = [0u8; 1024];
            let length = self.tokenizer.decode(next, &mut candidate).unwrap_or(0);
            let current = &self.output[..self.output_count];
            let mut record = [0u8; 2048];
            if current.len() + length <= record.len() {
                record[..current.len()].copy_from_slice(current);
                record[current.len()..current.len() + length].copy_from_slice(&candidate[..length]);
                if decision || record[..current.len() + length].trim_ascii_start().starts_with(b"OS_") {
                    let end = if self.hermes { 128039 } else if self.model_kind==3 {151645} else { 248046 };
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
        #[cfg(not(target_os = "none"))]
        if decision && self.decision_trace_len<self.decision_trace.len() {
            self.decision_trace[self.decision_trace_len]=(predicted,next);self.decision_trace_len+=1;
        }
        if (!self.hermes && self.model_kind!=3 && (next == 248046 || next == 248044))
            || (self.model_kind==3 && (next==151645 || next==151643))
            || (self.hermes && next == 128039)
            || self.prompt_count >= self.engine.capacity()
        {
            self.completed = (!self.hermes && self.model_kind!=3 && (next == 248046 || next == 248044))
            || (self.model_kind==3 && (next==151645 || next==151643)) || (self.hermes && next == 128039);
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
