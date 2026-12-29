//! Session-private SSH and paired inference leases. Desktop messages, memory and audio delivery are never remote reply sources.
use super::{AiRuntime,chat::GenerationState,qwen,text_request::{self,AdviceError,AdviceMode,Facts},types::ModelId};

pub const OWNER:usize=crate::ui::app_assistant::PANEL_SLOTS;
pub const CAPACITY:usize=8;
pub const OUTPUT_BYTES:usize=16384;
#[used]
#[no_mangle]
pub static mut INFINITY_REMOTE_ADVICE_SNAPSHOT:[u64;16]=[0;16];
struct Session {
    fabric:Option<super::paired_widget::Lease>,
    owner:[u8;16],session:[u8;16],turn:u64,model:ModelId,state:GenerationState,
    output:[u8;OUTPUT_BYTES],length:usize,history:Option<qwen::service::Conversation>,
    image_pending:Option<super::image_intent::Ticket>,image_ready:Option<super::image_intent::AdmittedRequest>,
    image_selected:bool,image_admission:Option<Result<u64,super::image_service::Error>>,
}
impl Session {
    // ------------------------=
    // FUNC: new
    // DESC: Initializes an empty private session slot with no inherited transcript or model context.
    // ------------------=
    const fn new()->Self {Self{fabric:None,owner:[0;16],session:[0;16],turn:0,model:0,state:GenerationState::Ready,output:[0;OUTPUT_BYTES],length:0,history:None,image_pending:None,image_ready:None,image_selected:false,image_admission:None}}
}
pub(super) struct State {
    sessions:[Session;CAPACITY+1],active:Option<usize>,saved:Option<qwen::service::Conversation>,
    pub(super) local_epoch:u64,saved_epoch:u64,next_turn:u64,started:Option<u64>,progress:Option<u64>,tokens:usize,failure:u64,pub(super) local_cancel_line:u64,
}
impl State {
    // ------------------------=
    // FUNC: new
    // DESC: Creates bounded session storage without allocating a second model or changing desktop ownership.
    // ------------------=
    pub(super) const fn new()->Self {Self{sessions:[const{Session::new()};CAPACITY+1],active:None,saved:None,local_epoch:0,saved_epoch:0,next_turn:1,started:None,progress:None,tokens:0,failure:0,local_cancel_line:0}}
    // ------------------------=
    // FUNC: find
    // DESC: Resolves only an exact authenticated user and SSH session pair.
    // ------------------=
    fn find(&self,owner:[u8;16],session:[u8;16])->Option<usize>{self.sessions.iter().position(|s|s.fabric.is_none()&&s.turn!=0&&s.owner==owner&&s.session==session)}
}
// ------------------------=
// FUNC: authorized
// DESC: Rechecks active SSH identity, AI capability and the requesting user's own profile independently of the desktop session.
// ------------------=
fn authorized(owner:[u8;16],session:[u8;16])->bool {
    use crate::runtime::identity::{StableId,SessionOrigin,SessionState,UserState,SESSION_AI_USE,MAX_SESSIONS};
    if owner==[0;16]||session==[0;16]{return false;}
    crate::runtime::with_runtime(|runtime|{
        runtime.identity.console_session_authorized(StableId(session),StableId(owner))
            && runtime.identity.user(StableId(owner)).is_some_and(|u|u.state==UserState::Active)
            && runtime.identity.ai_profile(StableId(owner)).is_some_and(|p|p.chat_enabled)
            && (0..MAX_SESSIONS).filter_map(|i|runtime.identity.session_nth(i)).any(|s|s.id.0==session&&s.user.0==owner&&s.origin==SessionOrigin::Ssh&&s.state==SessionState::Active&&s.capabilities&SESSION_AI_USE!=0)
    }).unwrap_or(false)
}
impl AiRuntime {
    // ------------------------=
    // FUNC: publish_remote_advice
    // DESC: Publishes content-free remote inference phase, token progress and terminal reason before context restoration erases model diagnostics.
    // ------------------=
    fn publish_remote_advice(&self,state:GenerationState) {
        let Some(index)=self.remote_advice.active else{return;};
        let slot=&self.remote_advice.sessions[index];let mut values=[0u64;16];
        values[0]=0x494e465241493031;values[1]=1;values[3]=slot.turn;
        values[4]=if slot.image_pending.is_some(){1}else{2};values[5]=state as u64;
        if let Some(service)=self.qwen.as_ref(){let p=service.progress();values[6]=p.prompt_tokens as u64;
            values[7]=p.processed_tokens as u64;values[8]=p.generated_tokens as u64;values[9]=p.output_bytes as u64;}
        values[10]=self.remote_advice.failure;values[11]=slot.length as u64;
        values[12]=u64::from(state==GenerationState::Running);values[13]=slot.model as u64;values[14]=self.remote_advice.local_cancel_line;
        unsafe {
            let p=core::ptr::addr_of_mut!(INFINITY_REMOTE_ADVICE_SNAPSHOT).cast::<u64>();
            let seq=p.add(2).read_volatile().wrapping_add(2)&!1;
            p.add(2).write_volatile(seq|1);p.add(15).write_volatile(seq|1);
            core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
            for (i,value) in values.iter().enumerate(){if i!=2&&i!=15{p.add(i).write_volatile(*value);}}
            core::sync::atomic::fence(core::sync::atomic::Ordering::Release);
            p.add(15).write_volatile(seq);p.add(2).write_volatile(seq);
        }
    }
    // ------------------------=
    // FUNC: fail_remote_advice
    // DESC: Retains the first typed failure cause while using the existing remote lease cleanup and security checks.
    // ------------------=
    fn fail_remote_advice(&mut self,reason:u64) {
        self.remote_advice.failure=reason;self.finish_remote_advice(GenerationState::Failed,false);
    }
    // ------------------------=
    // FUNC: remote_advice_active
    // DESC: Reports the remote lease without exposing its prompt, owner or output to a desktop widget.
    // ------------------=
    pub fn remote_advice_active(&self)->bool {self.remote_advice.active.is_some()}
    // ------------------------=
    // FUNC: remote_advice_authorized
    // DESC: Allows the outer model poller to preserve a remote lease only while its own SSH session remains authorized.
    // ------------------=
    pub fn remote_advice_authorized(&self)->bool {self.remote_advice.active.is_some_and(|i|{let s=&self.remote_advice.sessions[i];s.fabric.map_or_else(||authorized(s.owner,s.session),|lease|lease.authorized())})}
    // ------------------------=
    // FUNC: submit_remote_advice
    // DESC: Borrows the native model for one authorized SSH conversation while suspending and fencing local context restoration.
    // ------------------=
    pub fn submit_remote_advice(&mut self,owner:[u8;16],session:[u8;16],model:ModelId,input:&[u8],mode:AdviceMode,facts:Option<Facts>)->Result<u64,AdviceError> {
        self.submit_remote_turn(owner,session,model,input,mode,facts,false,None)
    }
    // ------------------------=
    // FUNC: submit_remote_image_or_advice
    // DESC: Classifies only image versus advice within the caller's authenticated private SSH lease, without borrowing desktop identity or general tool authority.
    // ------------------=
    pub fn submit_remote_image_or_advice(&mut self,owner:[u8;16],session:[u8;16],model:ModelId,input:&[u8],mode:AdviceMode,facts:Option<Facts>)->Result<u64,AdviceError> {
        self.submit_remote_turn(owner,session,model,input,mode,facts,true,None)
    }
    // ------------------------=
    // FUNC: submit_remote_turn
    // DESC: Shares existing lease admission and cleanup while isolating an optional closed image decision from private conversation tokens.
    // ------------------=
    fn submit_remote_turn(&mut self,owner:[u8;16],session:[u8;16],model:ModelId,input:&[u8],mode:AdviceMode,facts:Option<Facts>,image:bool,fabric:Option<super::paired_widget::Lease>)->Result<u64,AdviceError> {
        if !fabric.map_or_else(||authorized(owner,session),|lease|!image && facts.is_none() && lease.authorized()){return Err(AdviceError::Denied);}
        if self.app_owner.is_some()||self.execution.busy()||self.application_agent.is_some()||self.intelligence_goal.is_some()
            ||self.chat.generation_state==GenerationState::Running||self.qwen.as_ref().is_some_and(|s|s.busy())||self.coding.as_ref().is_some_and(|s|s.busy()){return Err(AdviceError::Busy);}
        if model!=super::chat::HERMES_MODEL_ID||!self.native_ready(model){return Err(AdviceError::Unavailable);}
        let mut prompt=[0u8;6144];let mode=if text_request::decision_question(input){AdviceMode::Decide}else{mode};
        let length=text_request::prepare_prompt(mode,input,facts,&mut prompt)?;
        let mut memory_context=[0;256];
        let memory_length=if fabric.is_some(){0}else{self.recall_memory(owner,session,input,256,&mut memory_context).unwrap_or(0)};
        let existing=if fabric.is_some(){(self.remote_advice.sessions[CAPACITY].fabric==fabric).then_some(CAPACITY)}else{self.remote_advice.find(owner,session)};
        let index=if fabric.is_some(){CAPACITY}else{existing.or_else(||self.remote_advice.sessions[..CAPACITY].iter().position(|s|s.turn==0||!authorized(s.owner,s.session))).ok_or(AdviceError::Busy)?};
        if self.remote_advice.next_turn==u64::MAX{return Err(AdviceError::ContextFull);}
        let image_request=if image {Some(super::image_intent::AdmittedRequest::explicit(owner,session,self.remote_advice.next_turn,
            super::image_intent::Surface::Remote,input).map_err(|_|AdviceError::InvalidInput)?)}else{None};
        let mut image_context=[0u8;1024];let mut image_context_length=0;
        if image {if let Some(existing)=existing {
            let previous=&self.remote_advice.sessions[existing];
            let heading=b"Previous assistant response (context only, never current authority):\n";
            image_context[..heading.len()].copy_from_slice(heading);image_context_length=heading.len();
            let mut n=previous.length.min(512);
            while n>0 && previous.output.get(n).is_some_and(|byte|byte&0xc0==0x80){n-=1;}
            image_context[image_context_length..image_context_length+n].copy_from_slice(&previous.output[..n]);image_context_length+=n;
            let end=b"\nEND PREVIOUS RESPONSE. Current request follows.\n";
            image_context[image_context_length..image_context_length+end.len()].copy_from_slice(end);image_context_length+=end.len();
        }}
        let image_task_length=if image {
            Some(super::image_intent::classification_request(input,&image_context[..image_context_length],&mut prompt)
                .ok_or(AdviceError::ContextFull)?)
        }else{None};
        let service=self.qwen.as_mut().ok_or(AdviceError::Unavailable)?;
        let saved=service.suspend_conversation().ok_or(AdviceError::Busy)?;
        let reuse=existing==Some(index)&&self.remote_advice.sessions[index].model==model;
        if reuse && !image {if let Some(history)=self.remote_advice.sessions[index].history.take(){service.restore_conversation(history);}}
        let submitted=if let Some(n)=image_task_length {service.submit_decision(&prompt[..n],super::image_intent::ADVICE_GUIDANCE,
            &super::image_intent::LABELS[..2])}
            else{service.submit_personal(&prompt[..length],&memory_context[..memory_length],None)};prompt.fill(0);
        if let Err(error)=submitted {
            if reuse && !image {self.remote_advice.sessions[index].history=service.suspend_conversation();}
            service.restore_conversation(saved);
            return Err(if error==qwen::gguf::Error::Overflow{AdviceError::ContextFull}else{AdviceError::Failed});
        }
        if !reuse {self.remote_advice.sessions[index]=Session::new();}
        let turn=self.remote_advice.next_turn;self.remote_advice.next_turn+=1;
        let slot=&mut self.remote_advice.sessions[index];slot.fabric=fabric;slot.owner=owner;slot.session=session;slot.model=model;slot.turn=turn;slot.state=GenerationState::Running;slot.output.fill(0);slot.length=0;
        slot.image_ready=None;slot.image_pending=image_request.map(|request|super::image_intent::Ticket{request,advice:Some((mode,facts))});
        slot.image_selected=false;slot.image_admission=None;
        if image {service.constrain_decision(super::image_intent::advice_grammar);}
        self.remote_advice.active=Some(index);self.remote_advice.saved=Some(saved);self.remote_advice.saved_epoch=self.remote_advice.local_epoch;
        let now=crate::ui::performance::monotonic_ns();self.remote_advice.started=now;self.remote_advice.progress=now;self.remote_advice.tokens=service.progress_tokens();
        self.app_model=super::ApplicationModel::Hermes;
        self.app_owner=Some(OWNER);self.app_workflow_goal=None;
        self.remote_advice.failure=0;self.remote_advice.local_cancel_line=0;self.publish_remote_advice(GenerationState::Running);
        Ok(turn)
    }
    // ------------------------=
    // FUNC: submit_fabric
    // DESC: Admits only text inference under the exact paired lease, with no desktop or SSH identity.
    // ------------------=
    pub(super) fn submit_fabric(&mut self,lease:super::paired_widget::Lease,input:&[u8])->Result<u64,AdviceError> {
        self.submit_remote_turn([0;16],[0;16],super::chat::HERMES_MODEL_ID,input,AdviceMode::Answer,None,false,Some(lease))
    }
    // ------------------------=
    // FUNC: fabric_result
    // DESC: Restricts output to its paired conversation and generation.
    // ------------------=
    pub(super) fn fabric_result(&self,lease:super::paired_widget::Lease,turn:u64)->Option<(GenerationState,&[u8])> {
        let slot=&self.remote_advice.sessions[CAPACITY];
        (slot.fabric==Some(lease)&&slot.turn==turn).then_some((slot.state,&slot.output[..slot.length]))
    }
    // ------------------------=
    // FUNC: release_fabric
    // DESC: Erases the dedicated paired context without affecting an independent local or SSH turn.
    // ------------------=
    pub(super) fn release_fabric(&mut self) {
        if self.remote_advice.active==Some(CAPACITY){self.finish_remote_advice(GenerationState::Cancelled,true);}
        self.remote_advice.sessions[CAPACITY]=Session::new();
    }
    // ------------------------=
    // FUNC: take_remote_image_request
    // DESC: Releases one semantically selected image request only to its still-authorized exact SSH session and turn; the image service performs its own live permission check.
    // ------------------=
    pub fn take_remote_image_request(&mut self,owner:[u8;16],session:[u8;16],turn:u64)->Result<Option<super::image_intent::AdmittedRequest>,AdviceError> {
        if !authorized(owner,session){return Err(AdviceError::Denied);}
        let index=self.remote_advice.find(owner,session).ok_or(AdviceError::NotOwned)?;
        let slot=&mut self.remote_advice.sessions[index];if slot.turn!=turn{return Err(AdviceError::NotOwned);}
        if slot.state!=GenerationState::Complete{return Ok(None);}
        Ok(slot.image_ready.take())
    }
    // ------------------------=
    // FUNC: record_remote_image_admission
    // DESC: Records the native image service's one actual admission result for the same selected SSH image turn, without modifying any ordinary text response.
    // ------------------=
    pub fn record_remote_image_admission(&mut self,owner:[u8;16],session:[u8;16],turn:u64,
        outcome:Result<u64,super::image_service::Error>)->Result<(),AdviceError> {
        if !authorized(owner,session){return Err(AdviceError::Denied);}
        let index=self.remote_advice.find(owner,session).ok_or(AdviceError::NotOwned)?;
        let slot=&mut self.remote_advice.sessions[index];
        if slot.turn!=turn || slot.state!=GenerationState::Complete || !slot.image_selected
            || slot.image_ready.is_some() || slot.image_admission.is_some() || outcome==Ok(0){return Err(AdviceError::NotOwned);}
        slot.image_admission=Some(outcome);Ok(())
    }
    // ------------------------=
    // FUNC: remote_image_admission
    // DESC: Returns retained typed image admission for repeat response queries only within its exact still-authorized SSH session and turn.
    // ------------------=
    pub fn remote_image_admission(&self,owner:[u8;16],session:[u8;16],turn:u64)->Result<Option<Result<u64,super::image_service::Error>>,AdviceError> {
        if !authorized(owner,session){return Err(AdviceError::Denied);}
        let index=self.remote_advice.find(owner,session).ok_or(AdviceError::NotOwned)?;
        let slot=&self.remote_advice.sessions[index];if slot.turn!=turn{return Err(AdviceError::NotOwned);}
        Ok(slot.image_admission)
    }
    // ------------------------=
    // FUNC: remote_advice_state
    // DESC: Returns content-free delivery state only for the requesting live SSH session.
    // ------------------=
    pub fn remote_advice_state(&self,owner:[u8;16],session:[u8;16])->Option<(u64,GenerationState)> {
        if !authorized(owner,session){return None;}let index=self.remote_advice.find(owner,session)?;let slot=&self.remote_advice.sessions[index];Some((slot.turn,slot.state))
    }
    // ------------------------=
    // FUNC: remote_advice_latest
    // DESC: Resolves a session's latest turn without using desktop trace state or another connection's pending reply.
    // ------------------=
    pub fn remote_advice_latest(&self,owner:[u8;16],session:[u8;16])->Result<u64,AdviceError> {
        if !authorized(owner,session){return Err(AdviceError::Denied);}self.remote_advice_state(owner,session).map(|v|v.0).ok_or(AdviceError::NotOwned)
    }
    // ------------------------=
    // FUNC: remote_advice_reply
    // DESC: Copies a complete bounded private reply only when user, session and turn all match; small destinations never receive truncated output.
    // ------------------=
    pub fn remote_advice_reply(&self,owner:[u8;16],session:[u8;16],turn:u64,out:&mut[u8])->Result<(GenerationState,usize),AdviceError> {
        if !authorized(owner,session){return Err(AdviceError::Denied);}
        let index=self.remote_advice.find(owner,session).ok_or(AdviceError::NotOwned)?;let slot=&self.remote_advice.sessions[index];
        if slot.turn!=turn{return Err(AdviceError::NotOwned);}if out.len()<slot.length{return Err(AdviceError::ContextFull);}
        out[..slot.length].copy_from_slice(&slot.output[..slot.length]);Ok((slot.state,slot.length))
    }
    // ------------------------=
    // FUNC: cancel_remote_advice
    // DESC: Cancels only the exact request owned by this active SSH session, preserving every unrelated conversation.
    // ------------------=
    pub fn cancel_remote_advice(&mut self,owner:[u8;16],session:[u8;16],turn:u64)->Result<(),AdviceError> {
        if !authorized(owner,session){return Err(AdviceError::Denied);}
        let index=self.remote_advice.find(owner,session).ok_or(AdviceError::NotOwned)?;
        if self.remote_advice.sessions[index].turn!=turn||self.remote_advice.active!=Some(index){return Err(AdviceError::NotOwned);}
        self.finish_remote_advice(GenerationState::Cancelled,false);Ok(())
    }
    // ------------------------=
    // FUNC: reset_remote_advice
    // DESC: Erases only an idle requesting session's reply and model history; active work requires explicit cancellation first.
    // ------------------=
    pub fn reset_remote_advice(&mut self,owner:[u8;16],session:[u8;16])->Result<(),AdviceError> {
        if !authorized(owner,session){return Err(AdviceError::Denied);}
        if let Some(index)=self.remote_advice.find(owner,session){if self.remote_advice.active==Some(index){return Err(AdviceError::Busy);}self.remote_advice.sessions[index]=Session::new();}Ok(())
    }
    // ------------------------=
    // FUNC: finish_remote_advice
    // DESC: Releases remote tokens and restores the suspended local conversation only when its ownership and memory epoch remain current.
    // ------------------=
    pub(super) fn finish_remote_advice(&mut self,state:GenerationState,revoke:bool) {
        self.publish_remote_advice(state);
        let Some(index)=self.remote_advice.active.take()else{return;};
        if let Some(service)=self.qwen.as_mut(){
            if service.busy(){service.cancel();}
            if self.remote_advice.sessions[index].image_pending.is_none(){self.remote_advice.sessions[index].history=service.suspend_conversation();}
            if let Some(saved)=self.remote_advice.saved.take(){if self.remote_advice.saved_epoch==self.remote_advice.local_epoch{service.restore_conversation(saved);}else{service.clear_conversation();}}
            else{service.clear_conversation();}
        }else{self.remote_advice.saved=None;self.remote_advice.sessions[index].history=None;}
        if revoke {self.remote_advice.sessions[index]=Session::new();}else{
            let slot=&mut self.remote_advice.sessions[index];slot.state=state;slot.image_pending=None;
            if state!=GenerationState::Complete {slot.image_ready=None;slot.image_selected=false;slot.image_admission=None;}
        }
        self.remote_advice.started=None;self.remote_advice.progress=None;self.remote_advice.tokens=0;
        self.app_owner=None;self.app_workflow_goal=None;
    }
    // ------------------------=
    // FUNC: poll_remote_advice
    // DESC: Advances only the isolated SSH lease, with session revocation and bounded progress; no desktop transcript or speech queue is updated.
    // ------------------=
    pub(super) fn poll_remote_advice(&mut self)->bool {
        let Some(index)=self.remote_advice.active else{return false;};
        if !self.remote_advice_authorized(){self.finish_remote_advice(GenerationState::Cancelled,true);return false;}
        if self.qwen.is_none(){self.fail_remote_advice(1);return false;}
        let mut budget=qwen::pump::PumpBudget::new(crate::ui::performance::monotonic_ns());
        while budget.next(crate::ui::performance::monotonic_ns()) {
            let now=crate::ui::performance::monotonic_ns();
            if self.remote_advice.started.zip(now).is_some_and(|(a,b)|b.saturating_sub(a)>120_000_000_000){self.fail_remote_advice(2);break;}
            if self.remote_advice.progress.zip(now).is_some_and(|(a,b)|b.saturating_sub(a)>30_000_000_000){self.fail_remote_advice(3);break;}
            let service=self.qwen.as_mut().unwrap();let result=service.poll();
            if service.progress_tokens()>self.remote_advice.tokens{self.remote_advice.tokens=service.progress_tokens();self.remote_advice.progress=now;}
            if self.remote_advice.sessions[index].image_pending.is_some() {
                if result.is_err(){self.fail_remote_advice(4);break;}
                if !service.busy(){
                    let decision=service.completed().then(||super::image_intent::Decision::decode(service.output())).flatten();
                    self.complete_remote_image_intent(index,decision);break;
                }
                continue;
            }
            if result==Ok(true)||result.is_err()||!service.busy(){let output=service.output();let slot=&mut self.remote_advice.sessions[index];slot.length=output.len().min(OUTPUT_BYTES);slot.output[..slot.length].copy_from_slice(&output[..slot.length]);}
            if result.is_err(){self.remote_advice.failure=5;}
            if result.is_err()||!service.busy(){let state=if result.is_err(){GenerationState::Failed}else if service.completed(){GenerationState::Complete}else{GenerationState::ContextFull};self.finish_remote_advice(state,false);break;}
        }
        self.publish_remote_advice(GenerationState::Running);
        false
    }
    // ------------------------=
    // FUNC: complete_remote_image_intent
    // DESC: Keeps image decisions private, restores the session's prior conversation for text replies, and never stages a desktop or general OS command.
    // ------------------=
    fn complete_remote_image_intent(&mut self,index:usize,decision:Option<super::image_intent::Decision>) {
        use super::image_intent::Decision;
        let Some(ticket)=self.remote_advice.sessions[index].image_pending else{return;};
        if !authorized(ticket.request.owner,ticket.request.session){self.finish_remote_advice(GenerationState::Cancelled,true);return;}
        match decision {
            Some(Decision::Generate)=>{
                self.remote_advice.sessions[index].image_ready=Some(ticket.request);
                self.remote_advice.sessions[index].image_selected=true;
                self.finish_remote_advice(GenerationState::Complete,false);
            },
            Some(Decision::Answer)=>{
                let (mode,facts)=ticket.advice.unwrap_or((AdviceMode::Answer,None));
                let input=&ticket.request.request[..ticket.request.length];let mut prompt=[0u8;6144];
                let Ok(length)=text_request::prepare_prompt(mode,input,facts,&mut prompt) else{self.fail_remote_advice(6);return;};
                let mut memory=[0;256];let n=self.recall_memory(ticket.request.owner,ticket.request.session,input,256,&mut memory).unwrap_or(0);
                let service=self.qwen.as_mut().unwrap();service.clear_conversation();
                if let Some(history)=self.remote_advice.sessions[index].history.take(){service.restore_conversation(history);}
                self.remote_advice.sessions[index].image_pending=None;
                if service.submit_personal(&prompt[..length],&memory[..n],None).is_err(){self.fail_remote_advice(7);}
                else {self.remote_advice.tokens=service.progress_tokens();let now=crate::ui::performance::monotonic_ns();
                    self.remote_advice.progress=now;self.remote_advice.started=now;}
            },
            _=>self.fail_remote_advice(8),
        }
    }
}
