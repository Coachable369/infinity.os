//! Session-owned image jobs; native execution and atomic persistence are separate, typed boundaries.
#[path="image_encoding.rs"]
pub mod encoding;
pub use encoding::Format;
pub const PROMPT_BYTES: usize = 4096;
pub const PATH_BYTES: usize = 96;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin { Widget, Console, Remote, Agent }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error { Denied, Busy, InvalidPrompt, Unavailable, ProcessorCapacity, Memory, Model, Deadline, Engine, Storage, InvalidOutput, NotFound, ResultChanged }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase { Queued, Loading, Encoding, Denoising, Decoding, Saving, Cancelling, Complete, Cancelled, Failed }
impl Phase {
    // ------------------------=
    // FUNC: active
    // DESC: Keeps cancellation and durable saving busy until their actual completion boundary.
    // ------------------=
    pub const fn active(self)->bool { !matches!(self,Self::Complete|Self::Cancelled|Self::Failed) }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Actor {pub owner:[u8;16],pub session:[u8;16]}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Artifact {pub path:[u8;PATH_BYTES],pub path_len:usize,pub object:[u8;16],pub version:u32,pub width:u32,pub height:u32}
impl Artifact {
    // ------------------------=
    // FUNC: path
    // DESC: Exposes only the initialized canonical path of a committed image.
    // ------------------=
    pub fn path(&self)->&[u8] {&self.path[..self.path_len.min(PATH_BYTES)]}
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub id:u64,pub correlation:u64,pub actor:Actor,pub origin:Origin,pub phase:Phase,
    pub step:u8,pub total_steps:u8,pub peak_bytes:u64,pub width:u32,pub height:u32,pub format:Format,
    pub artifact:Option<Artifact>,pub error:Option<Error>,
}
#[derive(Clone, Copy)]
pub struct Request<'a> {pub format:Format,pub actor:Actor,pub origin:Origin,pub correlation:u64,pub prompt:&'a[u8],pub seed:u64,pub width:u32,pub height:u32,pub deadline_ns:u64}
#[derive(Clone, Copy)]
pub struct EngineRequest<'a> {pub id:u64,pub prompt:&'a[u8],pub seed:u64,pub width:u32,pub height:u32,pub deadline_ns:u64}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnginePhase { Queued, Loading, Encoding, Denoising, Decoding, Ready, Cancelled, Failed }
#[derive(Clone, Copy)]
pub struct EngineSnapshot {pub id:u64,pub phase:EnginePhase,pub step:u8,pub total_steps:u8,pub peak_bytes:u64,pub error:Option<Error>}
pub struct Image<'a> {pub width:u32,pub height:u32,pub bytes:&'a[u8]}
pub trait Backend {
    // ------------------------=
    // FUNC: start
    // DESC: Copies one accepted prompt before launching the dedicated native image worker.
    // ------------------=
    fn start(&mut self,request:EngineRequest<'_>)->Result<(),Error>;
    // ------------------------=
    // FUNC: poll
    // DESC: Reads progress published by the worker without manufacturing elapsed-time percentages.
    // ------------------=
    fn poll(&mut self)->EngineSnapshot;
    // ------------------------=
    // FUNC: cancel
    // DESC: Requests cooperative cancellation without freeing a still-running worker's arena.
    // ------------------=
    fn cancel(&mut self,id:u64);
    // ------------------------=
    // FUNC: output
    // DESC: Borrows immutable RGB only while its completed native job retains the arena.
    // ------------------=
    fn output<R>(&mut self,id:u64,read:impl FnOnce(Image<'_>)->R)->Option<R>;
    // ------------------------=
    // FUNC: release
    // DESC: Releases only acknowledged terminal output and private prompt bytes.
    // ------------------=
    fn release(&mut self,id:u64);
}
pub trait Access {
    // ------------------------=
    // FUNC: allowed
    // DESC: Revalidates the exact active account/session and durable image-writing permission.
    // ------------------=
    fn allowed(&self,actor:Actor)->bool;
}
pub trait Store {
    // ------------------------=
    // FUNC: save
    // DESC: Commits the complete image and namespace reference atomically or publishes no image.
    // ------------------=
    fn save(&mut self,job:Snapshot,image:Image<'_>)->Result<Artifact,Error>;
}
pub struct Manager {next_id:u64,current:Option<Snapshot>}
impl Manager {
    // ------------------------=
    // FUNC: new
    // DESC: Starts with no job, image authority or retained prompt.
    // ------------------=
    pub const fn new()->Self {Self{next_id:1,current:None}}
    // ------------------------=
    // FUNC: diagnostic_snapshot
    // DESC: Provides the internal BSP publisher an immutable receipt without exposing mutable job state or backend buffers.
    // ------------------=
    pub(crate) fn diagnostic_snapshot(&self)->Option<Snapshot> {self.current}
    // ------------------------=
    // FUNC: submit
    // DESC: Admits one exact UTF-8 request and publishes a job only after backend admission succeeds.
    // ------------------=
    pub fn submit(&mut self,request:Request<'_>,backend:&mut impl Backend,access:&impl Access)->Result<u64,Error> {
        if request.correlation==0 || request.actor.owner==[0;16] || request.actor.session==[0;16] || !access.allowed(request.actor) {return Err(Error::Denied);}
        if request.prompt.is_empty() || request.prompt.len()>PROMPT_BYTES || request.prompt.trim_ascii().is_empty()
            || core::str::from_utf8(request.prompt).is_err() || request.prompt.iter().any(|b|*b==0) {return Err(Error::InvalidPrompt);}
        if self.current.is_some_and(|job|job.phase.active()) {return Err(Error::Busy);}
        let id=self.next_id;self.next_id=self.next_id.checked_add(1).ok_or(Error::Unavailable)?;
        backend.start(EngineRequest{id,prompt:request.prompt,seed:request.seed,width:request.width,height:request.height,deadline_ns:request.deadline_ns})?;
        self.current=Some(Snapshot{id,correlation:request.correlation,actor:request.actor,origin:request.origin,
            format:request.format,phase:Phase::Queued,step:0,total_steps:4,peak_bytes:0,width:request.width,height:request.height,artifact:None,error:None});
        Ok(id)
    }
    // ------------------------=
    // FUNC: status
    // DESC: Returns progress or a committed result only to the still-authorized owning session.
    // ------------------=
    pub fn status(&self,actor:Actor,access:&impl Access)->Result<Snapshot,Error> {
        if !access.allowed(actor){return Err(Error::Denied);}
        self.current.filter(|job|job.actor==actor).ok_or(Error::NotFound)
    }
    // ------------------------=
    // FUNC: cancel
    // DESC: Pins cancellation to the exact owned job and waits for worker acknowledgement before reuse.
    // ------------------=
    pub fn cancel(&mut self,actor:Actor,id:u64,backend:&mut impl Backend,access:&impl Access)->Result<bool,Error> {
        if !access.allowed(actor){return Err(Error::Denied);}
        let job=self.current.as_mut().filter(|job|job.actor==actor&&job.id==id).ok_or(Error::NotFound)?;
        if !job.phase.active(){return Ok(false);}
        job.phase=Phase::Cancelling;backend.cancel(id);Ok(true)
    }
    // ------------------------=
    // FUNC: poll
    // DESC: Enforces authorization through completion, cancels stale jobs, and saves only acknowledged uncancelled output.
    // ------------------=
    pub fn poll(&mut self,backend:&mut impl Backend,store:&mut impl Store,access:&impl Access)->bool {
        let Some(mut job)=self.current else{return false;};
        if !job.phase.active(){return false;}
        let previous=job;
        if !access.allowed(job.actor) && job.phase!=Phase::Cancelling {
            job.phase=Phase::Cancelling;job.error=Some(Error::Denied);backend.cancel(job.id);
        }
        let state=backend.poll();
        if state.id!=job.id {self.current=Some(job);return previous!=job;}
        job.peak_bytes=job.peak_bytes.max(state.peak_bytes);
        if job.phase==Phase::Cancelling {
            if matches!(state.phase,EnginePhase::Ready|EnginePhase::Cancelled|EnginePhase::Failed) {
                backend.release(job.id);job.phase=Phase::Cancelled;
            }
        } else if job.phase==Phase::Saving && state.phase==EnginePhase::Ready {
            let result=backend.output(job.id,|image|{
                let bytes=(image.width as usize).checked_mul(image.height as usize).and_then(|n|n.checked_mul(3));
                if image.width==0||image.height==0||image.width>1024||image.height>1024
                    ||image.width!=job.width||image.height!=job.height||bytes!=Some(image.bytes.len()) {
                    Err(Error::InvalidOutput)
                } else {store.save(job,image)}
            }).unwrap_or(Err(Error::InvalidOutput));
            backend.release(job.id);
            match result {Ok(artifact)=>{job.artifact=Some(artifact);job.phase=Phase::Complete;},
                Err(error)=>{job.error=Some(error);job.phase=Phase::Failed;}}
        } else {
            job.step=state.step.min(state.total_steps);job.total_steps=state.total_steps;
            job.phase=match state.phase {
                EnginePhase::Queued=>Phase::Queued,EnginePhase::Loading=>Phase::Loading,
                EnginePhase::Encoding=>Phase::Encoding,EnginePhase::Denoising=>Phase::Denoising,
                EnginePhase::Decoding=>Phase::Decoding,EnginePhase::Ready=>Phase::Saving,
                EnginePhase::Cancelled=>{backend.release(job.id);Phase::Cancelled},
                EnginePhase::Failed=>{job.error=Some(state.error.unwrap_or(Error::Engine));backend.release(job.id);Phase::Failed},
            };
        }
        self.current=Some(job);previous!=job
    }
}

// ------------------------=
// FUNC: encode_bmp
// DESC: Encodes exact RGB into a bounded bottom-up 24-bit bitmap accepted by the existing native image preview.
// ------------------=
pub fn encode_bmp(image:Image<'_>,out:&mut[u8])->Result<usize,Error> {
    if image.width==0||image.height==0||image.width>1024||image.height>1024{return Err(Error::InvalidOutput);}
    let row=image.width as usize*3;let stride=(row+3)&!3;let length=54+stride*image.height as usize;
    if image.bytes.len()!=row*image.height as usize||length>out.len(){return Err(Error::InvalidOutput);}
    out[..length].fill(0);out[..2].copy_from_slice(b"BM");out[2..6].copy_from_slice(&(length as u32).to_le_bytes());
    out[10..14].copy_from_slice(&54u32.to_le_bytes());out[14..18].copy_from_slice(&40u32.to_le_bytes());
    out[18..22].copy_from_slice(&image.width.to_le_bytes());out[22..26].copy_from_slice(&image.height.to_le_bytes());
    out[26..28].copy_from_slice(&1u16.to_le_bytes());out[28..30].copy_from_slice(&24u16.to_le_bytes());
    out[34..38].copy_from_slice(&((length-54) as u32).to_le_bytes());
    for y in 0..image.height as usize {for x in 0..image.width as usize {
        let from=(y*image.width as usize+x)*3;let to=54+(image.height as usize-1-y)*stride+x*3;
        out[to..to+3].copy_from_slice(&[image.bytes[from+2],image.bytes[from+1],image.bytes[from]]);
    }}
    Ok(length)
}

#[cfg(target_os="none")]
#[path="image_service_native.rs"]
mod native;
#[cfg(target_os="none")]
pub use native::{submit,status,cancel,poll};
#[cfg(target_os="none")]
pub(crate) use native::save_rgb;

// ------------------------=
// FUNC: submit
// DESC: Keeps host-only UI harnesses explicit about the absence of a configured native image service.
// ------------------=
#[cfg(not(target_os="none"))]
pub fn submit(_:Request<'_>)->Result<u64,Error> {Err(Error::Unavailable)}
// ------------------------=
// FUNC: status
// DESC: Exposes no fabricated native job to a host-only UI adapter.
// ------------------=
#[cfg(not(target_os="none"))]
pub fn status(_:Actor)->Result<Snapshot,Error> {Err(Error::NotFound)}
// ------------------------=
// FUNC: cancel
// DESC: Reports the absence of an owned native worker in a host-only UI adapter.
// ------------------=
#[cfg(not(target_os="none"))]
pub fn cancel(_:Actor,_:u64)->Result<bool,Error> {Err(Error::NotFound)}
// ------------------------=
// FUNC: poll
// DESC: Leaves the native lifecycle inactive in a host-only adapter.
// ------------------=
#[cfg(not(target_os="none"))]
pub fn poll()->bool {false}
