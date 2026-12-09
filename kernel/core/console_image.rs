//! Shared image intent dispatch, honest progress and authorized result opening for shell and widget.
use super::*;
use crate::runtime::{execution::SecurityIdentity,capability::CapabilityType};
use crate::runtime::ai::{image_service as service,image_intent::{AdmittedRequest,Surface}};
use crate::ui::image_generation::{self as image,Action,View};
#[path="console_image_delivery.rs"] mod routing;

#[derive(Clone,Copy)]
struct Delivery {actor:service::Actor,id:u64,terminal:bool,last:Option<service::Snapshot>,done:bool}
static mut DELIVERY:Option<Delivery>=None;
static mut FAILED_VOICE_TURN:Option<(service::Actor,u64)>=None;
static mut PENDING_ROUTE:Option<routing::Route>=None;
static mut IMAGE_SPEECH:routing::Speech=routing::Speech::new();
static mut CHILD_IMAGE_DELIVERY:routing::ChildDelivery=routing::ChildDelivery::new();

impl ConsoleRuntime {
    // ------------------------=
    // FUNC: image_actor
    // DESC: Captures the full authenticated identity rather than a display name or model-supplied owner.
    // ------------------=
    fn image_actor(&self)->service::Actor {service::Actor{owner:self.current_user.0,session:self.current_session.0}}
    // ------------------------=
    // FUNC: image_error
    // DESC: Publishes a typed shell failure and a recoverable widget notice without changing the user's draft.
    // ------------------=
    fn image_error(&mut self,error:service::Error,widget:bool) {
        use crate::runtime::console_execution::Diagnostic;
        self.output.fail(match error {service::Error::Denied=>Diagnostic::Denied,service::Error::InvalidPrompt=>Diagnostic::Syntax,
            service::Error::Busy|service::Error::Memory|service::Error::ProcessorCapacity=>Diagnostic::Capacity,_=>Diagnostic::Unavailable});
        self.output.write_line(image::error_text(error));
        if widget {image::publish(View{actor:self.image_actor(),job:None,error:Some(error),visible:true});}
    }
    // ------------------------=
    // FUNC: image_command
    // DESC: Routes simple explicit image commands through the same typed image request as semantic widget intent.
    // ------------------=
    pub(super) fn image_command(&mut self,input:&[u8])->bool {
        let input=input.trim_ascii();
        let rest=if input==b"image"||input==b"ai image" {b"help".as_slice()}
            else if let Some(rest)=input.strip_prefix(b"image ").or_else(||input.strip_prefix(b"ai image ")) {rest.trim_ascii()}
            else {return false;};
        if rest==b"help" {
            self.output.write_line(b"image PROMPT       Generate a local 1024x1024 PNG in Documents.");
            self.output.write_line(b"image --size 512 PROMPT   Generate a faster 512x512 draft.");
            self.output.write_line(b"image --size 1024 PROMPT  Generate a full-resolution image.");
            self.output.write_line(b"image --format bmp PROMPT  Save BMP instead of PNG.");
            self.output.write_line(b"image status       Show actual progress or the saved image path.");
            self.output.write_line(b"image cancel       Cancel this session's current image.");
            self.output.write_line(b"image open         Open this session's saved image in Preview.");
            self.output.write_line(b"Example: image a watercolor of a quiet mountain lake");
            return true;
        }
        if !self.workplace_authorized(true)||!self.ai_chat_allowed(){self.image_error(service::Error::Denied,false);return true;}
        match rest {
            b"status"=>match service::status(self.image_actor()) {Ok(job)=>self.print_image_status(job),Err(error)=>self.image_error(error,false)},
            b"cancel"=>match service::status(self.image_actor()) {
                Ok(job)=>match service::cancel(self.image_actor(),job.id) {
                    Ok(true)=>self.output.write_line(b"Image cancellation requested. No result will be saved."),
                    Ok(false)=>self.output.write_line(b"This image job is already finished."),Err(error)=>self.image_error(error,false)},
                Err(error)=>self.image_error(error,false)},
            b"open"=>match service::status(self.image_actor()) {
                Ok(job) if job.phase==service::Phase::Complete=>{
                    if let Some(artifact)=job.artifact {self.open_image_result(artifact,false);}
                },
                Ok(job)=>self.print_image_status(job),Err(error)=>self.image_error(error,false)},
            prompt=>{
                let prompt=prompt.strip_prefix(b"generate ").unwrap_or(prompt);
                if self.output.remote.is_some() {
                    let correlation=crate::runtime::ai::qwen::workers::clock_ns().max(1);
                    match AdmittedRequest::explicit(self.current_user.0,self.current_session.0,correlation,Surface::Remote,prompt) {
                        Ok(request)=>{self.submit_admitted_image(request);},
                        Err(_)=>self.image_error(service::Error::InvalidPrompt,false),
                    }
                } else {
                    let result=crate::runtime::ai::with_ai_runtime(|ai|ai.admit_image_command(self.current_user.0,self.current_session.0,prompt,Surface::Console));
                    match result {
                        Ok(correlation)=>{
                            unsafe{PENDING_ROUTE=Some(routing::Route{actor:self.image_actor(),correlation,terminal:self.command_terminal_visible()});}
                            self.output.write_line(b"Image request admitted. Use image status to follow progress.");
                        },
                        Err(crate::runtime::ai::image_intent::Error::Denied)=>self.image_error(service::Error::Denied,false),
                        Err(crate::runtime::ai::image_intent::Error::Busy)=>self.image_error(service::Error::Busy,false),
                        Err(_)=>self.image_error(service::Error::InvalidPrompt,false),
                    }
                }
            }
        }
        true
    }
    // ------------------------=
    // FUNC: dispatch_image_generation
    // DESC: Consumes the one-shot authorized native image intent only after the broker dispatches ImageGenerate.
    // ------------------=
    pub(super) fn dispatch_image_generation(&mut self)->bool {
        let Some(request)=crate::runtime::ai::with_ai_runtime(|ai|ai.take_image_request()) else{return false;};
        let voice_turn=crate::runtime::ai::with_ai_runtime(|ai|
            (ai.active_control_origin()==Some(crate::runtime::ai::kit::RequestOrigin::Voice),ai.chat.turn_id()));
        let result=self.submit_admitted_image(request);
        unsafe{FAILED_VOICE_TURN=if !result && voice_turn.0 {Some((self.image_actor(),voice_turn.1))}else{None};}
        result
    }
    // ------------------------=
    // FUNC: submit_admitted_image
    // DESC: Keeps original request bytes and subject binding intact across explicit and semantic image entrypoints.
    // ------------------=
    pub(super) fn submit_admitted_image(&mut self,request:AdmittedRequest)->bool {
        self.submit_admitted_image_result(request).is_ok()
    }
    // ------------------------=
    // FUNC: submit_admitted_image_result
    // DESC: Returns the typed admission outcome so a private SSH lease can repeat its receipt without resubmitting work.
    // ------------------=
    pub(super) fn submit_admitted_image_result(&mut self,mut request:AdmittedRequest)->Result<u64,service::Error> {
        let widget=request.surface==Surface::Widget;
        let terminal=if request.surface==Surface::Console {
            let explicit=unsafe{(&mut *(&raw mut PENDING_ROUTE)).take()}.and_then(|route|route.terminal(self.image_actor(),request.correlation));
            explicit.or_else(||self.llm_reply.filter(|reply|reply.owner==request.owner&&reply.session==request.session
                &&reply.owner==self.current_user.0&&reply.session==self.current_session.0
                &&crate::runtime::ai::with_ai_runtime(|ai|ai.chat.turn_id()==reply.turn)).map(|reply|reply.terminal)).unwrap_or(false)
        } else {false};
        let _capture=crate::ui::command_terminal::Capture::new(terminal);
        if request.owner!=self.current_user.0||request.session!=self.current_session.0
            || request.length>request.request.len() {self.image_error(service::Error::Denied,widget);request.request.fill(0);return Err(service::Error::Denied);}
        let options=match crate::runtime::ai::image_generation::options::resolve(&request.request[..request.length]) {
            Ok(value)=>value,Err(())=>{self.image_error(service::Error::InvalidPrompt,widget);request.request.fill(0);return Err(service::Error::InvalidPrompt);},
        };
        let actor=self.image_actor();let now=crate::runtime::ai::qwen::workers::clock_ns();
        let result=service::submit(service::Request{format:options.format,actor,origin:match request.surface {
            Surface::Widget=>service::Origin::Widget,Surface::Console=>service::Origin::Console,Surface::Remote=>service::Origin::Remote,Surface::Agent=>service::Origin::Agent},
            correlation:request.correlation,prompt:options.prompt,seed:now^request.correlation,
            width:options.size,height:options.size,deadline_ns:now.saturating_add(1_800_000_000_000)});
        request.request.fill(0);
        match result {
            Ok(id)=>{
                if matches!(request.surface,Surface::Widget|Surface::Console) {
                    unsafe{DELIVERY=Some(Delivery{actor,id,terminal,last:None,done:false});}
                    if widget {image::publish(View{actor,job:service::status(actor).ok(),error:None,visible:true});}
                }
                if request.surface==Surface::Console {self.output.write_number(b"Image job: ",id);self.output.write_line(b"SDXL-Lightning 4-step. Use image status or image cancel.");}
                Ok(id)
            },
            Err(error)=>{self.image_error(error,widget);Err(error)},
        }
    }
    // ------------------------=
    // FUNC: print_image_admission
    // DESC: Repeats only the exact SSH turn's typed outcome, never a newer image job or another session's result.
    // ------------------=
    pub(super) fn print_image_admission(&mut self,turn:u64,result:Result<u64,service::Error>) {
        match result {
            Err(error)=>self.image_error(error,false),
            Ok(id)=>match service::status(self.image_actor()) {
                Ok(job) if job.id==id&&job.correlation==turn=>self.print_image_status(job),
                Err(service::Error::Denied)=>self.image_error(service::Error::Denied,false),
                _=>{self.output.write_number(b"Image job: ",id);self.output.write_line(b"SDXL-Lightning 4-step request admitted. This job is no longer the current image receipt.");},
            }
        }
    }
    // ------------------------=
    // FUNC: print_image_status
    // DESC: Reports typed phase, real sampling counters and only durably committed file paths.
    // ------------------=
    fn print_image_status(&mut self,job:service::Snapshot) {
        self.output.write_number(b"Image job: ",job.id);
        self.output.write_line(b"SDXL-Lightning 4-step");
        let mut message=[0;256];let length=image::message(View{actor:job.actor,job:Some(job),error:None,visible:true},&mut message);
        self.output.write_line(&message[..length]);
        if let Some(artifact)=job.artifact.filter(|_|job.phase==service::Phase::Complete) {
            self.output.write_line(artifact.path());self.output.write_line(b"Use image open or preview PATH to view it.");
        }
        if let Some(error)=job.error {use crate::runtime::console_execution::Diagnostic;
            self.output.fail(if error==service::Error::Denied {Diagnostic::Denied}else{Diagnostic::Unavailable});}
    }
    // ------------------------=
    // FUNC: poll_image_result
    // DESC: Delivers each owned completion once while refreshing actual widget progress without replacing chat messages or drafts.
    // ------------------=
    pub(super) fn poll_image_result(&mut self)->bool {
        self.synchronize_image_view();
        let child_changed=self.poll_child_image_result();
        self.poll_image_speech();
        let Some(mut delivery)=(unsafe{DELIVERY}) else{return child_changed;};
        if delivery.actor!=self.image_actor()||delivery.done{return child_changed;}
        let Ok(job)=service::status(delivery.actor) else{return child_changed;};
        if job.id!=delivery.id||delivery.last==Some(job){return child_changed;}
        delivery.last=Some(job);
        if job.origin==service::Origin::Widget {
            let view=image::current();let visible=if view.job.is_some_and(|old|old.id==job.id){view.visible}else{true};
            image::publish(View{actor:job.actor,job:Some(job),error:None,visible});
            if job.phase==service::Phase::Complete {self.prepare_image_thumbnail();}
        }
        if !job.phase.active() {
            if job.origin==service::Origin::Console {
                let _capture=crate::ui::command_terminal::Capture::new(delivery.terminal);
                self.print_image_status(job);self.output.finish_command();
            } else if job.origin==service::Origin::Widget {
                let mut notice=[0u8;256];let n=image::message(View{actor:job.actor,job:Some(job),error:None,visible:true},&mut notice);
                crate::runtime::ai::with_ai_runtime(|ai|ai.chat.agent_notice(&notice[..n]));
            }
            delivery.done=true;
        }
        unsafe{DELIVERY=Some(delivery);}true
    }
    // ------------------------=
    // FUNC: poll_image_speech
    // DESC: Narrates coalesced image stages through the existing main AI output service, yielding to conversation and respecting mute and exact session ownership.
    // ------------------=
    fn poll_image_speech(&self) {
        use crate::runtime::ai::{voice_conversation,voice_output};
        use voice_output::OutputState;
        let actor=self.image_actor();
        let owner=SecurityIdentity(actor.session);
        let allowed=self.workplace_authorized(false)&&self.ai_chat_allowed()
            &&crate::runtime::with_runtime(|runtime|runtime.identity.ai_profile(self.current_user)
                .is_some_and(|profile|profile.speech_output_enabled)).unwrap_or(false);
        let child=crate::runtime::ai::with_ai_runtime(|ai|ai.child_image_snapshot());
        let job=routing::narration_snapshot(actor,service::status(actor).ok(),child);
        let now=crate::runtime::ai::qwen::workers::clock_ns();
        unsafe {
            let speech=&mut *(&raw mut IMAGE_SPEECH);
            if let Some((old,request))=speech.observe(job,allowed,now) {
                let _=voice_output::stop_request(SecurityIdentity(old.session),request);
            }
            let state=voice_output::status().state;
            let idle=matches!(state,OutputState::Idle|OutputState::Complete|OutputState::Failed|OutputState::Cancelled);
            speech.completed(voice_output::request_id(owner),idle);
            if !idle||!matches!(voice_conversation::state().0,voice_conversation::State::Off|voice_conversation::State::Listening){return;}
            let Some(phase)=speech.next(now) else{return;};
            let capability=crate::runtime::with_runtime(|runtime|runtime.capabilities.grant(
                CapabilityType::AudioOutput,0,1,0,owner,owner,
                Some(now/1_000_000_000+voice_output::OUTPUT_LEASE_SECONDS),0).ok()).flatten();
            let Some(capability)=capability else{return;};
            let phrase=if phase==service::Phase::Complete {b"Your image is ready and saved to Documents.".as_slice()}
                else if phase==service::Phase::Failed {b"Image generation failed. Review the image task for details.".as_slice()}
                else{image::phase_text(phase)};
            if voice_output::submit(owner,capability,phrase).is_ok() {
                if let Some(request)=voice_output::request_id(owner){speech.submitted(request);}
            }else{crate::runtime::with_runtime(|runtime|{let _=runtime.capabilities.retire_leaf(capability,owner);});}
        }
    }
    // ------------------------=
    // FUNC: poll_child_image_result
    // DESC: Delivers the node's retained committed image once without replacing foreground chat or reopening a dismissed result.
    // ------------------=
    fn poll_child_image_result(&mut self)->bool {
        if !self.workplace_authorized(false)||!self.ai_chat_allowed(){return false;}
        let snapshot=crate::runtime::ai::with_ai_runtime(|ai|ai.child_image_snapshot());
        let Some(job)=(unsafe{(&mut *(&raw mut CHILD_IMAGE_DELIVERY)).observe(self.image_actor(),true,snapshot)}) else{return false;};
        let view=image::current();
        if job.phase==service::Phase::Complete&&job.artifact.is_some() {
            let visible=if view.job.is_some_and(|old|old.id==job.id){view.visible}else{true};
            image::publish(View{actor:job.actor,job:Some(job),error:None,visible});
            self.prepare_image_thumbnail();
        } else if view.job.is_some_and(|old|old.origin==service::Origin::Agent&&old.id!=job.id) {
            image::clear();
        }
        true
    }
    // ------------------------=
    // FUNC: image_artifact_readable
    // DESC: Rechecks the exact Personal Space object and immutable version before exposing saved image bytes.
    // ------------------=
    fn image_artifact_readable(&self,actor:service::Actor,artifact:service::Artifact)->Option<usize> {
        if actor!=self.image_actor()||!self.workplace_authorized(false)||!self.ai_chat_allowed(){return None;}
        let (metadata,_)=crate::storage::object_inspect_path(artifact.path()).ok()?;
        (metadata.owner.0==actor.owner&&metadata.space==crate::storage::object::Space::Personal
            &&metadata.object.id.0==artifact.object&&metadata.current_version==artifact.version)
            .then_some(metadata.logical_size as usize)
    }
    // ------------------------=
    // FUNC: prepare_image_thumbnail
    // DESC: Reads and decodes a committed owned image once outside painting while preserving the independent file-preview window.
    // ------------------=
    fn prepare_image_thumbnail(&self) {
        let view=image::current();let Some(artifact)=view.artifact() else{return;};
        if !image::preview::needs_load(view.actor,artifact){return;}
        let result=image::preview::load(view.actor,artifact,|out|{
            let length=self.image_artifact_readable(view.actor,artifact)?;
            if length>out.len(){return None;}
            let (object,read)=crate::storage::object_read_path(artifact.path(),Some(artifact.version),out).ok()?;
            if object.0!=artifact.object||read!=length
                ||self.image_artifact_readable(view.actor,artifact)!=Some(length){return None;}
            Some(read)
        },|input,output|{
            let mut inflater=miniz_oxide::inflate::core::DecompressorOxide::new();
            let (status,read,written)=miniz_oxide::inflate::core::decompress(&mut inflater,input,output,0,5);
            status==miniz_oxide::inflate::TINFLStatus::Done&&read==input.len()&&written==output.len()
        });
        if result.is_ok()&&self.image_artifact_readable(view.actor,artifact).is_none(){image::preview::clear();}
    }
    // ------------------------=
    // FUNC: synchronize_image_view
    // DESC: Clears result paths and keyboard presentation immediately when the owning session becomes inaccessible.
    // ------------------=
    pub(super) fn synchronize_image_view(&self) {
        let view=image::current();
        let allowed=self.workplace_authorized(false)&&self.ai_chat_allowed();
        if view.actor!=self.image_actor()||!allowed {image::clear();}
        unsafe{if !allowed||DELIVERY.is_some_and(|delivery|delivery.actor!=self.image_actor()){DELIVERY=None;}}
        unsafe{if !allowed||PENDING_ROUTE.is_some_and(|route|route.actor!=self.image_actor()){PENDING_ROUTE=None;}}
        unsafe{if !allowed||FAILED_VOICE_TURN.is_some_and(|(actor,_)|actor!=self.image_actor()){FAILED_VOICE_TURN=None;}}
        unsafe{(&mut *(&raw mut CHILD_IMAGE_DELIVERY)).synchronize(self.image_actor(),allowed);}
        image::set_focus(self.ai_chat_focus as u8);
    }
    // ------------------------=
    // FUNC: open_image_result
    // DESC: Pins Preview to the committed image object/version before the existing reader rechecks ownership and decodes it.
    // ------------------=
    fn open_image_result(&mut self,artifact:service::Artifact,widget:bool) {
        if !self.workplace_authorized(false){self.image_error(service::Error::Denied,widget);return;}
        let valid=crate::storage::object_inspect_path(artifact.path()).ok().is_some_and(|(metadata,_)|
            metadata.owner.0==self.current_user.0&&metadata.space==crate::storage::object::Space::Personal
                &&metadata.object.id.0==artifact.object&&metadata.current_version==artifact.version);
        if !valid {self.image_error(service::Error::ResultChanged,widget);return;}
        self.preview_file(artifact.path());
    }
    // ------------------------=
    // FUNC: image_result_action
    // DESC: Revalidates the actor for cancellation or delegates committed results to the existing authorized file-preview path.
    // ------------------=
    fn image_result_action(&mut self,action:Action) {
        let view=image::current();if !view.visible||view.actor!=self.image_actor(){return;}
        match action {
            Action::Dismiss=>{
                image::publish(View{visible:false,..view});self.ai_chat_focus=2;
                if let Some((actor,turn))=unsafe{(&mut *(&raw mut FAILED_VOICE_TURN)).take()} {
                    if view.error.is_some() && actor==self.image_actor() {
                        crate::runtime::ai::voice_conversation::recover_dismissed_image_failure(
                            crate::runtime::execution::SecurityIdentity(actor.session),turn);
                    }
                }
            },
            Action::Cancel=>if let Some(job)=view.job {if let Err(error)=service::cancel(self.image_actor(),job.id){self.image_error(error,true);}},
            Action::Open=>if let Some(artifact)=view.artifact(){self.open_image_result(artifact,true);},
        }
        self.poll_image_result();self.redraw();
    }
    // ------------------------=
    // FUNC: image_widget_key
    // DESC: Gives result actions native Tab and Enter access without consuming composer editing or audio controls.
    // ------------------=
    pub(super) fn image_widget_key(&mut self,key:ConsoleKey)->bool {
        let view=image::current();if !view.visible||view.actor!=self.image_actor(){return false;}
        if crate::ui::desktop_widgets::current().visible&2==0
            ||crate::runtime::ai::with_ai_runtime(|ai|ai.chat.minimized()||!ai.chat.enabled()){return false;}
        match key {
            ConsoleKey::Shortcut(b'i')=>{
                self.ai_chat_focus=if view.primary().is_some(){7}else{8};
                image::set_focus(self.ai_chat_focus as u8);true
            },
            ConsoleKey::Tab(reverse) if self.ai_chat_focus>=7=>{
                self.ai_chat_focus=if reverse {if self.ai_chat_focus==8&&view.primary().is_some(){7}else{6}}
                    else if self.ai_chat_focus==7 {8}else{2};
                image::set_focus(self.ai_chat_focus as u8);true
            },
            ConsoleKey::Enter if self.ai_chat_focus==7=>{if let Some(action)=view.primary(){self.image_result_action(action);}true},
            ConsoleKey::Enter if self.ai_chat_focus==8=>{self.image_result_action(Action::Dismiss);true},
            ConsoleKey::Escape if self.ai_chat_focus>=7=>{self.image_result_action(Action::Dismiss);true},
            _=>false,
        }
    }
    // ------------------------=
    // FUNC: image_widget_pointer
    // DESC: Routes visible result-card hits through the same actions as keyboard activation and consumes its covered timeline area.
    // ------------------=
    pub(super) fn image_widget_pointer(&mut self,clicked:bool)->bool {
        let view=image::current();if !view.visible||view.actor!=self.image_actor(){return false;}
        let minimized=crate::runtime::ai::with_ai_runtime(|ai|ai.chat.minimized()||!ai.chat.enabled());
        if minimized||crate::ui::desktop_widgets::current().visible&2==0{return false;}
        let layout=SystemLayout::new(self.system.framebuffer_width,self.system.framebuffer_height);
        let geometry=image::Geometry::for_view(layout.ai_chat_geometry(false).transcript_viewport(layout.scale()),layout.scale(),view);
        let point=crate::ui::geometry::Point{x:self.pointer_x*self.system.framebuffer_width as i32/1000,
            y:self.pointer_y*self.system.framebuffer_height as i32/1000};
        if !geometry.card.contains(point){return false;}
        if clicked {if let Some(action)=geometry.hit(view,point){self.ai_chat_focus=if action==Action::Dismiss{8}else{7};
            image::set_focus(self.ai_chat_focus as u8);self.image_result_action(action);}}
        true
    }
}
