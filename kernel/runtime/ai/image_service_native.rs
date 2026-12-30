//! Native adapters for the image job state machine; no host file or network service.
use super::*;
use crate::runtime::ai::image_generation::backend;
use crate::runtime::identity::{StableId,SESSION_PERSONAL_WRITE,SESSION_AI_USE};
use crate::storage::object::{ObjectCapabilityPolicy,ObjectOperation,ObjectRef,ObjectId,Space,ObjectType};

static mut MANAGER:Manager=Manager::new();
static mut BITMAP:[u8;encoding::MAX_ENCODED_BYTES]=[0;encoding::MAX_ENCODED_BYTES];
#[used]
#[no_mangle]
pub static mut INFINITY_IMAGE_SERVICE_SNAPSHOT:[u64;24]=[0;24];
#[used]
#[no_mangle]
pub static mut INFINITY_IMAGE_ADMISSION_SNAPSHOT:[u64;24]=[0;24];
pub(super) struct NativeAccess;
struct NativeBackend {
    start_invoked:bool,spawn_invoked:bool,spawn_accepted:bool,
    workers:crate::runtime::ai::qwen::workers::ImageAdmissionStatus,
}
pub(super) struct NativeStore;
struct SavePolicy(Actor);

// ------------------------=
// FUNC: diagnostic_error
// DESC: Keeps image job and admission receipts on the same explicit stable error ABI.
// ------------------=
fn diagnostic_error(error:Option<Error>)->u64 {
    match error {None=>0,Some(Error::Denied)=>1,Some(Error::Busy)=>2,Some(Error::InvalidPrompt)=>3,
        Some(Error::Unavailable)=>4,Some(Error::ProcessorCapacity)=>5,Some(Error::Memory)=>6,Some(Error::Model)=>7,
        Some(Error::Deadline)=>8,Some(Error::Engine)=>9,Some(Error::Storage)=>10,Some(Error::InvalidOutput)=>11,
        Some(Error::NotFound)=>12,Some(Error::ResultChanged)=>13}
}
// ------------------------=
// FUNC: diagnostic_engine_stage
// DESC: Encodes observed native engine phases independently of Rust enum layout.
// ------------------=
fn diagnostic_engine_stage(stage:backend::Stage)->u64 {
    match stage {backend::Stage::Idle=>0,backend::Stage::Queued=>1,backend::Stage::Loading=>2,
        backend::Stage::Encoding=>3,backend::Stage::Denoising=>4,backend::Stage::Decoding=>5,
        backend::Stage::Ready=>6,backend::Stage::Cancelled=>7,backend::Stage::Failed=>8}
}
// ------------------------=
// FUNC: publish_admission
// DESC: Retains one content-free BSP submit result and its observed pre-spawn worker state; no rejected attempt becomes an image job.
// ------------------=
fn publish_admission(request:Request<'_>,result:Result<u64,Error>,engine:&NativeBackend,before:backend::Snapshot,available:bool) {
    let after=backend::poll();let mut values=[0u64;24];values[0]=0x494d4741444d3031;values[1]=1;
    values[3]=request.correlation;values[4]=match request.origin {Origin::Widget=>1,Origin::Console=>2,Origin::Remote=>3,Origin::Agent=>4};
    values[5]=if result.is_ok(){1}else{2};values[6]=diagnostic_error(result.err());values[7]=result.unwrap_or(0);
    values[8]=u64::from_le_bytes(request.actor.owner[..8].try_into().unwrap());values[9]=u64::from_le_bytes(request.actor.owner[8..].try_into().unwrap());
    values[10]=u64::from_le_bytes(request.actor.session[..8].try_into().unwrap());values[11]=u64::from_le_bytes(request.actor.session[8..].try_into().unwrap());
    values[12]=u64::from(available)|(u64::from(engine.workers.eligible!=0)<<1)|(u64::from(engine.workers.waiting)<<2)
        |(u64::from(engine.spawn_invoked)<<3)|(u64::from(engine.spawn_accepted)<<4)|(u64::from(engine.start_invoked)<<5);
    values[13]=engine.workers.ready as u64;values[14]=engine.workers.eligible as u64;values[15]=engine.workers.idle as u64;
    values[16]=before.id;values[17]=diagnostic_engine_stage(before.stage);values[18]=after.id;values[19]=diagnostic_engine_stage(after.stage);
    values[20]=diagnostic_error(before.error.map(engine_error));values[21]=diagnostic_error(after.error.map(engine_error));
    values[22]=crate::runtime::ai::qwen::workers::clock_ns();
    unsafe {
        let target=core::ptr::addr_of_mut!(INFINITY_IMAGE_ADMISSION_SNAPSHOT).cast::<u64>();
        let sequence=target.add(2).read_volatile().wrapping_add(2)&!1;
        target.add(2).write_volatile(sequence|1);target.add(23).write_volatile(sequence|1);
        core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
        for (index,value) in values.iter().enumerate() {if index!=2&&index!=23 {target.add(index).write_volatile(*value);}}
        core::sync::atomic::fence(core::sync::atomic::Ordering::Release);
        target.add(23).write_volatile(sequence);target.add(2).write_volatile(sequence);
    }
}

// ------------------------=
// FUNC: publish_snapshot
// DESC: Publishes content-free versioned BSP receipts; stable phase/error codes never depend on Rust enum layout.
// ------------------=
fn publish_snapshot() {
    let mut values=[0u64;24];values[0]=0x494d475356433031;values[1]=1;
    if let Some(job)=unsafe{(&*(&raw const MANAGER)).diagnostic_snapshot()} {
        values[3]=job.id;values[4]=job.correlation;
        values[5]=u64::from_le_bytes(job.actor.owner[..8].try_into().unwrap());values[6]=u64::from_le_bytes(job.actor.owner[8..].try_into().unwrap());
        values[7]=u64::from_le_bytes(job.actor.session[..8].try_into().unwrap());values[8]=u64::from_le_bytes(job.actor.session[8..].try_into().unwrap());
        values[9]=match job.origin {Origin::Widget=>1,Origin::Console=>2,Origin::Remote=>3,Origin::Agent=>4};
        values[10]=match job.phase {Phase::Queued=>1,Phase::Loading=>2,Phase::Encoding=>3,Phase::Denoising=>4,Phase::Decoding=>5,
            Phase::Saving=>6,Phase::Cancelling=>7,Phase::Complete=>8,Phase::Cancelled=>9,Phase::Failed=>10};
        values[11]=job.step as u64;values[12]=job.total_steps as u64;
        values[13]=diagnostic_error(job.error);
        values[14]=job.width as u64;values[15]=job.height as u64;values[16]=job.peak_bytes;
        if let Some(artifact)=job.artifact {values[17]=u64::from_le_bytes(artifact.object[..8].try_into().unwrap());
            values[18]=u64::from_le_bytes(artifact.object[8..].try_into().unwrap());values[19]=artifact.version as u64;
            values[20]=artifact.width as u64;values[21]=artifact.height as u64;values[22]=1;}
    }
    unsafe {let target=&mut *(&raw mut INFINITY_IMAGE_SERVICE_SNAPSHOT);let sequence=target[2].wrapping_add(2)&!1;
        target[2]=sequence|1;target[23]=sequence|1;core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Release);
        target[..2].copy_from_slice(&values[..2]);target[3..23].copy_from_slice(&values[3..23]);
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Release);target[23]=sequence;target[2]=sequence;}
}

impl Access for NativeAccess {
    // ------------------------=
    // FUNC: allowed
    // DESC: Requires active credentials, the exact session, Personal write capability and the user's enabled AI grant.
    // ------------------=
    fn allowed(&self,actor:Actor)->bool {
        crate::runtime::with_runtime(|runtime|runtime.identity.console_session_authorized(StableId(actor.session),StableId(actor.owner))
            && runtime.identity.ai_profile(StableId(actor.owner)).is_some_and(|profile|profile.chat_enabled)
            && (0..crate::runtime::identity::MAX_SESSIONS).filter_map(|i|runtime.identity.session_nth(i))
                .any(|session|session.id.0==actor.session&&session.user.0==actor.owner
                    &&session.capabilities&(SESSION_PERSONAL_WRITE|SESSION_AI_USE)==(SESSION_PERSONAL_WRITE|SESSION_AI_USE)))
            .unwrap_or(false)
    }
}
// ------------------------=
// FUNC: engine_error
// DESC: Preserves actionable resource, model and deadline failures across the native boundary.
// ------------------=
fn engine_error(error:backend::Error)->Error {
    match error {backend::Error::Unavailable=>Error::Unavailable,backend::Error::Busy=>Error::Busy,
        backend::Error::InvalidPrompt=>Error::InvalidPrompt,backend::Error::InvalidSize=>Error::InvalidOutput,
        backend::Error::OutOfMemory=>Error::Memory,backend::Error::Model=>Error::Model,
        backend::Error::Deadline=>Error::Deadline,backend::Error::Engine=>Error::Engine}
}
impl NativeBackend {
    // ------------------------=
    // FUNC: new
    // DESC: Resets image-only attempt observations without retaining state across submit or polling calls.
    // ------------------=
    const fn new()->Self {Self{start_invoked:false,spawn_invoked:false,spawn_accepted:false,
        workers:crate::runtime::ai::qwen::workers::ImageAdmissionStatus{ready:0,eligible:0,idle:0,waiting:false}}}
}
impl Backend for NativeBackend {
    // ------------------------=
    // FUNC: start
    // DESC: Starts only the dedicated image worker using its private boot-provisioned model and memory arena.
    // ------------------=
    fn start(&mut self,request:EngineRequest<'_>)->Result<(),Error> {
        if !backend::available(){return Err(engine_error(backend::unavailable_error()));}
        self.start_invoked=true;self.workers=crate::runtime::ai::qwen::workers::image_admission_status();
        if !crate::runtime::ai::qwen::workers::image_capacity(){return Err(Error::ProcessorCapacity);}
        backend::start(backend::Request{id:request.id,prompt:request.prompt,seed:request.seed,
            width:request.width,height:request.height,deadline_ns:request.deadline_ns},
            |entry|{
                self.spawn_invoked=true;self.workers=crate::runtime::ai::qwen::workers::image_admission_status();
                self.spawn_accepted=unsafe{crate::runtime::ai::qwen::workers::background_image(entry)};self.spawn_accepted
            }).map_err(engine_error)
    }
    // ------------------------=
    // FUNC: poll
    // DESC: Copies actual native diffusion stage and step counters without inferring progress from elapsed time.
    // ------------------=
    fn poll(&mut self)->EngineSnapshot {
        let value=backend::poll_admission(|entry|unsafe{crate::runtime::ai::qwen::workers::background_image(entry)});
        EngineSnapshot{id:value.id,phase:match value.stage {
            backend::Stage::Idle|backend::Stage::Failed=>EnginePhase::Failed,
            backend::Stage::Queued=>EnginePhase::Queued,backend::Stage::Loading=>EnginePhase::Loading,
            backend::Stage::Encoding=>EnginePhase::Encoding,backend::Stage::Denoising=>EnginePhase::Denoising,
            backend::Stage::Decoding=>EnginePhase::Decoding,backend::Stage::Ready=>EnginePhase::Ready,
            backend::Stage::Cancelled=>EnginePhase::Cancelled},step:value.step,total_steps:value.total_steps,
            peak_bytes:value.peak_bytes,error:value.error.map(engine_error)}
    }
    // ------------------------=
    // FUNC: cancel
    // DESC: Requests image-only cancellation while retaining worker memory until acknowledgement.
    // ------------------=
    fn cancel(&mut self,id:u64) {let _=backend::cancel(id);}
    // ------------------------=
    // FUNC: output
    // DESC: Borrows immutable native RGB only for synchronous durable publication.
    // ------------------=
    fn output<R>(&mut self,id:u64,read:impl FnOnce(Image<'_>)->R)->Option<R> {
        backend::with_rgb(id,|image|read(Image{width:image.width,height:image.height,bytes:image.bytes}))
    }
    // ------------------------=
    // FUNC: release
    // DESC: Clears terminal RGB and prompt ownership after save, cancellation or failure.
    // ------------------=
    fn release(&mut self,id:u64) {let _=backend::release(id);}
}
impl ObjectCapabilityPolicy for SavePolicy {
    // ------------------------=
    // FUNC: authorize
    // DESC: Grants only the atomic image creation operations to the still-authorized session.
    // ------------------=
    fn authorize(&self,operation:ObjectOperation,object:Option<ObjectRef>)->bool {
        object.is_none()&&matches!(operation,ObjectOperation::Create|ObjectOperation::NamespaceAttach|ObjectOperation::RelationshipAttach)
            && NativeAccess.allowed(self.0)
    }
}
impl Store for NativeStore {
    // ------------------------=
    // FUNC: save
    // DESC: Writes an owned lossless image and MIME metadata to the user's Documents folder atomically without overwriting an existing image.
    // ------------------=
    fn save(&mut self,job:Snapshot,image:Image<'_>)->Result<Artifact,Error> {
        save_rgb(job.actor,job.id,job.format,image,unsafe{&mut *(&raw mut BITMAP)})
    }
}
// ------------------------=
// FUNC: save_rgb
// DESC: Persist authorized RGB data using caller-owned encoding scratch and the same personal-space policy.
// ------------------=
pub(crate) fn save_rgb(actor:Actor,id:u64,format:Format,image:Image<'_>,bitmap:&mut [u8])->Result<Artifact,Error> {
    if !NativeAccess.allowed(actor){return Err(Error::Denied);}
    let directory=crate::storage::provision_user_home(actor.owner).map_err(|_|Error::Storage)?
        .child(b"documents").ok_or(Error::Storage)?;
    let (parent,_)=crate::storage::object_inspect_path(directory.as_bytes()).map_err(|_|Error::Storage)?;
    if parent.owner.0!=actor.owner||parent.space!=Space::Personal||parent.kind!=ObjectType::NamespaceNode{return Err(Error::Denied);}
    let (width,height)=(image.width,image.height);
    let length=format.encode(image,bitmap)?;
    let nonce=crate::runtime::ai::qwen::workers::clock_ns() as u32;
    let result=(||{
        for attempt in 0..16u32 {
            let value=nonce.wrapping_add(id as u32).wrapping_add(attempt);
            let mut name=*b"image-0000000.png";
            name[14..17].copy_from_slice(format.extension());
            for index in 0..7 {name[6+index]=b"0123456789abcdef"[((value>>(24-index*4))&15) as usize];}
            let path=directory.child(&name).ok_or(Error::Storage)?;
            let request=crate::storage::object::DownloadCreateRequest{name:&name,content:&bitmap[..length],
                path:path.as_bytes(),media_type:format.mime(),owner:ObjectId(actor.owner)};
            match crate::storage::object_save_download(request,&SavePolicy(actor)) {
                Ok(reference)=>return Ok(Artifact{path:path.bytes,path_len:path.len,object:reference.id.0,
                    version:1,width,height}),
                Err(crate::storage::object::ObjectError::NameConflict)=>continue,
                Err(crate::storage::object::ObjectError::Unauthorized)=>return Err(Error::Denied),
                Err(_)=>return Err(Error::Storage),
            }
        }
        Err(Error::Storage)
    })();
    bitmap[..length].fill(0);result
}
// ------------------------=
// FUNC: submit
// DESC: Accepts the same typed image intent receipt from widget and command routes, then revalidates authority independently.
// ------------------=
pub fn submit(request:Request<'_>)->Result<u64,Error> {
    let mut engine=NativeBackend::new();engine.workers=crate::runtime::ai::qwen::workers::image_admission_status();
    let before=backend::poll();let available=backend::available();
    let result=unsafe{(&mut *(&raw mut MANAGER)).submit(request,&mut engine,&NativeAccess)};
    publish_admission(request,result,&engine,before,available);publish_snapshot();result
}
// ------------------------=
// FUNC: status
// DESC: Reads only the exact still-authorized session's image job and committed artifact.
// ------------------=
pub fn status(actor:Actor)->Result<Snapshot,Error> {unsafe{(&*(&raw const MANAGER)).status(actor,&NativeAccess)}}
// ------------------------=
// FUNC: cancel
// DESC: Cancels only the caller's pinned image job without affecting chat, speech or applications.
// ------------------=
pub fn cancel(actor:Actor,id:u64)->Result<bool,Error> {let result=unsafe{(&mut *(&raw mut MANAGER)).cancel(actor,id,&mut NativeBackend::new(),&NativeAccess)};publish_snapshot();result}
// ------------------------=
// FUNC: poll
// DESC: Advances image-only work even after its UI closes so revoked jobs are acknowledged and their arena can be released.
// ------------------=
pub fn poll()->bool {let changed=unsafe{(&mut *(&raw mut MANAGER)).poll(&mut NativeBackend::new(),&mut NativeStore,&NativeAccess)};
    if changed||unsafe{INFINITY_IMAGE_SERVICE_SNAPSHOT[0]==0}{publish_snapshot();}changed}
