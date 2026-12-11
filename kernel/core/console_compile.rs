//! Editor-owned native compilation. Uses the existing reviewed assistant UI.
use super::*;
use crate::runtime::{native_compile_job as job, execution::SecurityIdentity, capability::CapabilityType};
use crate::ui::app_assistant as assistant;
use crate::runtime::native_console_input as native_input;
#[path = "../ui/workflow_progress.rs"]
mod workflow_progress;
#[path = "../runtime/generated_app_recovery.rs"]
mod generated_app_recovery;
use workflow_progress::Progress as VoiceProgress;
pub(super) use workflow_progress::Step as VoiceStep;
static mut APP_INPUT:native_input::Input=native_input::Input::new();
static mut APP_CANCEL:bool=false;
static mut APP_LINE_OPEN:bool=false;
struct Lease {
    owner: SecurityIdentity,
    capability:u64,
    name:[u8;28],
    source_length:usize,
    launch:bool,
    replacement:Option<u64>,
    compile_output_reported:bool,
    interaction_objective:[u8;512],
    interaction_length:usize,
    generated:bool,
    staged:bool,
    document_revision:u64,
    request:[u8;1024],
    request_length:usize,
    software_goal:Option<u64>,
    source_path:[u8;95],
    source_path_length:usize,
    source_fingerprint:u64,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum ReplyTarget { Assistant, Console }
static mut LEASE: Option<Lease> = None;
static mut COMPILE_RECOVERY: Option<generated_app_recovery::Snapshot> = None;
static mut APP_RECOVERY: Option<generated_app_recovery::Snapshot> = None;
static mut REPLY_TARGET: ReplyTarget = ReplyTarget::Assistant;
static mut EDITOR_DIAGNOSTICS:assistant::compiler_diagnostics::Receipt=assistant::compiler_diagnostics::Receipt::new();
static mut APP: Option<(SecurityIdentity,crate::runtime::native_app_task::Task)> = None;
static mut MONITOR_SAMPLE_NS:u64=0;
static mut MONITOR_RESUME_NS:u64=0;
static mut APP_MONITOR:Option<crate::runtime::execution::ContextHandle>=None;
static mut APP_ACTIVE: bool = false;
static mut APP_NETWORK: super::native_network::Network = super::native_network::Network::new();
static mut APP_SOURCE_PATH:[u8;95]=[0;95];
static mut APP_SOURCE_PATH_LENGTH:usize=0;
static mut APP_LOG_NAME: [u8; 48] = [0; 48];
static mut APP_BYTES:[u8;256*1024]=[0;256*1024];
static mut APP_OUTPUT:[u8;4096]=[0;4096];
static mut APP_OUTPUT_LENGTH:usize=0;
static mut APP_UI_REVISION:u64=0;
#[no_mangle]
pub static mut INFINITY_NATIVE_APP_SNAPSHOT:[u64;8]=[0x494e464341505031,1,0,0,0,0,0,0];
// Version1: magic,version,sequence,stdin bytes,stdout bytes,stderr bytes,rejected calls,closing sequence.
#[no_mangle]
pub static mut INFINITY_NATIVE_APP_IO_SNAPSHOT:[u64;8]=[0x494e464341494f31,1,0,0,0,0,0,0];
#[no_mangle]
pub static mut INFINITY_NATIVE_APP_NAME:[u8;28]=[0;28];
#[no_mangle]
pub static mut INFINITY_NATIVE_WORKFLOW_SNAPSHOT:[u64;9]=[0x494e4643574f524b,1,0,0,0,0,0,0,0];
static mut WORKFLOW_FLAGS:u64=0;
static mut VOICE_PROGRESS:VoiceProgress=VoiceProgress::new();
static mut VOICE_OWNER:SecurityIdentity=SecurityIdentity([0;16]);
#[no_mangle]
pub static mut INFINITY_NATIVE_WORKFLOW_VOICE_SNAPSHOT:[u64;8]=[0x494e46574f494345,1,0,0,0,0,0,0];
// Version 1: magic, version, sequence, conversation state, output state/error,
// playback Hz, capture, recognizer prepared/failed, output frames, first playback
// time, output owner match, pending count, in-flight step + 1, closing sequence.
#[no_mangle]
pub static mut INFINITY_NATIVE_WORKFLOW_AUDIO_SNAPSHOT:[u64;16]=[0x494e46415544494f,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0];

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum StartError {
    Busy,
    SessionUnavailable,
    AiDisabled,
    ClockUnavailable,
    CapabilityUnavailable,
    CompilerUnavailable,
    SourceInvalid,
    SaveFailed,
}

// ------------------------=
// FUNC: active
// DESC: Requires a live authenticated owner session before starting or continuing native compilation.
// ------------------=
fn active(console:&ConsoleRuntime)->bool {
    crate::runtime::with_runtime(|runtime| (0..crate::runtime::identity::MAX_SESSIONS)
        .filter_map(|i|runtime.identity.session_nth(i)).any(|s|s.id==console.current_session
            && s.user==console.current_user && s.state==crate::runtime::identity::SessionState::Active)).unwrap_or(false)
}

// ------------------------=
// FUNC: app_io_receipt
// DESC: Publishes exact accepted stream-byte counters without changing the stable application lifecycle snapshot.
// ------------------=
fn app_io_receipt(reset:bool,channel:usize,bytes:usize) {unsafe {
    let snapshot=core::ptr::addr_of_mut!(INFINITY_NATIVE_APP_IO_SNAPSHOT).cast::<u64>();
    let sequence=core::ptr::read_volatile(snapshot.add(2)).wrapping_add(2)&!1;
    core::ptr::write_volatile(snapshot.add(2),sequence|1);
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Release);
    if reset {for index in 3..7{core::ptr::write_volatile(snapshot.add(index),0);}}
    else if channel<4 {let value=core::ptr::read_volatile(snapshot.add(3+channel)).saturating_add(bytes as u64);core::ptr::write_volatile(snapshot.add(3+channel),value);}
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Release);
    core::ptr::write_volatile(snapshot.add(7),sequence);core::ptr::write_volatile(snapshot.add(2),sequence);
}}
impl crate::storage::object::ObjectCapabilityPolicy for Lease {
    // ------------------------=
    // FUNC: authorize
    // DESC: Restricts the explicit compile approval to publishing a new executable object, never replacing an existing file.
    // ------------------=
    fn authorize(&self,operation:crate::storage::object::ObjectOperation,_:Option<crate::storage::object::ObjectRef>)->bool {
        use crate::storage::object::ObjectOperation as O;
        if !matches!(operation,O::Create|O::NamespaceAttach|O::RelationshipAttach){return false;}
        let Some(now)=crate::runtime::node_client::clock() else{return false;};
        crate::runtime::with_runtime(|r|r.capabilities.validate(self.capability,self.owner,
            CapabilityType::ObjectWrite,0,1,0,now).is_ok()).unwrap_or(false)
    }
}
// ------------------------=
// FUNC: start
// DESC: Starts an approved immutable editor snapshot, reclaiming expired authority before issuing its publication lease.
// ------------------=
pub(super) fn start(console:&mut ConsoleRuntime)->Result<(),StartError> {unsafe {
    let mut path=[0u8;95];
    let source_path=if console.editor_document_path_length>0 {
        &console.editor_document_path[..console.editor_document_path_length]
    }else{b"<editor-buffer>"};
    let path_length=source_path.len().min(path.len());path[..path_length].copy_from_slice(&source_path[..path_length]);
    {
        let snapshot:&ConsoleRuntime=console;
        start_source(snapshot,snapshot.editor_document.bytes(),&path[..path_length],ReplyTarget::Assistant,true)?;
    }
    open_build_transcript(console,&path[..path_length],28);
    Ok(())
}}

// ------------------------=
// FUNC: editor_running
// DESC: Reports actual session-owned build or process activity to the editor run controls.
// ------------------=
pub(super) fn editor_running(console:&ConsoleRuntime)->bool {unsafe {
    let owner=SecurityIdentity(console.current_session.0);
    (&*(&raw const LEASE)).as_ref().is_some_and(|lease|lease.owner==owner)
        || (&*(&raw const APP)).as_ref().is_some_and(|(session,_)|*session==owner)
}}
// ------------------------=
// FUNC: editor_stop
// DESC: Cancels only the requesting session's compiler lease or native application.
// ------------------=
pub(super) fn editor_stop(console:&ConsoleRuntime) {unsafe {
    let owner=SecurityIdentity(console.current_session.0);let _=job::cancel(owner);
    if (&*(&raw const APP)).as_ref().is_some_and(|(session,_)|*session==owner){APP_CANCEL=true;}
}}
// ------------------------=
// FUNC: editor_run
// DESC: Compiles an explicitly saved editor snapshot and launches only the verified output of that job.
// ------------------=
pub(super) fn editor_run(console:&mut ConsoleRuntime)->Result<(),StartError> {unsafe {
    if editor_running(console){return Err(StartError::Busy);}
    let mut path=[0;95];let n=console.editor_document_path_length;
    if n==0||n>path.len()||!console.editor_document.is_saved(){return Err(StartError::SaveFailed);}
    path[..n].copy_from_slice(&console.editor_document_path[..n]);
    let pointer=console as *const ConsoleRuntime;
    start_source(&*pointer,(&*pointer).editor_document.bytes(),&path[..n],ReplyTarget::Console,false)?;
    if let Some(lease)=(&mut *(&raw mut LEASE)).as_mut(){lease.launch=true;lease.source_path=path;lease.source_path_length=n;}
    open_build_transcript(console,&path[..n],28);Ok(())
}}

// ------------------------=
// FUNC: repair_diagnostics
// DESC: Reads actual failed-compile feedback only for this authenticated session's unchanged editor snapshot.
// ------------------=
pub(super) fn repair_diagnostics(console:&ConsoleRuntime,output:&mut [u8])->usize {
    if !active(console) || !console.ai_chat_allowed() {return 0;}
    unsafe {(&*(&raw const EDITOR_DIAGNOSTICS)).copy_for(console.current_session.0,console.assistant_revision(),output)}
}

// ------------------------=
// FUNC: save_generated_source
// DESC: Persists an authorized complete source transaction at its resolved path or a fresh discoverable Documents name and records actual storage evidence.
// ------------------=
pub(super) fn save_generated_source(console:&mut ConsoleRuntime)->Result<([u8;95],usize),StartError> {
    persist_generated_source(console,true)
}

// ------------------------=
// FUNC: persist_generated_source
// DESC: Binds the source object for private validation or publishes a verified source receipt.
// ------------------=
pub(super) fn persist_generated_source(console:&mut ConsoleRuntime,verified:bool)->Result<([u8;95],usize),StartError> {
    if !active(console) {return Err(StartError::SessionUnavailable);}
    if !console.ai_chat_allowed() {return Err(StartError::AiDisabled);}
    let software_goal=assistant::read(2).workflow_goal;
    if !crate::runtime::ai::with_ai_runtime(|ai|ai.generation_workflow_current(software_goal)) {
        return Err(StartError::SourceInvalid);
    }
    let ticks=crate::runtime::ai::qwen::workers::clock_ns();
    if ticks==0 {return Err(StartError::ClockUnavailable);}
    let request_panel=assistant::read(2);
    let request=&request_panel.request[..request_panel.request_len];
    let target=request_panel.source_save_target().ok_or(StartError::SaveFailed)?;
    let existing=target!=assistant::SourceSaveTarget::New;
    if matches!(target,assistant::SourceSaveTarget::Bound(_, _)) && console.editor_document_path_length==0 {
        return Err(StartError::SaveFailed);
    }
    let mut path=[0u8;95];
    let length;
    let source_object;
    if existing && console.editor_document_path_length>0 {
        length=console.editor_document_path_length;
        if length>path.len() {return Err(StartError::SaveFailed);}
        if let assistant::SourceSaveTarget::Bound(object,version)=target {
            let metadata=crate::storage::object_inspect_path(&console.editor_document_path[..length]).map_err(|_|StartError::SaveFailed)?.0;
            if metadata.owner.0!=console.current_user.0 || metadata.space!=crate::storage::object::Space::Personal
                || metadata.object.id.0!=object || metadata.current_version!=version {return Err(StartError::SaveFailed);}
        }
        if !console.save_editor_document() {return Err(StartError::SaveFailed);}
        path[..length].copy_from_slice(&console.editor_document_path[..length]);
        source_object=crate::storage::object_inspect_path(&path[..length]).map_err(|_|StartError::SaveFailed)?.0.object.id;
    } else {
        let mut name=[0u8;47];
        let name_length=assistant::editor_compile_intent::source_name(request,request_panel.effective_language(),ticks,&mut name);
        let name=&name[..name_length];
        let base=crate::storage::object::DOCUMENTS_PATH;
        path[..base.len()].copy_from_slice(base);path[base.len()]=b'/';
        length=base.len()+1+name.len();path[base.len()+1..length].copy_from_slice(name);
        source_object=crate::storage::object_create_owned_note_at(name,console.editor_document.bytes(),&path[..length],
            crate::storage::object::ObjectId(console.current_user.0))
            .map_err(|_|StartError::SaveFailed)?;
        console.editor_document_path[..length].copy_from_slice(&path[..length]);console.editor_document_path_length=length;
        console.editor_document_name[..name.len()].copy_from_slice(name);console.editor_document_name_length=name.len();
    }
    let metadata=crate::storage::object_inspect_path(&path[..length]).map_err(|_|StartError::SaveFailed)?.0;
    let mut saved_panel=assistant::read(2);
    saved_panel.source_binding=Some((metadata.object.id.0,metadata.current_version));
    assistant::write(2,saved_panel);
    if let Some(goal)=software_goal.filter(|_|verified) {
        crate::runtime::ai::with_ai_runtime(|ai|ai.record_software_event(goal,console.current_user.0,
            crate::runtime::ai::intelligence::software::Event::SourceSaved{object:source_object.0,revision:ticks}));
    }
    if verified {generation_progress(console,VoiceStep::Saved);}
    console.editor_document.save();console.detect_editor_language();
    Ok((path,length))
}

// ------------------------=
// FUNC: publish_verified_repair
// DESC: Commits only the exact validated proposal while its original editor, session, and saved object version still match.
// ------------------=
pub(super) fn publish_verified_repair(console:&mut ConsoleRuntime,panel:&mut assistant::Panel,revision:u64,hash:u64)->bool {
    if revision!=console.assistant_revision() || panel.generation!=assistant::GenerationStatus::Complete ||
        panel.document_revision!=revision || assistant::fingerprint(&panel.argument[..panel.argument_len],0,None)!=hash ||
        !console.ai_chat_allowed() || !console.assistant_owner_alive(2){return false;}
    let path=&console.editor_document_path[..console.editor_document_path_length];
    let Ok((meta,_))=crate::storage::object_inspect_path(path)else{return false;};
    if meta.owner.0!=console.current_user.0 || !panel.source_binding_matches(meta.object.id.0,meta.current_version){return false;}
    if !panel.edit_document(assistant::Action::ReplaceCompile,&mut console.editor_document){return false;}
    if save_generated_source(console).is_err(){let _=console.editor_document.undo();return false;}
    panel.source_binding=assistant::read(2).source_binding;panel.document_revision=console.assistant_revision();true
}

// ------------------------=
// FUNC: save_generated_and_build
// DESC: Compiles the saved source snapshot and allows relaunch only for the exact explicitly updated running application.
// ------------------=
pub(super) fn save_generated_and_build(console:&mut ConsoleRuntime,launch_result:bool,staged:bool)->Result<(),StartError> {unsafe {
    if (&*(&raw const LEASE)).is_some() {return Err(StartError::Busy);}
    let request_panel=assistant::read(2);
    let software_goal=request_panel.workflow_goal;
    let replacement = if APP_ACTIVE && launch_result {
        if !request_panel.is_source_update()
            || console.editor_document_path[..console.editor_document_path_length]
                != (&*(&raw const APP_SOURCE_PATH))[..APP_SOURCE_PATH_LENGTH]
            || !(&*(&raw const APP)).as_ref().is_some_and(|(owner,_)|*owner==SecurityIdentity(console.current_session.0)) {
            return Err(StartError::Busy);
        }
        Some(crate::runtime::ai::application_host::context().ok_or(StartError::Busy)?.instance)
    } else { None };
    let (path,length)=if staged{let n=console.editor_document_path_length;let mut p=[0u8;95];if n==0||n>p.len(){return Err(StartError::SaveFailed);}p[..n].copy_from_slice(&console.editor_document_path[..n]);(p,n)}else{save_generated_source(console)?};
    {
        let snapshot:&ConsoleRuntime=console;
        start_source(snapshot,if staged{&request_panel.argument[..request_panel.argument_len]}else{snapshot.editor_document.bytes()},&path[..length],ReplyTarget::Assistant,true)?;
    }
    crate::ui::editor_chrome::terminal::mutate(|state| state.attached = true);
    open_build_transcript(console,&path[..length],28);
    if let Some(lease)=(&mut *(&raw mut LEASE)).as_mut() {
        lease.launch=launch_result && request_panel.permits_generated_launch();
        lease.replacement=replacement;
        let panel=assistant::read(2);
        let request=&panel.request[..panel.request_len];
        lease.generated=true;lease.staged=staged;
        lease.software_goal=software_goal;
        lease.request[..request.len()].copy_from_slice(request);lease.request_length=request.len();
        COMPILE_RECOVERY=panel.source_binding.and_then(|(source_object,source_version)| {
            let workflow_source_revision=crate::runtime::ai::with_ai_runtime(|ai|
                ai.software_execution(console.current_user.0).filter(|execution|
                    Some(execution.goal)==software_goal && execution.source==source_object)
                    .map_or(0,|execution|execution.source_revision));
            generated_app_recovery::Snapshot::new(generated_app_recovery::Binding {
                user:console.current_user.0,session:console.current_session.0,
                editor_revision:lease.document_revision,goal:software_goal,source_object,
                source_version,workflow_source_revision,context:0,
            },console.editor_document.bytes(),request,&path[..length])
        });
        if launch_result && assistant::editor_compile_intent::create_application(request)
            && assistant::editor_compile_intent::requests_opponent(request) && request.len()<=512 {
            lease.interaction_objective[..request.len()].copy_from_slice(request);lease.interaction_length=request.len();
        }
    }
    Ok(())
}}

// ------------------------=
// FUNC: camera_build
// DESC: Compiles the bundled capture client inside the installed OS, using the normal isolated compiler and executable publication path.
// ------------------=
pub(super) fn camera_build(console:&ConsoleRuntime)->Result<(),StartError> {unsafe {
    start_source(console,include_bytes!("../../sdk/c/examples/camera_capture.c"),
        b"<camera-capture>",ReplyTarget::Console,false)
}}

// ------------------------=
// FUNC: start_source
// DESC: Starts one immutable source snapshot for an explicit UI or console owner without ambient filesystem access.
// ------------------=
unsafe fn start_source(console:&ConsoleRuntime,source:&[u8],source_path:&[u8],reply:ReplyTarget,requires_ai:bool)->Result<(),StartError> {
    if core::ptr::addr_of!(LEASE).read().is_some() {return Err(StartError::Busy);}
    if !active(console) {return Err(StartError::SessionUnavailable);}
    if requires_ai && !console.ai_chat_allowed() {return Err(StartError::AiDisabled);}
    let Some(now)=crate::runtime::node_client::clock() else{return Err(StartError::ClockUnavailable);};
    let owner=SecurityIdentity(console.current_session.0);
    let capability=crate::runtime::with_runtime(|r|{
        r.capabilities.reclaim_expired_leaves(now);
        r.capabilities.grant(CapabilityType::ObjectWrite,0,1,0,
            owner,owner,Some(now.saturating_add(125)),0).ok()
    }).flatten();
    let Some(capability)=capability else{return Err(StartError::CapabilityUnavailable);};
    let ticks=crate::runtime::ai::qwen::workers::clock_ns();
    if let Err(error)=job::start(owner,source,ticks) {
        crate::runtime::with_runtime(|r|{let _=r.capabilities.retire_leaf(capability,owner);});
        return Err(match error {
            job::Error::Busy=>StartError::Busy,
            job::Error::Unavailable=>StartError::CompilerUnavailable,
            job::Error::SourceTooLarge=>StartError::SourceInvalid,
        });
    }
    let mut name=[0;28];name[..8].copy_from_slice(b"program-");
    for i in 0..16 {name[8+i]=b"0123456789abcdef"[((ticks>>((15-i)*4))&15) as usize];}
    name[24..].copy_from_slice(b".elf");
    let source_length=source_path.len().min(95);
    COMPILE_RECOVERY=None;
    REPLY_TARGET=reply;LEASE=Some(Lease { owner,capability,name,source_length,
        launch:false,replacement:None,compile_output_reported:false,interaction_objective:[0;512],interaction_length:0,
        generated:false,staged:false,document_revision:console.assistant_revision(),request:[0;1024],request_length:0,software_goal:None,
        source_path:{let mut path=[0;95];let length=source_path.len().min(path.len());path[..length].copy_from_slice(&source_path[..length]);path},
        source_path_length:source_path.len().min(95),source_fingerprint:assistant::fingerprint(source,0,None) });
    if reply==ReplyTarget::Assistant {(&mut *(&raw mut EDITOR_DIAGNOSTICS)).record(owner.0,console.assistant_revision(),b"");}
    Ok(())
}

// ------------------------=
// FUNC: publish_workflow
// DESC: Publishes structured compile and launch transitions for installed-runtime behavioral verification.
// ------------------=
unsafe fn publish_workflow(stage:u64,command_length:usize,diagnostic_length:usize,output_length:usize) {
    let state=&mut *(&raw mut INFINITY_NATIVE_WORKFLOW_SNAPSHOT);
    state[2]=state[2].wrapping_add(1)|1;
    if stage==1 {state[4]=0;state[5]=0;state[6]=0;state[7]=0;}
    WORKFLOW_FLAGS|=1u64<<stage.min(63);
    state[3]=stage;
    if command_length>0 {state[4]=command_length as u64;}
    if diagnostic_length>0 {state[5]=diagnostic_length as u64;}
    if output_length>0 {state[6]=output_length as u64;}
    state[7]=WORKFLOW_FLAGS;
    state[2]=state[2].wrapping_add(1);state[8]=state[2];
}

// ------------------------=
// FUNC: publish_voice_progress
// DESC: Publishes content-free narration queue state for installed behavioral verification.
// ------------------=
unsafe fn publish_voice_progress() {
    let (scheduled,announced,pending,in_flight)=(&*(&raw const VOICE_PROGRESS)).snapshot();
    let state=&mut *(&raw mut INFINITY_NATIVE_WORKFLOW_VOICE_SNAPSHOT);
    state[2]=state[2].wrapping_add(1)|1;
    state[3]=scheduled as u64;state[4]=announced as u64;state[5]=pending as u64;
    state[6]=in_flight.map(|step|step as u64+1).unwrap_or(0);
    state[2]=state[2].wrapping_add(1);state[7]=state[2];
}

// ------------------------=
// FUNC: publish_voice_devices
// DESC: Exposes actual speech and audio-device state without changing admission, authority, capture, or playback.
// ------------------=
unsafe fn publish_voice_devices() {
    use crate::runtime::ai::{voice_conversation,voice_input,voice_output};
    use core::sync::atomic::{fence,Ordering};
    let output=voice_output::status();
    let (_,_,pending,in_flight)=(&*(&raw const VOICE_PROGRESS)).snapshot();
    let fields=[voice_conversation::state().0 as u64,output.state as u64,
        output.error as i64 as u64,crate::drivers::audio::playback_rate().unwrap_or(0) as u64,
        crate::drivers::audio::capture_available() as u64,voice_input::prepared() as u64,
        voice_input::prepare_failed() as u64,output.frames as u64,output.first_playback_ns,
        voice_output::owned_by(VOICE_OWNER) as u64,pending as u64,
        in_flight.map(|step|step as u64+1).unwrap_or(0)];
    let state=core::ptr::addr_of_mut!(INFINITY_NATIVE_WORKFLOW_AUDIO_SNAPSHOT).cast::<u64>();
    let sequence=core::ptr::read_volatile(state.add(2)).wrapping_add(1)|1;
    core::ptr::write_volatile(state.add(2),sequence);
    fence(Ordering::Release);
    for (index,value) in fields.iter().enumerate() {
        core::ptr::write_volatile(state.add(3+index),*value);
    }
    fence(Ordering::Release);
    core::ptr::write_volatile(state.add(15),sequence.wrapping_add(1));
    core::ptr::write_volatile(state.add(2),sequence.wrapping_add(1));
}

// ------------------------=
// FUNC: begin_voice_progress
// DESC: Starts ordered one-time narration for the authenticated owner of a new native build.
// ------------------=
unsafe fn begin_voice_progress(owner:SecurityIdentity) {
    let progress=&mut *(&raw mut VOICE_PROGRESS);
    let panel=assistant::read(2);
    let request=&panel.request[..panel.request_len.min(panel.request.len())];
    if VOICE_OWNER==owner && progress.generating() && progress.generation_matches(panel.workflow_goal,request)
        && crate::runtime::ai::with_ai_runtime(|ai|ai.generation_workflow_current(panel.workflow_goal)) {
        let _=progress.schedule(VoiceStep::CompileStarted);
    }else{
        if let Some(request)=progress.output_request() {let _=crate::runtime::ai::voice_output::stop_request(VOICE_OWNER,request);}
        VOICE_OWNER=owner;
        progress.begin();
    }
    publish_voice_progress();
}

// ------------------------=
// FUNC: generation_progress
// DESC: Queues factual generation milestones on the existing native speech path without delaying the application workflow.
// ------------------=
pub(super) fn generation_progress(console:&ConsoleRuntime,step:VoiceStep) {
    let owner=SecurityIdentity(console.current_session.0);
    if !voice_progress_enabled(console,owner) {return;}
    unsafe {
        let progress=&mut *(&raw mut VOICE_PROGRESS);
        let panel=assistant::read(2);
        let request=&panel.request[..panel.request_len.min(panel.request.len())];
        if step==VoiceStep::Planning {
            let Some(goal)=panel.workflow_goal else{return;};
            if !(panel.is_source_update() || assistant::editor_compile_intent::create_application(request))
                || !crate::runtime::ai::with_ai_runtime(|ai|ai.generation_workflow_current(Some(goal))) {return;}
            if let Some(request)=progress.output_request() {let _=crate::runtime::ai::voice_output::stop_request(VOICE_OWNER,request);}
            VOICE_OWNER=owner;
            let started = if panel.is_source_update() {progress.begin_update_for(goal,request)}
                else {progress.begin_generation_for(goal,request)};
            if !started {return;}
        }else if VOICE_OWNER==owner && progress.generation_matches(panel.workflow_goal,request) {
            let scheduled=if matches!(step,VoiceStep::GenerationFailed|VoiceStep::GenerationCancelled) {
                progress.generation_terminal(panel.workflow_goal,request,
                    crate::runtime::ai::with_ai_runtime(|ai|ai.generation_workflow_current(panel.workflow_goal)),step)
            }else{progress.schedule(step)};
            if scheduled && step==VoiceStep::Generating {
                progress.generation_started(crate::runtime::ai::qwen::workers::clock_ns());
            }
        }else{return;}
        publish_voice_progress();
    }
}

// ------------------------=
// FUNC: schedule_voice_progress
// DESC: Queues a typed workflow milestone without duplicating an already scheduled announcement.
// ------------------=
unsafe fn schedule_voice_progress(step:VoiceStep) {
    if (&mut *(&raw mut VOICE_PROGRESS)).schedule(step) {publish_voice_progress();}
}

// ------------------------=
// FUNC: voice_progress_enabled
// DESC: Requires the workflow owner to remain active with AI and spoken output enabled.
// ------------------=
fn voice_progress_enabled(console:&ConsoleRuntime,owner:SecurityIdentity)->bool {
    active(console)&&console.ai_chat_allowed()&&SecurityIdentity(console.current_session.0)==owner
        && crate::runtime::with_runtime(|runtime|runtime.identity.ai_profile(console.current_user)
            .map(|profile|profile.speech_output_enabled).unwrap_or(false)).unwrap_or(false)
}

// ------------------------=
// FUNC: poll_voice_progress
// DESC: Speaks queued structural milestones in order without interrupting an AI reply or overlapping native audio.
// ------------------=
unsafe fn poll_voice_progress(console:&ConsoleRuntime) {
    publish_voice_devices();
    let owner=VOICE_OWNER;
    let progress=&mut *(&raw mut VOICE_PROGRESS);
    let panel=assistant::read(2);
    let request=&panel.request[..panel.request_len.min(panel.request.len())];
    let narrates=panel.is_source_update() || assistant::editor_compile_intent::create_application(request);
    let (current,terminal_permitted,app_owner,inference)=crate::runtime::ai::with_ai_runtime(|ai|{
        let current=ai.generation_workflow_current(panel.workflow_goal);
        let terminal_permitted=current || panel.workflow_goal.is_some_and(|goal|
            ai.intelligence_plan(goal,console.current_user.0)
                .is_some_and(|plan|plan.state==crate::runtime::ai::intelligence::PlanState::Failed));
        (current,terminal_permitted,ai.app_turn_owner(),
            (ai.app_turn_owner()==Some(2)).then(||ai.app_generation_progress()).flatten())
    });
    let terminal=match panel.generation {
        assistant::GenerationStatus::Failed=>Some(VoiceStep::GenerationFailed),
        assistant::GenerationStatus::Cancelled=>Some(VoiceStep::GenerationCancelled),
        _=>None,
    };
    if narrates && terminal.is_some_and(|step|progress.generation_terminal(panel.workflow_goal,request,current,step)) {
        publish_voice_progress();
    }
    let output_request=progress.output_request();
    if !progress.retain_generation_terminal(panel.workflow_goal,request,terminal_permitted)
        || !progress.retain_generation(panel.workflow_goal,request,narrates,current
        && matches!(panel.generation,assistant::GenerationStatus::Queued|assistant::GenerationStatus::Running|assistant::GenerationStatus::Complete)) {
        if let Some(request)=output_request {let _=crate::runtime::ai::voice_output::stop_request(owner,request);}
        publish_voice_progress();return;
    }
    if progress.observes_generation(app_owner,panel.workflow_goal,request,narrates,current)
        && panel.generation==assistant::GenerationStatus::Running && inference.is_some() {
        let now=crate::runtime::ai::qwen::workers::clock_ns();
        let visible_bytes=if panel.is_source_update() {panel.argument_len}
            else {panel.editor_draft(console.assistant_revision()).map_or(panel.stream.delivered,|draft|draft.len())};
        let prefill_changed=inference.is_some_and(|inference|progress.prefill_progress(
            inference.processed_tokens,inference.prompt_tokens,inference.generated_tokens,visible_bytes,now));
        let source_changed=progress.source_progress(visible_bytes,now);
        if prefill_changed || source_changed {publish_voice_progress();}
    } else if progress.prefill_finished() {
        publish_voice_progress();
    }
    let (_,_,pending,in_flight)=progress.snapshot();
    if pending==0&&in_flight.is_none(){return;}
    if !voice_progress_enabled(console,owner) {
        if let Some(request)=progress.output_request(){let _=crate::runtime::ai::voice_output::stop_request(owner,request);}
        progress.discard();publish_voice_progress();return;
    }
    use crate::runtime::ai::{voice_conversation::State as ConversationState,voice_output::OutputState};
    let output=crate::runtime::ai::voice_output::status().state;
    if in_flight.is_some() {
        let terminal=matches!(output,OutputState::Complete|OutputState::Failed|OutputState::Cancelled)
            .then_some(output==OutputState::Complete);
        if progress.observe_output(crate::runtime::ai::voice_output::request_id(owner),terminal) {publish_voice_progress();}
        return;
    }
    if !matches!(crate::runtime::ai::voice_conversation::state().0,
        ConversationState::Off|ConversationState::Listening)
        || !matches!(output,OutputState::Idle|OutputState::Complete|OutputState::Failed|OutputState::Cancelled) {return;}
    let Some(step)=progress.next() else{return;};
    let now=crate::runtime::ai::qwen::workers::clock_ns()/1_000_000_000;
    let capability=crate::runtime::with_runtime(|runtime|runtime.capabilities.grant(
        CapabilityType::AudioOutput,0,1,0,owner,owner,
        Some(now+crate::runtime::ai::voice_output::OUTPUT_LEASE_SECONDS),0).ok()).flatten();
    let Some(capability)=capability else{return;};
    if crate::runtime::ai::voice_output::submit(owner,capability,step.phrase()).is_ok() {
        if let Some(request)=crate::runtime::ai::voice_output::request_id(owner) {
            let _=progress.submitted_request(step,request);publish_voice_progress();
        }
    }else{
        crate::runtime::with_runtime(|runtime|{let _=runtime.capabilities.retire_leaf(capability,owner);});
    }
}

// ------------------------=
// FUNC: open_build_transcript
// DESC: Opens or focuses the command window and records the user-facing native compilation command without discarding an existing terminal transcript.
// ------------------=
unsafe fn open_build_transcript(console:&mut ConsoleRuntime,source_path:&[u8],output_length:usize) {
    WORKFLOW_FLAGS=0;
    begin_voice_progress(SecurityIdentity(console.current_session.0));
    console.command_window_suspended=console.command_window.visible;
    console.open_execution_console();
    console.output.write_segments(&[b"$ cc ",source_path]);
    publish_workflow(1,5+source_path.len(),0,output_length);
    console.redraw();
}

// ------------------------=
// FUNC: report_stage_output
// DESC: Writes bounded compiler or linker diagnostics to the command window, including an explicit successful no-diagnostics result.
// ------------------=
fn report_stage_output(console:&mut ConsoleRuntime,label:&[u8],diagnostics:&[u8],truncated:bool,source_path:&[u8]) {
    if diagnostics.is_empty() {
        console.output.write_segments(&[label,b": no diagnostics."]);
    }else{
        for line in diagnostics.split(|byte|*byte==b'\n') {if !line.is_empty(){
            if let Some(location)=line.strip_prefix(b"<stdin>:").filter(|_|source_path.starts_with(b"/home/")){
                console.output.write_segments(&[source_path,b":",location]);
            }else{console.output.write_line(line);}
        }}
        if truncated {console.output.write_line(b"Compiler output was truncated to its safe display limit.");}
    }
}

// ------------------------=
// FUNC: command
// DESC: Implements native terminal cc and run commands against explicit ObjectStore paths.
// ------------------=
pub(super) fn command(console:&mut ConsoleRuntime,input:&[u8])->bool {unsafe {
    use crate::ui::native_development::Command;
    let Some(command)=crate::ui::native_development::parse(input) else{return false;};
    let path=match command{
        Command::Compile(path)=>path,
        Command::Run(path)=>{launch(console,path);return true;},
        Command::RunNetwork(path)=>{
            if APP_ACTIVE { console.output.write_line(b"Stop the current application before granting network access."); return true; }
            launch(console,path);
            if APP_ACTIVE { (&mut *(&raw mut APP_NETWORK)).reset(SecurityIdentity(console.current_session.0),true); }
            return true;
        },
        Command::Status=>{
            let owner=SecurityIdentity(console.current_session.0);
            console.output.write_line(match job::status(owner){
                job::Status::Idle=>b"Native C compiler: idle.",job::Status::Compile=>b"Native C compiler: compiling.",
                job::Status::Link=>b"Native C compiler: linking.",job::Status::Complete=>b"Native C compiler: complete.",
                job::Status::Failed=>b"Native C compiler: failed.",job::Status::Cancelled=>b"Native C compiler: cancelled.",
            });return true;
        }
        Command::Cancel=>{
            let owner=SecurityIdentity(console.current_session.0);
            console.output.write_line(if job::cancel(owner){b"Native C build cancellation accepted."}else{b"cc-cancel: no active build owned by this session."});
            return true;
        }
    };
    let mut source=[0u8;job::SOURCE_LIMIT];
    let Ok((_,length))=crate::storage::object_read_path(path,None,&mut source) else{
        console.output.write_line(b"cc: source object was not found or exceeds the native source limit.");return true;
    };
    match start_source(console,&source[..length],path,ReplyTarget::Console,false) {
        Ok(())=>open_build_transcript(console,path,28),
        Err(StartError::Busy)=>console.output.write_line(b"cc: another native build is active."),
        Err(StartError::SessionUnavailable)=>console.output.write_line(b"cc: an authenticated session is required."),
        Err(StartError::ClockUnavailable)=>console.output.write_line(b"cc: the system clock is not ready."),
        Err(StartError::CapabilityUnavailable)=>console.output.write_line(b"cc: output capability unavailable."),
        Err(StartError::CompilerUnavailable)=>console.output.write_line(b"cc: native compiler unavailable on this boot."),
        Err(StartError::SourceInvalid)=>console.output.write_line(b"cc: empty or oversized source."),
        Err(StartError::SaveFailed)=>console.output.write_line(b"cc: source could not be saved."),
        Err(StartError::AiDisabled)=>console.output.write_line(b"cc: unexpected policy failure."),
    }
    true
}}
// ------------------------=
// FUNC: poll
// DESC: Keeps compiler work off input dispatch, cancels lost ownership, and reports actual compiler output through the existing panel.
// ------------------=
pub(super) fn poll(console:&mut ConsoleRuntime) {unsafe {
    crate::drivers::camera::poll();
    poll_voice_progress(console);
    poll_app(console);
    if crate::runtime::ai::with_ai_runtime(|ai|ai.software_execution(console.current_user.0)
        .is_some_and(|execution|execution.interaction_active)) {
        generation_progress(console,VoiceStep::InteractionReady);
    }
    poll_lease(console);
}}
// ------------------------=
// FUNC: poll_remote
// DESC: Advances SSH-owned compiler and program work independently of desktop voice progress and presentation.
// ------------------=
pub(super) fn poll_remote(console:&mut ConsoleRuntime) { poll_app(console); unsafe {poll_lease(console);} }
// ------------------------=
// FUNC: remote_busy
// DESC: Reports only compilation or native execution owned by this authenticated shell.
// ------------------=
pub(super) fn remote_busy(console:&ConsoleRuntime)->bool {unsafe{
    (&*(&raw const LEASE)).as_ref().is_some_and(|lease|lease.owner.0==console.current_session.0)
        || (&*(&raw const APP)).as_ref().is_some_and(|(owner,_)|owner.0==console.current_session.0)
}}
// ------------------------=
// FUNC: waiting_input
// DESC: Admits remote stdin only when the caller's native application is parked on an input read.
// ------------------=
pub(super) fn waiting_input(console:&ConsoleRuntime)->bool {unsafe{
    (&*(&raw const APP)).as_ref().is_some_and(|(owner,_)|owner.0==console.current_session.0)
        && (&*(&raw const APP_INPUT)).waiting
}}
// ------------------------=
// FUNC: remote_cancel
// DESC: Cancels only the remote caller's native lease and stdin without touching another session's program.
// ------------------=
pub(super) fn remote_cancel(console:&mut ConsoleRuntime) {unsafe{
    if let Some(lease)=(&*(&raw const LEASE)).as_ref().filter(|lease|lease.owner.0==console.current_session.0){let _=job::cancel(lease.owner);}
    if (&*(&raw const APP)).as_ref().is_some_and(|(owner,_)|owner.0==console.current_session.0){APP_CANCEL=true;(&mut *(&raw mut APP_INPUT)).close();}
}}
// ------------------------=
// FUNC: poll_lease
// DESC: Completes the shared native compilation under its original shell authority.
// ------------------=
unsafe fn poll_lease(console:&mut ConsoleRuntime) {unsafe {
    let Some(lease)=(&mut *(&raw mut LEASE)).as_mut() else{return;};
    if super::remote_commands::foreign_owner(lease.owner.0,console) {return;}
    let owner=SecurityIdentity(console.current_session.0);
    let now=crate::runtime::ai::qwen::workers::clock_ns();
    let target=REPLY_TARGET;
    let mut launch_path=[0u8;95];let mut launch_length=0;
    let workflow_current=!lease.generated || assistant::read(2).workflow_goal==lease.software_goal
        && crate::runtime::ai::with_ai_runtime(|ai|ai.generation_workflow_current(lease.software_goal));
    if !workflow_current {let _=job::cancel(lease.owner);}
    let allowed=workflow_current && active(console)&&(target==ReplyTarget::Console||console.ai_chat_allowed()&&console.assistant_owner_alive(2))
        && <Lease as crate::storage::object::ObjectCapabilityPolicy>::authorize(lease,crate::storage::object::ObjectOperation::Create,None);
    let finished=job::poll(owner,allowed,now) || !workflow_current;
    if workflow_current && lease.owner==owner && job::status(owner)==job::Status::Link && !lease.compile_output_reported {
        job::stage_diagnostics(owner,job::Status::Link,|diagnostics,truncated| {
            report_stage_output(console,b"Compiler output",diagnostics,truncated,&lease.source_path[..lease.source_path_length]);
            publish_workflow(2,5+lease.source_length,diagnostics.len(),lease.name.len());
            schedule_voice_progress(VoiceStep::Linking);
        });
        lease.compile_output_reported=true;
        console.redraw();
    }
    if !finished{return;}
    let finish_local=allowed && lease.owner==owner && target==ReplyTarget::Console && console.output.remote.is_none();
    let mut launched=false;
    if workflow_current && lease.owner==owner {
        let mut panel=assistant::read(2);
        let mut published_artifact=false;
        job::result(owner,|status,binary,diagnostics,_truncated| {
            if target==ReplyTarget::Assistant {
                (&mut *(&raw mut EDITOR_DIAGNOSTICS)).record(owner.0,lease.document_revision,
                    if status==job::Status::Failed {diagnostics} else {b""});
            }
            if status==job::Status::Complete {
                if lease.staged {
                    if !allowed || !publish_verified_repair(console,&mut panel,lease.document_revision,lease.source_fingerprint){
                        panel.generation=assistant::GenerationStatus::Failed;panel.reply(b"The editor or saved source changed. The repaired executable was not published.");return;
                    }
                    lease.document_revision=panel.document_revision;
                    if let Some(snapshot)=(&mut *(&raw mut COMPILE_RECOVERY)).as_mut(){
                        let mut binding=snapshot.binding;binding.editor_revision=lease.document_revision;
                        if let Some((object,version))=panel.source_binding{binding.source_object=object;binding.source_version=version;}
                        binding.workflow_source_revision=crate::runtime::ai::with_ai_runtime(|ai|ai.software_execution(console.current_user.0).filter(|e|Some(e.goal)==lease.software_goal).map_or(0,|e|e.source_revision));
                        COMPILE_RECOVERY=generated_app_recovery::Snapshot::new(binding,console.editor_document.bytes(),&lease.request[..lease.request_length],&lease.source_path[..lease.source_path_length]);
                    }
                }
                report_stage_output(console,b"Linker output",diagnostics,_truncated,&lease.source_path[..lease.source_path_length]);
                let prefix=b"/home/default/";
                let mut path=[0;95];path[..prefix.len()].copy_from_slice(prefix);
                path[prefix.len()..prefix.len()+lease.name.len()].copy_from_slice(&lease.name);
                let length=prefix.len()+lease.name.len();
                let saved=crate::storage::object_save_download(crate::storage::object::DownloadCreateRequest {
                    name:&lease.name,content:binary,path:&path[..length],media_type:b"application/x-elf",
                    owner:crate::storage::object::ObjectId(console.current_user.0),
                },lease);
                if let Ok(reference)=saved {
                    published_artifact=true;
                    if let Err(error)=console.register_created_application(&lease.source_path[..lease.source_path_length],&path[..length],lease.source_fingerprint){console.output.write_line(error);}
                    if let Some(goal)=lease.software_goal {
                        crate::runtime::ai::with_ai_runtime(|ai|ai.record_software_event(goal,console.current_user.0,
                            crate::runtime::ai::intelligence::software::Event::Compiled{artifact:reference.id.0}));
                    }
                    if lease.launch {launch_path[..length].copy_from_slice(&path[..length]);launch_length=length;}
                    INFINITY_NATIVE_APP_NAME=lease.name;
                    let state=&mut *(&raw mut INFINITY_NATIVE_APP_SNAPSHOT);
                    state[2]=state[2].wrapping_add(1);state[3]=1;
                    state[4]=u64::from_le_bytes(reference.id.0[..8].try_into().unwrap());
                    state[5]=u64::from_le_bytes(reference.id.0[8..].try_into().unwrap());
                    let mut message=[0;160];let lead=b"Compiled successfully. Executable: ";
                    message[..lead.len()].copy_from_slice(lead);message[lead.len()..lead.len()+length].copy_from_slice(&path[..length]);
                    console.output.write_line(&message[..lead.len()+length]);
                    publish_workflow(3,5+lease.source_length,diagnostics.len(),length);
                    schedule_voice_progress(VoiceStep::ExecutableReady);
                    if target==ReplyTarget::Assistant{panel.reply(&message[..lead.len()+length]);}
                }else{
                    console.output.write_line(b"Executable publication failed; no existing file was overwritten.");
                    schedule_voice_progress(VoiceStep::Failed);
                    if target==ReplyTarget::Assistant{panel.reply(b"Compilation succeeded, but the executable could not be saved. No existing file was overwritten.");}
                }
            }else if !diagnostics.is_empty(){
                report_stage_output(console,b"Compiler output",diagnostics,_truncated,&lease.source_path[..lease.source_path_length]);
                publish_workflow(6,5+lease.source_length,diagnostics.len(),lease.name.len());
                let mut repairing=false;
                if target==ReplyTarget::Assistant {
                    panel.reply(diagnostics);
                    if status==job::Status::Failed && allowed && lease.generated
                        && panel.queue_compiler_repair(&lease.request[..lease.request_length],lease.document_revision,console.assistant_revision(),diagnostics) {
                        repairing=true;
                        panel.reply(b"The compiler found errors. Repairing this unchanged source using its diagnostics (maximum two attempts). Your source is saved; no app has launched.");
                    }
                }
                schedule_voice_progress(if repairing {VoiceStep::Repairing}
                    else if status==job::Status::Cancelled {VoiceStep::Cancelled}else{VoiceStep::Failed});
            }else if status==job::Status::Cancelled{
                console.output.write_line(b"Compilation cancelled. No executable was published.");
                publish_workflow(6,5+lease.source_length,0,lease.name.len());
                schedule_voice_progress(VoiceStep::Cancelled);
                if target==ReplyTarget::Assistant{panel.reply(b"Compilation cancelled. No executable was published.");}
            }else{
                report_stage_output(console,b"Compiler output",diagnostics,_truncated,&lease.source_path[..lease.source_path_length]);
                console.output.write_line(b"Native compilation failed; no executable was published.");
                publish_workflow(6,5+lease.source_length,0,lease.name.len());
                schedule_voice_progress(VoiceStep::Failed);
                if target==ReplyTarget::Assistant{panel.reply(b"Native compilation failed. The source remains in the editor; no executable was published.");}
            }
        });
        if let Some(goal)=lease.software_goal {
            if !published_artifact && panel.generation!=assistant::GenerationStatus::Queued {
                crate::runtime::ai::with_ai_runtime(|ai|ai.record_software_event(goal,console.current_user.0,
                    crate::runtime::ai::intelligence::software::Event::Failed{code:2}));
            }
        }
        if target==ReplyTarget::Assistant{assistant::write(2,panel);}console.redraw();
    }
    let lease=core::ptr::addr_of_mut!(LEASE).replace(None).unwrap();
    let recovery=core::ptr::addr_of_mut!(COMPILE_RECOVERY).replace(None);
    crate::runtime::with_runtime(|r|{let _=r.capabilities.retire_leaf(lease.capability,lease.owner);});
    if launch_length>0 {
        if APP_ACTIVE && lease.replacement.is_some_and(|instance|
            crate::runtime::ai::application_host::context().is_some_and(|current|current.instance==instance))
            && lease.source_path[..lease.source_path_length] == (&*(&raw const APP_SOURCE_PATH))[..APP_SOURCE_PATH_LENGTH]
            && (&*(&raw const APP)).as_ref().is_some_and(|(owner,_)|*owner==lease.owner) {
            APP_CANCEL=true;poll_app(console);
        }
        let previous_context=crate::runtime::ai::application_host::context().map(|context|context.instance);
        launch(console,&launch_path[..launch_length]);
        let launched_context=crate::runtime::ai::application_host::context().map(|context|context.instance)
            .filter(|context|Some(*context)!=previous_context && APP_ACTIVE);
        launched=launched_context.is_some();
        if let Some(context)=launched_context {
            APP_SOURCE_PATH=lease.source_path;APP_SOURCE_PATH_LENGTH=lease.source_path_length;
            if let Some(mut recovery)=recovery {
                recovery.binding.context=context;
                APP_RECOVERY=Some(recovery);
            }
        }
        if let Some(goal)=lease.software_goal {
            let event=launched_context.map(|context|
                crate::runtime::ai::intelligence::software::Event::Launched{context})
                .unwrap_or(crate::runtime::ai::intelligence::software::Event::Failed{code:3});
            crate::runtime::ai::with_ai_runtime(|ai|ai.record_software_event(goal,console.current_user.0,event));
        }
        if launched_context.is_some() && lease.interaction_length>0 {
            let _=crate::runtime::ai::with_ai_runtime(|ai|ai.start_application_agent(console.current_user.0,console.current_session.0,&lease.interaction_objective[..lease.interaction_length],true));
        }
    }
    if finish_local && !launched {
        let _capture=crate::ui::command_terminal::Capture::new(true);
        console.output.finish_command();
        console.redraw();
    }
}}

// ------------------------=
// FUNC: launch
// DESC: Opens a bounded native ELF selected in File Navigator in a private user-mode process, never by calling its entry in the kernel.
// ------------------=
pub(super) fn launch(console:&mut ConsoleRuntime,path:&[u8])->bool {unsafe {
    if !path.ends_with(b".elf") {return false;}
    let services=console.system.firmware_runtime_services;
    let log = |reason: &str| {
        let _ = crate::storage::app_errors::record(path,super::certificate_time(services),
            "launch",format_args!("{reason}"));
    };
    if APP_ACTIVE || crate::runtime::ai::application_host::context().is_some() {
        console.command_window_suspended=true;console.open_execution_console();
        console.output.write_line(b"A native program is already running. Exit it or press Ctrl+C before launching another.");
        log("Native application already running");
        APP_LINE_OPEN=false;console.redraw();return true;
    }
    console.command_window_suspended=console.command_window.visible;
    console.open_execution_console();
    console.output.write_segments(&[b"Launching application: ",path]);
    publish_workflow(4,0,0,path.len());
    console.redraw();
    console.ai_chat_focus=0;
    crate::ui::native_uikit::close();APP_UI_REVISION=0;
    let mut panel=assistant::read(1);panel.focused=false;assistant::write(1,panel);
    if !active(console) {
        log("Cannot launch: the authenticated session is unavailable.");console.output.write_line(b"Cannot launch: the authenticated session is unavailable.");return true;
    }
    let Some((kernel,controller))=job::platform() else {
        log("Native execution is unavailable on this boot.");console.output.write_line(b"Native execution is unavailable on this boot.");return true;
    };
    let bytes=&mut *(&raw mut APP_BYTES);
    let Ok((_,length))=crate::storage::object_read_path(path,None,bytes) else {
        log("Cannot read this executable.");console.output.write_line(b"Cannot read this executable.");return true;
    };
    let owner=SecurityIdentity(console.current_session.0);
    if VOICE_OWNER!=owner || (&*(&raw const VOICE_PROGRESS)).snapshot().0==0 {
        VOICE_OWNER=owner;
        (&mut *(&raw mut VOICE_PROGRESS)).discard();
    }
    schedule_voice_progress(VoiceStep::Launching);
    match crate::runtime::native_app_task::Task::start(&bytes[..length],owner,2,
        crate::runtime::native_memory::memory_mut(),kernel,controller,u64::MAX) {
        Ok(task)=>{
            let name=path.rsplit(|b|*b==b'/').next().unwrap_or(path);
            APP_MONITOR=crate::runtime::with_runtime(|r|r.task_manager.native_start(&mut r.execution,crate::runtime::task_manager::IMAGE_NATIVE_C,name).ok()).flatten();
            if APP_MONITOR.is_none(){let _=task.release(crate::runtime::native_memory::memory_mut());log("No process slot available.");console.output.write_line(b"No process slot available.");return true;}
            let app_name = &mut *(&raw mut APP_LOG_NAME);
            app_name.fill(0);
            let count = name.len().min(app_name.len());
            app_name[..count].copy_from_slice(&name[..count]);
            let _=crate::runtime::ai::application_host::attach(console.current_user.0,console.current_session.0);
            MONITOR_RESUME_NS=0;APP=Some((owner,task));APP_ACTIVE=true;APP_OUTPUT_LENGTH=0;
            (&mut *(&raw mut APP_NETWORK)).reset(owner,false);
            APP_RECOVERY=None;
            app_io_receipt(true,0,0);
            APP_SOURCE_PATH_LENGTH=0;
            APP_INPUT=native_input::Input::new();APP_CANCEL=false;APP_LINE_OPEN=false;
            console.reset_input();
            INFINITY_NATIVE_APP_SNAPSHOT[3]=2;
            INFINITY_NATIVE_APP_SNAPSHOT[6]=0;INFINITY_NATIVE_APP_SNAPSHOT[7]=0;
            console.output.write_line(b"Application launched in an isolated native process.");
            publish_workflow(5,0,0,path.len());
            schedule_voice_progress(VoiceStep::Running);
        }
        Err(error)=>{
            let _ = crate::storage::app_errors::record(path,super::certificate_time(console.system.firmware_runtime_services),
                "launch",format_args!("Executable rejected: {error:?}"));
            console.output.write_line(b"Executable rejected: invalid format, architecture, permissions, or insufficient memory.");
            schedule_voice_progress(VoiceStep::LaunchFailed);
        },
    }
    console.redraw();true
}}
// ------------------------=
// FUNC: input
// DESC: Routes focused terminal input to the running program before shell history or command execution can observe it.
// ------------------=
pub(super) fn input(console:&mut ConsoleRuntime,key:ConsoleKey)->bool {unsafe {
    if !APP_ACTIVE{return false;}
    if (&*(&raw const APP)).as_ref().is_none_or(|(owner,_)|owner.0!=console.current_session.0){return false;}
    if crate::ui::native_uikit::presentation().active {
        match key {
            ConsoleKey::Shortcut(b'c')=>APP_CANCEL=true,
            ConsoleKey::Escape=>{let _=crate::ui::native_uikit::request_close();},
            _=>{},
        }
        return true;
    }
    match key {
        ConsoleKey::Shortcut(b'c')=>{APP_CANCEL=true;console.reset_input();},
        ConsoleKey::Shortcut(b'd')=>{(&mut *(&raw mut APP_INPUT)).close();},
        ConsoleKey::Enter=>{
            if (&mut *(&raw mut APP_INPUT)).submit(&console.command[..console.command_length]) {
                INFINITY_NATIVE_APP_SNAPSHOT[6]=0;
                if console.output.remote.is_none(){console.output.write_line(&console.command[..console.command_length]);}
                APP_LINE_OPEN=false;console.reset_input();
            }
        },
        _=>{console.edit_input(key);},
    }
    true
}}
// ------------------------=
// FUNC: poll_app
// DESC: Runs one bounded application slice with checked terminal I/O, parked reads and authenticated cancellation.
// ------------------=
fn poll_app(console:&mut ConsoleRuntime) {unsafe {
    use crate::runtime::native_process::State;
    let Some((owner,task))=(&mut *(&raw mut APP)).as_mut() else{return;};
    if super::remote_commands::foreign_owner(owner.0,console) {return;}
    let attached=crate::ui::editor_chrome::terminal::inspect(|state|state.attached) && console.assistant_owner_alive(2);
    let result_authorized=*owner==SecurityIdentity(console.current_session.0)&&active(console)&&(console.output.remote.is_some()||console.assistant_owner_alive(1)||attached);
    let authorized=result_authorized&&!APP_CANCEL;
    let monitor=APP_MONITOR.and_then(|h|crate::runtime::with_runtime(|r|r.execution.get(h).map(|c|(c.state,c.budget))).flatten());
    let status=monitor.map(|v|v.0);
    let authorized=authorized && status!=Some(crate::runtime::execution::ContextState::Stopped);
    if authorized && (status==Some(crate::runtime::execution::ContextState::Waiting)||(&*(&raw const APP_INPUT)).waiting) {return;}
    if !authorized {crate::drivers::camera::cancel(*owner);}
    let now=crate::runtime::ai::qwen::workers::clock_ns();
    if let Some((_, budget))=monitor {
        if authorized && budget.cpu_weight<100 && now<MONITOR_RESUME_NS{return;}
        crate::runtime::native_memory::memory_mut().monitor_limit(false,2,budget.memory_limit);
    }
    let state=task.poll(now,authorized,|caller,tables,op,args| {
        if let Some(result)=(&mut *(&raw mut APP_NETWORK)).syscall(tables,op,args) {return result;}
        if (0x1260..=0x1262).contains(&op) {return crate::drivers::camera::dispatch(caller,tables,op,args);}
        if op==0x1003 {
            if args[1]>1024 {app_io_receipt(false,3,1);return -22;}
            let count=(&mut *(&raw mut APP_INPUT)).read(args[1] as usize,|bytes|
                crate::runtime::native_memory::copy_to_user(tables,args[0],bytes).is_ok());
            if count>0 {app_io_receipt(false,0,count as usize);}
            else if count<0 && count != -11 {app_io_receipt(false,3,1);}
            return count;
        }
        if (0x1140..=0x1142).contains(&op) {
            return native_uikit_syscall(tables,op,args);
        }
        if (0x1150..=0x1156).contains(&op) {
            return native_interaction_syscall(tables,op,args,console.current_session.0);
        }
        if op!=0x1002{return -88;}
        if args[1]>4096 || args[2]>2 {app_io_receipt(false,3,1);return -22;}
        let length=args[1] as usize;
        if length>4096-APP_OUTPUT_LENGTH {app_io_receipt(false,3,1);return -28;}
        let buffer=&mut *(&raw mut APP_OUTPUT);
        if crate::runtime::native_memory::copy_from_user(tables,args[0],&mut buffer[APP_OUTPUT_LENGTH..APP_OUTPUT_LENGTH+length]).is_err(){app_io_receipt(false,3,1);return -14;}
        if args[2]==2 {
            if let Some(recovery)=(&mut *(&raw mut APP_RECOVERY)).as_mut() {
                recovery.record_stderr(&buffer[APP_OUTPUT_LENGTH..APP_OUTPUT_LENGTH+length]);
            }
        }
        APP_OUTPUT_LENGTH+=length;
        app_io_receipt(false,if args[2]==2 {2}else{1},length);
        length as i64
    });
    if let Some(h)=APP_MONITOR{
        let timestamp=crate::runtime::ai::qwen::workers::clock_ns();
        let busy=timestamp.saturating_sub(now);
        MONITOR_RESUME_NS=timestamp.saturating_add(crate::runtime::task_manager::TaskManager::native_cooldown_ns(busy,monitor.map_or(100,|v|v.1.cpu_weight)));
        let sample=timestamp.saturating_sub(MONITOR_SAMPLE_NS)>=1_000_000_000;
        let bytes=if sample{MONITOR_SAMPLE_NS=timestamp;Some(crate::runtime::native_memory::memory_mut().resident_bytes(2))}else{None};
        crate::runtime::with_runtime(|r|{if let Some(c)=r.execution.get_mut(h){c.usage.timed=true;c.usage.busy_ns=c.usage.busy_ns.saturating_add(busy);if let Some(n)=bytes{c.usage.memory_bytes=n;}}});
    }
    let ui_revision=crate::ui::native_uikit::presentation().revision;
    if ui_revision!=APP_UI_REVISION {
        if crate::ui::native_uikit::presentation().active&&!console.command_window.visible{console.open_command_window();}
        APP_UI_REVISION=ui_revision;console.redraw();
    }
    if APP_OUTPUT_LENGTH>0 {
        if let Some(output)=console.output.remote.as_mut() {
            output.stdout.write(&(&*(&raw const APP_OUTPUT))[..APP_OUTPUT_LENGTH]);
            INFINITY_NATIVE_APP_SNAPSHOT[7]=INFINITY_NATIVE_APP_SNAPSHOT[7].saturating_add(APP_OUTPUT_LENGTH as u64);
            APP_OUTPUT_LENGTH=0;
        } else {
        crate::ui::command_terminal::mutate(|s|{if s.authorized{s.append(&(&*(&raw const APP_OUTPUT))[..APP_OUTPUT_LENGTH]);}});
        crate::ui::editor_chrome::terminal::mutate(|terminal|terminal.append(&(&*(&raw const APP_OUTPUT))[..APP_OUTPUT_LENGTH]));
        for &byte in &(&*(&raw const APP_OUTPUT))[..APP_OUTPUT_LENGTH] {
            if byte==b'\r'{continue;}
            if !APP_LINE_OPEN {console.output.write_line(b"");APP_LINE_OPEN=true;}
            if byte==b'\n'{APP_LINE_OPEN=false;continue;}
            let row=console.output.count-1;
            if console.output.lengths[row]==LINE_CAPACITY {console.output.write_line(b"");}
            let row=console.output.count-1;let column=console.output.lengths[row];
            console.output.lines[row][column]=if byte.is_ascii_graphic()||byte==b' '{byte}else{b' '};
            console.output.lengths[row]+=1;
        }
        INFINITY_NATIVE_APP_SNAPSHOT[7]=INFINITY_NATIVE_APP_SNAPSHOT[7].saturating_add(APP_OUTPUT_LENGTH as u64);
        APP_OUTPUT_LENGTH=0;console.redraw();
        }
    }
    if state==State::Runnable {INFINITY_NATIVE_APP_SNAPSHOT[6]=u64::from((&*(&raw const APP_INPUT)).waiting);}
    if state==State::Runnable{return;}
    if authorized && !matches!(state,State::Exited(0)|State::Cancelled) {
        let path=(&*(&raw const APP_LOG_NAME)).split(|b|*b==0).next().unwrap_or_default();
        let _ = crate::storage::app_errors::record(path,super::certificate_time(console.system.firmware_runtime_services),
            "execution",format_args!("{state:?}"));
    }
    let ui_was_active=crate::ui::native_uikit::presentation().active;
    crate::runtime::native_memory::memory_mut().monitor_limit(false,2,u64::MAX);
    if let Some(h)=core::ptr::addr_of_mut!(APP_MONITOR).replace(None){crate::runtime::with_runtime(|r|{let _=r.task_manager.end(&mut r.execution,h);if let Some(c)=r.execution.get_mut(h){c.usage.memory_bytes=0;}});}
    let (owner,task)=core::ptr::addr_of_mut!(APP).replace(None).unwrap();APP_ACTIVE=false;APP_SOURCE_PATH_LENGTH=0;
    (&mut *(&raw mut APP_NETWORK)).close();
    crate::drivers::camera::cancel(owner);
    let recovery=core::ptr::addr_of_mut!(APP_RECOVERY).replace(None);
    crate::runtime::ai::application_host::detach();
    let released=task.release(crate::runtime::native_memory::memory_mut()).is_ok();
    crate::ui::native_uikit::close();APP_UI_REVISION=0;
    if ui_was_active {
        console.command_window.visible=false;
        if console.desktop_app==DesktopAppKind::CommandWindow {console.desktop_app=DesktopAppKind::None;}
    }
    INFINITY_NATIVE_APP_SNAPSHOT[3]=if matches!(state,State::Exited(_))&&released{3}else{4};
    INFINITY_NATIVE_APP_SNAPSHOT[6]=if let State::Exited(code)=state{code as u64}else{u64::MAX};
    if let Some(recovery)=recovery.as_ref() {
        let failure=if state==State::Cancelled {generated_app_recovery::Failure::Cancelled}
        else if !released {generated_app_recovery::Failure::Release} else {
            match state {
                State::Exited(code)=>generated_app_recovery::Failure::Exit(code),
                State::Faulted(reason,address,pc)=>generated_app_recovery::Failure::Fault(reason,address,pc),
                State::Cancelled=>generated_app_recovery::Failure::Cancelled,
                State::Deadline=>generated_app_recovery::Failure::Deadline,
                State::Budget=>generated_app_recovery::Failure::Budget,
                _=>generated_app_recovery::Failure::Platform,
            }
        };
        report_app_failure(console,recovery,failure,authorized);
    }
    if owner==SecurityIdentity(console.current_session.0) {
        if let Some(output)=console.output.remote.as_mut(){
            output.status=match state{State::Exited(code)if released=>code as u32,State::Cancelled=>130,_=>70};
            if output.status!=0{output.diagnostic=crate::runtime::console_execution::Diagnostic::Unavailable;}
        }
        match state {
            State::Exited(code) if released=>console.output.write_number(b"Program exit status: ",code as u64),
            State::Cancelled=>console.output.write_line(b"Program cancelled."),
            _=>console.output.write_line(b"Program stopped safely (fault, deadline, or resource limit)."),
        }
        if result_authorized && console.output.remote.is_none() {
            let _capture=crate::ui::command_terminal::Capture::new(true);
            console.output.finish_command();
        }
        console.redraw();
    }
}}

// ------------------------=
// FUNC: report_app_failure
// DESC: Records genuine runtime failure and may queue a bounded source-only repair of the exact unchanged generated program; never reruns application side effects.
// ------------------=
unsafe fn report_app_failure(console:&mut ConsoleRuntime,recovery:&generated_app_recovery::Snapshot,
    failure:generated_app_recovery::Failure,authorized:bool) {
    let binding=recovery.binding;
    if failure==generated_app_recovery::Failure::Cancelled {
        if let Some(goal)=binding.goal {
            crate::runtime::ai::with_ai_runtime(|ai|ai.cancel_generated_execution(
                goal,binding.user,binding.source_object,binding.workflow_source_revision,binding.context));
        }
        return;
    }
    if !failure.observed_failure(){return;}
    if let Some(goal)=binding.goal {
        crate::runtime::ai::with_ai_runtime(|ai|ai.record_software_event(goal,binding.user,
            crate::runtime::ai::intelligence::software::Event::RuntimeFailed {
                source:binding.source_object,revision:binding.workflow_source_revision,
                context:binding.context,code:3,
            }));
    }
    if !failure.repairable(){return;}
    if binding.user!=console.current_user.0 || binding.session!=console.current_session.0
        || !active(console) {return;}
    let mut diagnostics=[0;generated_app_recovery::STDERR_BYTES];
    let length=recovery.diagnostics(failure,&mut diagnostics);
    if length==0{return;}
    let diagnostics=&diagnostics[..length];
    console.output.write_line(b"Generated application failed at runtime; it has not been restarted.");
    console.output.write_line(diagnostics);
    let mut panel=assistant::read(2);
    let stored_binding=crate::storage::object_inspect_path(recovery.path()).ok()
        .filter(|(metadata,_)|metadata.owner.0==binding.user)
        .map(|(metadata,_)|(metadata.object.id.0,metadata.current_version));
    let current=generated_app_recovery::Current {
        user:console.current_user.0,session:console.current_session.0,
        editor_revision:console.assistant_revision(),goal:panel.workflow_goal,
        source_binding:panel.source_binding.filter(|value|Some(*value)==stored_binding),
        source:console.editor_document.bytes(),request:&panel.request[..panel.request_len],
        path:&console.editor_document_path[..console.editor_document_path_length],
        authorized,editor_alive:console.assistant_owner_alive(2),ai_allowed:console.ai_chat_allowed(),
        idle:(&*(&raw const LEASE)).is_none()
            && crate::runtime::ai::with_ai_runtime(|ai|ai.app_turn_owner().is_none()),
    };
    // C exit codes are application-defined. A nonzero status alone does not
    // prove a source defect; only a native fault admits unattended C repair.
    if matches!(failure,generated_app_recovery::Failure::Fault(..))
        && recovery.can_repair(current,failure)
        && panel.queue_runtime_repair(recovery.request(),binding.editor_revision,console.assistant_revision(),diagnostics) {
        (&mut *(&raw mut EDITOR_DIAGNOSTICS)).record(binding.session,binding.editor_revision,diagnostics);
        panel.reply(b"The application failed at runtime. Repairing this unchanged source using its actual failure evidence. It will be revalidated, but will not run again until you explicitly choose Run.");
        assistant::write(2,panel);schedule_voice_progress(VoiceStep::Repairing);
    } else {
        // Do not overwrite a newer prompt/reply or mutate user-edited source.
        console.output.write_line(b"No automatic repair was admitted. Your current source and request are unchanged.");
        schedule_voice_progress(VoiceStep::Failed);
    }
}

// ------------------------=
// FUNC: native_interaction_syscall
// DESC: Copies bounded interaction packets across the process boundary without trusting application pointers or identity.
// ------------------=
pub(super) fn native_interaction_syscall<T:crate::runtime::native_memory::PageTable>(tables:&mut T,op:u64,args:[u64;6],session:[u8;16])->i64 {
    use crate::runtime::native_memory::{copy_from_user,copy_to_user};
    let length=match op {0x1150=>2072,0x1151=>192,0x1152=>8,0x1153=>72,0x1154=>16,0x1155=>416,0x1156=>592,_=>return -3};
    if args[1]!=length as u64 {return -3;}
    let mut input=[0u8;2072];
    if copy_from_user(tables,args[0],&mut input[..length]).is_err(){return -14;}
    // Validate the complete destination before consuming a deliver-once request.
    if matches!(op,0x1153|0x1156) && copy_to_user(tables,args[0],&input[..length]).is_err(){return -14;}
    let mut output=[0u8;592];
    match crate::runtime::ai::application_host::syscall(op,session,&input[..length],&mut output,crate::runtime::ai::qwen::workers::clock_ns()) {
        Ok(written)=>{
            if written>0 && copy_to_user(tables,args[0],&output[..written]).is_err(){return -14;}
            written as i64
        },
        Err(crate::runtime::ai::application::Error::Denied)=>-13,
        Err(crate::runtime::ai::application::Error::Busy)=>-16,
        Err(crate::runtime::ai::application::Error::Stale)=>-116,
        Err(_)=>-3,
    }
}

// ------------------------=
// FUNC: native_uikit_syscall
// DESC: Decodes bounded declarative UI Kit packets from the active isolated application.
// ------------------=
pub(super) fn native_uikit_syscall<T:crate::runtime::native_memory::PageTable>(tables:&mut T,op:u64,args:[u64;6])->i64 {
    use crate::runtime::native_memory::{copy_from_user,copy_to_user};
    if op==0x1140 {
        if args[1] < 64 {return -3;}
        let mut bytes=[0u8;64];
        if copy_from_user(tables,args[0],&mut bytes).is_err(){return -14;}
        if read_u32(&bytes,0)!=1 {return -3;}
        let width=read_u32(&bytes,4);let height=read_u32(&bytes,8);
        let length=read_u32(&bytes,12) as usize;
        if length==0||length>48{return -3;}
        return if crate::ui::native_uikit::open(width,height,&bytes[16..16+length]){0}else{-3};
    }
    if op==0x1141 {
        if args[1] < 64 {return -3;}
        let mut bytes=[0u8;64];
        if copy_from_user(tables,args[0],&mut bytes).is_err(){return -14;}
        if read_u32(&bytes,0)!=1 {return -3;}
        let kind=match read_u32(&bytes,8){
            1=>crate::ui::native_uikit::ElementKind::Label,
            2=>crate::ui::native_uikit::ElementKind::Display,
            3=>crate::ui::native_uikit::ElementKind::Button,
            _=>return -3,
        };
        let length=read_u32(&bytes,28) as usize;
        if length>32{return -3;}
        let mut label=[0u8;32];label[..length].copy_from_slice(&bytes[32..32+length]);
        let element=crate::ui::native_uikit::Element{id:read_u32(&bytes,4),kind,
            x:read_u32(&bytes,12),y:read_u32(&bytes,16),width:read_u32(&bytes,20),
            height:read_u32(&bytes,24),label,label_length:length};
        return if crate::ui::native_uikit::upsert(element){0}else{-3};
    }
    if op==0x1142 {
        if args[1] < 16 {return -3;}
        let Some(event)=crate::ui::native_uikit::poll() else{return 0;};
        let mut bytes=[0u8;16];bytes[..4].copy_from_slice(&1u32.to_le_bytes());
        bytes[4..8].copy_from_slice(&event.kind.to_le_bytes());
        bytes[8..12].copy_from_slice(&event.id.to_le_bytes());
        bytes[12..].copy_from_slice(&event.value.to_le_bytes());
        return if copy_to_user(tables,args[0],&bytes).is_ok(){1}else{-14};
    }
    -88
}

// ------------------------=
// FUNC: read_u32
// DESC: Reads one aligned-independent little-endian field from a validated UI Kit packet.
// ------------------=
fn read_u32(bytes:&[u8],offset:usize)->u32 {
    u32::from_le_bytes(bytes[offset..offset+4].try_into().unwrap())
}

// ------------------------=
// FUNC: activate_uikit
// DESC: Sends one content-local pointer activation to the running native UI application.
// ------------------=
pub(super) fn activate_uikit(x:u32,y:u32,width:u32,height:u32,scale:u32)->bool {
    let presentation=crate::ui::native_uikit::presentation();
    if !presentation.active||x>=width||y>=height||scale==0{return false;}
    crate::ui::native_uikit::activate(x/scale,y/scale)
}

// ------------------------=
// FUNC: close_uikit
// DESC: Requests graceful native UI closure before the scheduler cancellation fallback.
// ------------------=
pub(super) fn close_uikit()->bool {
    crate::ui::native_uikit::request_close()
}

// ------------------------=
// FUNC: owns_uikit_window
// DESC: Resolves the current C application's window name only for its authenticated live session, without trusting model-supplied ownership.
// ------------------=
pub(super) fn owns_uikit_window(console: &ConsoleRuntime, name: Option<&[u8]>) -> bool {
    if !active(console) { return false; }
    unsafe {
        if !APP_ACTIVE || !(&*(&raw const APP)).as_ref()
            .is_some_and(|(owner,_)| *owner == SecurityIdentity(console.current_session.0)) { return false; }
    }
    let presentation = crate::ui::native_uikit::presentation();
    presentation.active && name.map(|name| presentation.title[..presentation.title_length].eq_ignore_ascii_case(name))
        .unwrap_or(console.desktop_app == DesktopAppKind::CommandWindow && console.command_window.visible)
}
