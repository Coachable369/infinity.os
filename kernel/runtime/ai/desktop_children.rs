//! Desktop-owned child turns with independent model caches and task-manager handles.
use super::{
    control::Command,
    kit::{
        ExecutionBroker, ExecutionRequest, InferenceRequest, IntentRouter, PolicyContext,
        RequestOrigin, RequestRoute,
    },
    qwen::service::Service,
    AiRuntime, ModelId,
};
use crate::runtime::execution::{ContextHandle, ContextState};
use core::fmt::Write;

pub const SLOTS: usize = 4;
const RETENTION: u64 = 600_000_000_000;
// ------------------------=
// FUNC: image_phase_rank
// DESC: Orders worker stages so delayed observations cannot regress a node's displayed progress.
// ------------------=
fn image_phase_rank(phase:super::image_service::Phase)->u8 {
    use super::image_service::Phase;
    match phase {Phase::Queued=>0,Phase::Loading=>1,Phase::Encoding=>2,Phase::Denoising=>3,
        Phase::Decoding=>4,Phase::Saving=>5,Phase::Cancelling=>6,
        Phase::Complete|Phase::Cancelled|Phase::Failed=>7}
}
#[derive(Clone, Copy)]
enum SoftwarePlan {
    Queued(RequestOrigin),
    Executing(u64),
}
struct Job {
    software: Option<SoftwarePlan>,
    image_request: Option<super::image_intent::AdmittedRequest>,
    image_authorized: bool,
    image_deadline: Option<u64>,
    image_job: Option<(super::image_service::Actor,u64)>,
    image_correlation: Option<u64>,
    image_snapshot: Option<super::image_service::Snapshot>,
    id: u64,
    handle: Option<ContextHandle>,
    engine: Option<usize>,
    broker: ExecutionBroker,
    authority: Option<InferenceRequest>,
    expires: Option<u64>,
    unclear_name: Option<core::ops::Range<usize>>,
    prompt: [u8; 4096],
    prompt_len: usize,
    result: [u8; 16384],
    result_len: usize,
}
impl Job {
    // ------------------------=
    // FUNC: new
    // DESC: Initializes a vacant receipt slot.
    // ------------------=
    const fn new() -> Self {
        Self {
            software: None,
            image_request: None,
            image_authorized: false,
            image_deadline: None,
            image_job: None,
            image_correlation: None,
            image_snapshot: None,
            id: 0,
            handle: None,
            engine: None,
            broker: ExecutionBroker::new(),
            authority: None,
            expires: None,
            unclear_name: None,
            prompt: [0; 4096],
            prompt_len: 0,
            result: [0; 16384],
            result_len: 0,
        }
    }
}
pub struct Children {
    jobs: [Job; SLOTS],
    engines: [Option<(ModelId, Service)>; SLOTS * 2],
    cursor: usize,
    frame: u64,
    next: u64,
    pub menu: Option<usize>,
    pub hover: Option<usize>,
}
impl Children {
    // ------------------------=
    // FUNC: new
    // DESC: Reserves child metadata without loading weights or allocating caches at startup.
    // ------------------=
    pub const fn new() -> Self {
        Self {
            jobs: [const { Job::new() }; SLOTS],
            engines: [const { None }; SLOTS * 2],
            cursor: 0,
            frame: 0,
            next: 1,
            menu: None,
            hover: None,
        }
    }
    // ------------------------=
    // FUNC: has_nodes
    // DESC: Fast path for pointer motion while the desktop has no agent icons.
    // ------------------=
    pub fn has_nodes(&self) -> bool {
        self.jobs.iter().any(|job| job.id != 0)
    }
    // ------------------------=
    // FUNC: visible
    // DESC: Lists occupied receipt slots in creation order with their process activity for painting and hit testing.
    // ------------------=
    pub fn visible(&self) -> [Option<(usize, bool)>; SLOTS] {
        let mut slots = core::array::from_fn::<_, SLOTS, _>(|i| i);
        slots.sort_unstable_by_key(|i| self.jobs[*i].id);
        let mut items = [None; SLOTS];
        for (position, i) in slots
            .into_iter()
            .filter(|i| self.jobs[*i].id != 0)
            .enumerate()
        {
            items[position] = Some((i, self.jobs[i].handle.is_some()));
        }
        items
    }
    // ------------------------=
    // FUNC: release
    // DESC: Releases a child's compute resources while keeping its inspection data.
    // ------------------=
    fn release(&mut self, index: usize) {
        let job = &mut self.jobs[index];
        if let Some((actor,id))=job.image_job.take() {let _=super::image_service::cancel(actor,id);}
        if let Some(request)=job.image_request.as_mut() {request.request.fill(0);}
        job.image_request=None;job.image_authorized=false;
        if let Some(e) = job.engine.take() {
            if let Some((_, engine)) = &mut self.engines[e] {
                engine.clear_conversation();
            }
        }
        if let Some(h) = job.handle.take() {
            crate::runtime::with_runtime(|r| r.task_manager.process_release(&mut r.execution, h));
        }
        job.broker.cancel();
    }
    // ------------------------=
    // FUNC: reset
    // DESC: Revokes every job and wipes results across account or session boundaries.
    // ------------------=
    pub(super) fn reset(&mut self) {
        for i in 0..SLOTS {
            self.release(i);
            self.jobs[i] = Job::new();
        }
        self.menu = None;
        self.hover = None;
    }
}
// ------------------------=
// FUNC: consume_word
// DESC: Consumes a complete control word while preserving the original task bytes.
// ------------------=
fn consume_word(text: &mut &[u8], alternatives: &[&[u8]]) -> bool {
    let end = text.iter().position(|byte| !byte.is_ascii_alphabetic()).unwrap_or(text.len());
    if !alternatives.iter().any(|word| text[..end].eq_ignore_ascii_case(word)) {
        return false;
    }
    let mut rest = &text[end..];
    if rest.first().is_some_and(|byte| !byte.is_ascii_whitespace() && !matches!(byte, b',' | b'.' | b':' | b';' | b'!' | b'?')) {
        return false;
    }
    while rest.first().is_some_and(|byte| byte.is_ascii_whitespace() || matches!(byte, b',' | b'.' | b':' | b';' | b'!' | b'?')) {
        rest = &rest[1..];
    }
    *text = rest;
    true
}
// ------------------------=
// FUNC: prompt
// DESC: Resolves delegation from the request framing, worker role and optional handoff before ordinary task routing.
// ------------------=
pub fn prompt(input: &[u8]) -> Option<&[u8]> {
    let mut text = input.trim_ascii();
    consume_word(&mut text, &[b"infinity"]);
    let mut polite = text;
    if consume_word(&mut polite, &[b"can", b"could", b"would"]) && consume_word(&mut polite, &[b"you"]) {
        text = polite;
    }
    consume_word(&mut text, &[b"please"]);
    let additional = consume_word(&mut text, &[b"additionally"]);
    let task = text;
    let directed = consume_word(&mut text, &[b"ask", b"have", b"use", b"start", b"launch", b"spawn", b"create"]);
    if !directed && !consume_word(&mut text, &[b"in", b"inside", b"within", b"with", b"as", b"using", b"through"]) {
        return additional.then_some(task);
    }
    consume_word(&mut text, &[b"a", b"an", b"another"]);
    while consume_word(&mut text, &[b"new", b"separate", b"independent", b"dedicated", b"background", b"ai"]) {}
    if !consume_word(&mut text, &[b"agent", b"worker"]) {
        return additional.then_some(task);
    }
    if directed {
        consume_word(&mut text, &[b"to"]);
    }
    Some(text)
}
impl AiRuntime {
    // ------------------------=
    // FUNC: foreground_prompt_active
    // DESC: Identifies a foreground operation that already owns the conversation or application generator.
    // ------------------=
    fn foreground_prompt_active(&self) -> bool {
        self.chat.generation_state == super::chat::GenerationState::Running ||
        self.execution.busy() || self.app_owner.is_some() || self.intelligence_goal.is_some()
    }

    // ------------------------=
    // FUNC: routes_to_child
    // DESC: Preserves live turns when a second prompt arrives through desktop AI ingress.
    // ------------------=
    pub fn routes_to_child(&self) -> bool {
        self.foreground_prompt_active() || self.children.jobs.iter().any(|job|job.handle.is_some())
            || prompt(self.chat.input()).is_some() || super::image_request::explicit(self.chat.input())
    }

    // ------------------------=
    // FUNC: child_history
    // DESC: Borrows a node's original request and latest available response for its desktop bubble.
    // ------------------=
    pub fn child_history(&self, slot:usize)->Option<(&[u8], &[u8])> {
        let job=self.children.jobs.get(slot)?;
        if job.id==0 {return None;}
        let output=job.engine.and_then(|index|self.children.engines[index].as_ref())
            .map(|(_,service)|service.output()).filter(|bytes|!bytes.is_empty())
            .unwrap_or(&job.result[..job.result_len]);
        Some((&job.prompt[..job.prompt_len],output))
    }

    // ------------------------=
    // FUNC: child_image_snapshot
    // DESC: Retains the newest child image receipt for its authenticated owner even after the engine accepts another job.
    // ------------------=
    pub fn child_image_snapshot(&self)->Option<super::image_service::Snapshot> {
        if !self.chat.enabled() {return None;}
        self.children.jobs.iter().filter_map(|job|job.image_snapshot
            .filter(|snapshot|snapshot.actor.owner==self.chat_owner && snapshot.actor.session==self.hermes_session)
            .map(|snapshot|(job.id,snapshot))).max_by_key(|(id,_)|*id).map(|(_,snapshot)|snapshot)
    }

    // ------------------------=
    // FUNC: publish_image_child_progress
    // DESC: Associates the node's actual image status with one stable parent transcript entry.
    // ------------------=
    fn publish_image_child_progress(&mut self,index:usize)->bool {
        let job=&self.children.jobs[index];
        let mut bytes=[0;384];let mut message=super::ProgressMessage{bytes:&mut bytes,length:0};
        let _=write!(message,"Node {}: ",job.id);
        let text=&job.result[..job.result_len];
        let n=text.len().min(message.bytes.len().saturating_sub(message.length));
        message.bytes[message.length..message.length+n].copy_from_slice(&text[..n]);message.length+=n;
        self.chat.child_progress(job.id,&message.bytes[..message.length])
    }

    // ------------------------=
    // FUNC: publish_image_child_waiting
    // DESC: Publishes the admitted image node's waiting state without claiming that model inference has begun.
    // ------------------=
    pub(super) fn publish_image_child_waiting(&mut self,id:u64)->bool {
        self.children.jobs.iter().position(|job|job.id==id && job.image_correlation.is_some())
            .is_some_and(|index|self.publish_image_child_progress(index))
    }

    // ------------------------=
    // FUNC: submit_child
    // DESC: Admits a background request before foreground busy checks and preserves the foreground turn.
    // ------------------=
    pub(super) fn submit_child(&mut self, origin: RequestOrigin) -> bool {
        let task = prompt(self.chat.input()).unwrap_or(self.chat.input());
        if !self.chat.enabled() || self.chat_owner == [0; 16] || self.hermes_session == [0; 16] {
            return false;
        }
        let active=self.children.jobs.iter().filter(|job|job.handle.is_some()).count();
        let child_owns_goal=self.children.jobs.iter().any(|job|matches!(job.software,
            Some(SoftwarePlan::Executing(id)) if self.intelligence_goal==Some(id)));
        if active+usize::from(self.foreground_prompt_active() && !child_owns_goal)>=SLOTS {
            if origin == RequestOrigin::Voice {
                self.chat.clear_input();
                self.chat.agent_notice(b"All four agents are running. Try again when one finishes.");
            } else {
                self.chat.agent_notice(b"All four agents are running. Your prompt is still in the input field.");
            }
            return true;
        }
        let mut payload = [0; 4096];
        let n = task.len();
        payload[..n].copy_from_slice(task);
        let result = self.start_child(&payload[..n], origin);
        let spoken = origin == RequestOrigin::Voice
            && self.chat.generation_state != super::chat::GenerationState::Running;
        if spoken {
            self.chat.begin_native_turn();
        } else {
            self.chat.clear_input();
        }
        let mut message = [0; 160];
        let image_id=result.as_ref().ok().copied().filter(|id|self.children.jobs.iter()
            .any(|job|job.id==*id && job.image_correlation.is_some()));
        let receipt = match result {
            Ok(id) => {
                let mut msg = super::ProgressMessage {
                    bytes: &mut message,
                    length: 0,
                };
                let _ = if image_id.is_some() {write!(msg,"Node {}: Waiting for image generation.",id)}
                    else {write!(msg, "Agent {} started.", id)};
                let n = msg.length;
                &message[..n]
            }
            Err(reason) => reason,
        };
        if spoken {
            self.chat.publish_native_completion(receipt, true);
        } else if let Some(id)=image_id {
            self.publish_image_child_waiting(id);
        } else {
            self.chat.agent_notice(receipt);
        }
        true
    }
    // ------------------------=
    // FUNC: start_child
    // DESC: Binds a process record and isolated inference engine or an authorized native action.
    // ------------------=
    fn start_child(&mut self, task: &[u8], origin: RequestOrigin) -> Result<u64, &'static [u8]> {
        self.start_child_request(task,origin,None)
    }
    // ------------------------=
    // FUNC: start_image_child
    // DESC: Moves an already classified image request into the existing isolated agent lifecycle without reinterpreting its prompt.
    // ------------------=
    pub(super) fn start_image_child(&mut self,request:super::image_intent::AdmittedRequest,origin:RequestOrigin)->Result<u64,&'static[u8]> {
        if request.owner!=self.chat_owner || request.session!=self.hermes_session || !self.chat.enabled() {
            return Err(b"The image request belongs to an unavailable session.");
        }
        self.start_child_request(&request.request[..request.length],origin,Some(request))
    }
    // ------------------------=
    // FUNC: start_child_request
    // DESC: Admits one bounded child using native routing or an existing identity-bound image classification.
    // ------------------=
    fn start_child_request(&mut self, task: &[u8], origin: RequestOrigin,image_receipt:Option<super::image_intent::AdmittedRequest>) -> Result<u64, &'static [u8]> {
        if task.is_empty() {
            return Err(b"Include a task after 'in a new agent'.");
        }
        let index = self
            .children
            .jobs
            .iter()
            .position(|j| j.id == 0)
            .or_else(||self.children.jobs.iter().enumerate().filter(|(_,j)|j.expires.is_some()).min_by_key(|(_,j)|j.expires).map(|(i,_)|i))
            .ok_or(b"The agent rail is full.".as_slice())?;
        let request = self.requests.accept(task, self.chat_owner, origin);
        let route = IntentRouter::route(&mut self.instruction_mapping, &request);
        // A child has no foreground app context. Only expose inferred controls for a named desktop target.
        let names: &[&[u8]] = &[
            b"window",
            b"browser",
            b"editor",
            b"terminal",
            b"settings",
            b"navigator",
            b"launcher",
            b"clock",
            b"desktop",
            b"app",
        ];
        let scoped = task
            .split(|b| !b.is_ascii_alphabetic())
            .any(|word| names.iter().any(|name| word.eq_ignore_ascii_case(name)));
        let authority = InferenceRequest::admit(&request, route).filter(|_| scoped);
        let image = image_receipt.is_some() || matches!(route,RequestRoute::Inference(_)) && super::image_request::explicit(task);
        let command = if image {Some(Command::ImageGenerate)} else if let RequestRoute::Control(command) = route {
            Some(command)
        } else {
            None
        };
        let image_request=if image_receipt.is_some() {image_receipt} else if image {Some(super::image_intent::AdmittedRequest::explicit(self.chat_owner,
            self.hermes_session,request.correlation_id,super::image_intent::Surface::Widget,task)
            .map_err(|_|b"The image request has no valid session.".as_slice())?)} else {None};
        let model = self.chat.communication_model();
        let mut unclear_name = None;
        let create = crate::ui::app_assistant::editor_compile_intent::create_application(task);
        let engine = if !create && command.is_none() {
            if model != super::chat::HERMES_MODEL_ID || !self.native_ready(model) {
                return Err(b"The selected model is unavailable for an agent.");
            }
            let free = self.children.engines.iter().enumerate().position(|(i, e)| {
                e.as_ref().is_some_and(|(m, _)| *m == model)
                    && !self.children.jobs.iter().any(|j| j.engine == Some(i))
            });
            let i = if let Some(i) = free {
                i
            } else {
                let i = self
                    .children
                    .engines
                    .iter()
                    .position(Option::is_none)
                    .ok_or(b"All agent engines are busy.".as_slice())?;
                let child = self.qwen.as_mut()
                    .and_then(Service::child_engine)
                    .ok_or(b"The selected model has no free agent cache.".as_slice())?;
                self.children.engines[i] = Some((model, child));
                i
            };
            let service = &mut self.children.engines[i].as_mut().unwrap().1;
            service.clear_conversation();
            let submitted = if authority.is_some() {
                service.set_tool_grammar(super::control::protocol_allows);
                service.submit_desktop(task,b"Answer normally for information or writing. For a requested desktop operation, reply only with OS_OPEN:app, OS_FOCUS:app, OS_CLOSE:app or OS_CONTEXT:command. App identifiers include browser, terminal, text_editor, settings, task_manager and file_navigator. Never claim an action succeeded. User request: ")
            } else if origin == RequestOrigin::Voice {
                unclear_name = service.uncertain_spoken_name(task);
                if unclear_name.is_some() { Ok(()) } else { service.submit(task) }
            } else {
                service.submit(task)
            };
            submitted.map_err(|_| {
                b"The prompt exceeds this agent's context or could not be encoded.".as_slice()
            })?;
            Some(i)
        } else {
            None
        };
        let id = self.children.next;
        let mut label = super::ProgressMessage {
            bytes: &mut [0; 48],
            length: 0,
        };
        let _ = write!(label, "Infinity AI Agent {}", id);
        let handle = crate::runtime::with_runtime(|r| {
            r.task_manager
                .process_start(&mut r.execution, &label.bytes[..label.length])
                .ok()
        })
        .flatten();
        let Some(handle) = handle else {
            if let Some(i) = engine {
                self.children.engines[i]
                    .as_mut()
                    .unwrap()
                    .1
                    .clear_conversation();
            }
            return Err(b"The system could not start an agent process.");
        };
        self.children.next = id.saturating_add(1);
        if self.children.menu==Some(index) {self.children.menu=None;}
        if self.children.hover==Some(index) {self.children.hover=None;}
        let job = &mut self.children.jobs[index];
        *job=Job::new();
        job.id = id;
        job.handle = Some(handle);
        job.engine = engine;
        job.unclear_name = unclear_name;
        job.authority = authority;
        job.prompt[..task.len()].copy_from_slice(task);
        job.prompt_len = task.len();
        job.image_request=image_request;
        job.image_correlation=image_request.map(|request|request.correlation);
        if image_request.is_some() {
            let waiting=b"Waiting for image generation.";
            job.result[..waiting.len()].copy_from_slice(waiting);job.result_len=waiting.len();
        }
        if create {
            job.software = Some(SoftwarePlan::Queued(origin));
        } else if let Some(command) = command {
            let _ = job.broker.stage(ExecutionRequest {
                command,
                owner: self.chat_owner,
                origin,
                correlation_id: request.correlation_id,
            });
        }
        Ok(id)
    }
    // ------------------------=
    // FUNC: finish_child
    // DESC: Publishes a terminal receipt once and starts retention from the actual completion time.
    // ------------------=
    fn finish_child(&mut self, i: usize, success: bool, reason: Option<&[u8]>, now: u64) {
        let job = &mut self.children.jobs[i];
        let result = reason
            .or_else(|| {
                job.engine
                    .and_then(|e| self.children.engines[e].as_ref().map(|(_, s)| s.output()))
            })
            .unwrap_or(b"");
        job.result_len = result.len().min(job.result.len());
        job.result[..job.result_len].copy_from_slice(&result[..job.result_len]);
        job.expires = Some(now.saturating_add(RETENTION));
        if let Some(snapshot)=job.image_snapshot.as_mut().filter(|snapshot|snapshot.phase.active()) {
            snapshot.phase=super::image_service::Phase::Failed;
            snapshot.error=Some(snapshot.error.unwrap_or(super::image_service::Error::Engine));
            snapshot.artifact=None;
        }
        let mut msg = super::ProgressMessage {
            bytes: &mut [0; 160],
            length: 0,
        };
        let _ = write!(
            msg,
            "Agent {} {}. Right-click its node to inspect.",
            job.id,
            if success { "completed" } else { "failed" }
        );
        if job.image_correlation.is_some() {self.publish_image_child_progress(i);}
        else {self.chat.agent_notice(&msg.bytes[..msg.length]);}
        self.children.release(i);
    }
    // ------------------------=
    // FUNC: poll_children
    // DESC: Shares a bounded desktop slice round-robin and honors Task Manager pause and termination.
    // ------------------=
    pub fn poll_children(
        &mut self,
        owner: [u8; 16],
        session: [u8; 16],
        allowed: bool,
        now: u64,
    ) -> (bool, Option<(usize, u64, Command)>) {
        if !self.children.jobs.iter().any(|j| j.id != 0) {
            return (false, None);
        }
        if owner != self.chat_owner
            || session != self.hermes_session
            || !allowed
            || !self.chat.enabled()
        {
            self.revoke_children();
            return (true, None);
        }
        let mut changed = false;
        for i in 0..SLOTS {
            if self.children.jobs[i].expires.is_some_and(|end| now >= end) {
                self.children.jobs[i] = Job::new();
                if self.children.hover == Some(i) {self.children.hover=None;}
                if self.children.menu == Some(i) {
                    self.children.menu = None;
                }
                changed = true;
            }
        }
        let Some(i) = (0..SLOTS)
            .map(|n| (n + self.children.cursor) % SLOTS)
            .find(|i| self.children.jobs[*i].handle.is_some())
        else {
            return (changed, None);
        };
        self.children.cursor = (i + 1) % SLOTS;
        let job = &mut self.children.jobs[i];
        let h = job.handle.unwrap();
        let state = crate::runtime::with_runtime(|r| r.execution.get(h).map(|p| p.state)).flatten();
        match state {
            Some(ContextState::Waiting) => return (changed, None),
            Some(ContextState::Running | ContextState::Runnable) => {}
            _ => {
                if matches!(job.software, Some(SoftwarePlan::Executing(id)) if self.intelligence_goal == Some(id)) {
                    self.interrupt_active_intelligence();
                }
                if let Some(snapshot)=self.children.jobs[i].image_snapshot.as_mut() {
                    snapshot.phase=super::image_service::Phase::Cancelled;snapshot.artifact=None;
                }
                self.finish_child(i, false, Some(b"The process was stopped."), now);
                return (true, None);
            }
        }
        if (job.image_request.is_some() || job.image_job.is_some()) && job.image_deadline.is_none() {
            job.image_deadline=Some(now.saturating_add(1_800_000_000_000));
        }
        if job.image_deadline.is_some_and(|end|now>=end) {
            if let Some(snapshot)=job.image_snapshot.as_mut() {
                snapshot.phase=super::image_service::Phase::Failed;
                snapshot.error=Some(super::image_service::Error::Deadline);snapshot.artifact=None;
            }
            self.finish_child(i,false,Some(b"The image request reached its deadline. Please retry."),now);return (true,None);
        }
        if let Some((actor,id))=job.image_job {
            let child_id=job.id;
            match super::image_service::status(actor) {
                Ok(snapshot) if snapshot.id==id => return (self.update_child_image_snapshot(i,child_id,snapshot,now)||changed,None),
                _=>self.finish_child(i,false,Some(b"The image job is no longer available."),now),
            }
            return (true,None);
        }
        match job.software {
            Some(SoftwarePlan::Queued(origin)) => {
                if self.intelligence_goal.is_none() && self.app_owner.is_none()
                    && !self.execution.busy() && self.chat.generation_state != super::chat::GenerationState::Running
                {
                    let mut task = [0; 4096];
                    let len = job.prompt_len;
                    task[..len].copy_from_slice(&job.prompt[..len]);
                    match self.begin_native_goal(&task[..len], owner, origin, true) {
                        Ok(id) => self.children.jobs[i].software = Some(SoftwarePlan::Executing(id)),
                        Err(reason) => self.finish_child(i, false, Some(reason), now),
                    }
                    return (true, None);
                }
            }
            Some(SoftwarePlan::Executing(id)) if self.intelligence_goal != Some(id) => {
                self.finish_child(i, false, Some(b"The application creation plan was interrupted."), now);
                return (true, None);
            }
            _ => {}
        }
        if let Some(range) = job.unclear_name.take() {
            let mut message = super::ProgressMessage { bytes: &mut [0; 192], length: 0 };
            let name = core::str::from_utf8(&job.prompt[range]).unwrap_or_default();
            let _ = write!(message, "I heard “{name}”. Could you repeat the subject or type the name?");
            self.finish_child(i, true, Some(&message.bytes[..message.length]), now);
            return (true, None);
        }
        if job.broker.pending() {
            if job.image_request.is_some() && super::image_service::status(super::image_service::Actor{owner,session})
                .is_ok_and(|snapshot|snapshot.phase.active()) {return (changed,None);}
            let policy = PolicyContext {
                requester: owner,
                owner: self.chat_owner,
                chat_enabled: self.chat.enabled(),
                desktop_allowed: allowed,
            };
            match job.broker.take(policy) {
                Ok(Some(action)) => {
                    job.image_authorized=action.command==Command::ImageGenerate && job.image_request.is_some();
                    return (changed, Some((i, job.id, action.command)));
                }
                _ => {
                    self.finish_child(i, false, Some(b"The action was denied."), now);
                    return (true, None);
                }
            }
        }
        if let Some(e) = job.engine {
            let service = &mut self.children.engines[e].as_mut().unwrap().1;
            let mut budget =
                super::qwen::pump::PumpBudget::new(crate::ui::performance::monotonic_ns());
            let mut failed = false;
            while service.busy() && budget.next(crate::ui::performance::monotonic_ns()) {
                if service.poll().is_err() {
                    failed = true;
                    break;
                }
            }
            let elapsed = crate::ui::performance::monotonic_ns()
                .unwrap_or(now)
                .saturating_sub(now);
            crate::runtime::with_runtime(|r| {
                if let Some(p) = r.execution.get_mut(h) {
                    p.usage.busy_ns = p.usage.busy_ns.saturating_add(elapsed);
                    p.usage.memory_bytes = service.allocated_bytes as u64;
                }
            });
            if failed || !service.busy() {
                let success = !failed && service.completed();
                if success && super::control::protocol_output(service.output()) {
                    let proposal = Command::decode(service.output())
                        .filter(|c| !matches!(c, Command::SourceUpdateCurrent));
                    let request = job
                        .authority
                        .take()
                        .zip(proposal)
                        .and_then(|(auth, c)| auth.resolve(c, owner));
                    if let Some(request) = request {
                        if job.broker.stage(request).is_ok() {
                            return (true, None);
                        }
                    }
                    self.finish_child(
                        i,
                        false,
                        Some(b"The agent could not authorize that action."),
                        now,
                    );
                    return (true, None);
                }
                self.finish_child(
                    i,
                    success,
                    if success {
                        None
                    } else {
                        Some(b"Agent inference failed or reached its context limit.")
                    },
                    now,
                );
                return (true, None);
            }
        }
        let frame = now / 160_000_000;
        changed |= frame != self.children.frame;
        self.children.frame = frame;
        (changed, None)
    }
    // ------------------------=
    // FUNC: revoke_children
    // DESC: Cancels a delegated native plan before releasing its process or changing authentication context.
    // ------------------=
    pub(super) fn revoke_children(&mut self) {
        if self.intelligence_goal.is_some_and(|id| self.child_plan_slot(id).is_some()) {
            self.interrupt_active_intelligence();
        }
        self.children.reset();
    }

    // ------------------------=
    // FUNC: child_plan_slot
    // DESC: Resolves a live native goal to its owning child process.
    // ------------------=
    fn child_plan_slot(&self, goal: u64) -> Option<usize> {
        self.children.jobs.iter().position(|job| job.handle.is_some()
            && matches!(job.software, Some(SoftwarePlan::Executing(id)) if id == goal))
    }

    // ------------------------=
    // FUNC: child_plan_runnable
    // DESC: Honors the child process scheduler state before advancing a delegated plan.
    // ------------------=
    pub(super) fn child_plan_runnable(&self, goal: u64) -> bool {
        let Some(slot) = self.child_plan_slot(goal) else { return true; };
        let handle = self.children.jobs[slot].handle.unwrap();
        matches!(crate::runtime::with_runtime(|r| r.execution.get(handle).map(|p| p.state)).flatten(),
            Some(ContextState::Running | ContextState::Runnable))
    }

    // ------------------------=
    // FUNC: publish_child_plan
    // DESC: Retains plan progress on the originating node until the executor reports its final outcome.
    // ------------------=
    pub(super) fn publish_child_plan(&mut self, goal: u64, message: &[u8], state: Option<super::chat::GenerationState>) -> bool {
        let Some(i) = self.child_plan_slot(goal) else { return false; };
        if let Some(state) = state {
            self.finish_child(i, state == super::chat::GenerationState::Complete, Some(message),
                crate::ui::performance::monotonic_ns().unwrap_or(0));
        } else {
            let job = &mut self.children.jobs[i];
            job.result_len = message.len().min(job.result.len());
            job.result[..job.result_len].copy_from_slice(&message[..job.result_len]);
        }
        true
    }

    // ------------------------=
    // FUNC: take_child_image
    // DESC: Transfers one original image request only after this child's broker authorized it for the current session.
    // ------------------=
    pub fn take_child_image(&mut self,slot:usize,id:u64)->Option<super::image_intent::AdmittedRequest> {
        let job=self.children.jobs.get_mut(slot)?;
        if job.id!=id || job.handle.is_none() || !job.image_authorized {return None;}
        job.image_authorized=false;
        let mut request=job.image_request.take()?;
        request.surface=super::image_intent::Surface::Agent;
        (request.owner==self.chat_owner && request.session==self.hermes_session && self.chat.enabled()).then_some(request)
    }
    // ------------------------=
    // FUNC: child_image_result
    // DESC: Tracks the actual image job through durable completion, with cancellation owned by its child process.
    // ------------------=
    pub fn child_image_result(&mut self,slot:usize,id:u64,result:Result<u64,super::image_service::Error>,now:u64) {
        let Some(job)=self.children.jobs.get_mut(slot).filter(|job|job.id==id&&job.handle.is_some()) else{return;};
        if job.image_request.is_some() || job.image_authorized
            || job.broker.finish(Command::ImageGenerate,result.is_ok()).is_err() {return;}
        match result {
            Ok(image)=>job.image_job=Some((super::image_service::Actor{owner:self.chat_owner,session:self.hermes_session},image)),
            Err(error)=>self.finish_child(slot,false,Some(crate::ui::image_generation::error_text(error)),now),
        }
    }

    // ------------------------=
    // FUNC: update_child_image_snapshot
    // DESC: Accepts only monotonic progress for the exact authorized child job and retains its committed artifact through release.
    // ------------------=
    fn update_child_image_snapshot(&mut self,slot:usize,id:u64,snapshot:super::image_service::Snapshot,now:u64)->bool {
        use super::image_service::{Origin,Phase};
        let Some(job)=self.children.jobs.get_mut(slot).filter(|job|job.id==id && job.handle.is_some()) else{return false;};
        if !self.chat.enabled() || snapshot.actor.owner!=self.chat_owner || snapshot.actor.session!=self.hermes_session
            || job.image_job!=Some((snapshot.actor,snapshot.id)) || job.image_correlation!=Some(snapshot.correlation)
            || snapshot.origin!=Origin::Agent || (snapshot.phase==Phase::Complete)!=snapshot.artifact.is_some() {return false;}
        if let Some(previous)=job.image_snapshot {
            if previous==snapshot || image_phase_rank(snapshot.phase)<image_phase_rank(previous.phase)
                || previous.phase==Phase::Denoising && snapshot.phase==Phase::Denoising && snapshot.step<previous.step
                || previous.phase==Phase::Cancelling && !matches!(snapshot.phase,Phase::Cancelling|Phase::Cancelled|Phase::Failed) {return false;}
        }
        job.image_snapshot=Some(snapshot);
        let mut message=[0;256];
        let length=crate::ui::image_generation::message(crate::ui::image_generation::View{
            actor:snapshot.actor,job:Some(snapshot),error:None,visible:true},&mut message);
        if snapshot.phase.active() {
            job.result[..length].copy_from_slice(&message[..length]);job.result_len=length;
            self.publish_image_child_progress(slot);
        } else {
            self.finish_child(slot,snapshot.phase==Phase::Complete,Some(&message[..length]),now);
        }
        true
    }

    // ------------------------=
    // FUNC: acceptance_child_image_snapshot
    // DESC: Lets the host harness feed typed native-worker observations through the production child receipt boundary.
    // ------------------=
    #[cfg(not(target_os="none"))]
    pub fn acceptance_child_image_snapshot(&mut self,slot:usize,id:u64,snapshot:super::image_service::Snapshot,now:u64)->bool {
        self.update_child_image_snapshot(slot,id,snapshot,now)
    }
    // ------------------------=
    // FUNC: child_action_result
    // DESC: Associates the actual desktop dispatch outcome with its original still-live child.
    // ------------------=
    pub fn child_action_result(
        &mut self,
        i: usize,
        id: u64,
        command: Command,
        success: Option<bool>,
        now: u64,
    ) {
        if self.children.jobs[i].id != id || self.children.jobs[i].handle.is_none() {
            return;
        }
        let ok = success == Some(true);
        let _ = self.children.jobs[i].broker.finish(command, ok);
        self.finish_child(
            i,
            ok,
            Some(if success.is_none() {
                b"Action requires an interactive confirmation."
            } else {
                command.result(ok)
            }),
            now,
        );
    }
    // ------------------------=
    // FUNC: inspect_child
    // DESC: Copies the selected task and retained output to the scrollable parent timeline.
    // ------------------=
    pub fn inspect_child(&mut self, i: usize) {
        let job = &self.children.jobs[i];
        if job.id!=0 && job.image_correlation.is_some() {
            self.publish_image_child_progress(i);self.children.menu=None;return;
        }
        if job.id != 0 {
            self.chat.agent_notice(&job.prompt[..job.prompt_len]);
            self.chat.agent_notice(if job.handle.is_some() && job.result_len == 0 {
                b"Agent is running."
            } else {
                &job.result[..job.result_len]
            });
        }
        self.children.menu = None;
    }
}
