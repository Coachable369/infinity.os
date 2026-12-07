//! Behavioral tests of the production image job policy, BMP encoder and result UI geometry.
#![allow(dead_code)]
#[path="../kernel/runtime/ai/image_service.rs"] pub mod image_service;
#[path="../kernel/ui/geometry.rs"] pub mod geometry;
#[path="../kernel/ui/bitmap.rs"] pub mod bitmap;
#[path="../kernel/ui/preview_png.rs"] pub mod preview_png;
#[path="../kernel/ui/image_generation.rs"] pub mod image_generation;
mod runtime {pub mod ai {pub use crate::image_service;}}
use image_service::*;
use std::cell::Cell;
const ACTOR:Actor=Actor{owner:[1;16],session:[2;16]};
struct Permission {live:Cell<bool>}
impl Access for Permission {
    // ------------------------=
    // FUNC: allowed
    // DESC: Models live capability revocation while retaining full owner and session comparisons.
    // ------------------=
    fn allowed(&self,actor:Actor)->bool {self.live.get()&&actor==ACTOR}
}
struct Engine {state:EngineSnapshot,prompt:Vec<u8>,rgb:Vec<u8>,starts:usize,cancels:usize,releases:usize,refuse:bool}
impl Engine {
    // ------------------------=
    // FUNC: new
    // DESC: Supplies deterministic worker boundaries without pretending to perform image inference.
    // ------------------=
    fn new()->Self {Self{state:EngineSnapshot{id:0,phase:EnginePhase::Queued,step:0,total_steps:4,peak_bytes:0,error:None},
        prompt:Vec::new(),rgb:vec![42;256*256*3],starts:0,cancels:0,releases:0,refuse:false}}
}
impl Backend for Engine {
    // ------------------------=
    // FUNC: start
    // DESC: Copies the exact accepted prompt and records native admission only on success.
    // ------------------=
    fn start(&mut self,request:EngineRequest<'_>)->Result<(),Error> {
        if self.refuse{return Err(Error::ProcessorCapacity);}
        self.prompt=request.prompt.to_vec();self.state.id=request.id;self.state.phase=EnginePhase::Queued;self.starts+=1;Ok(())
    }
    // ------------------------=
    // FUNC: poll
    // DESC: Returns explicitly controlled worker progress for race and lifecycle assertions.
    // ------------------=
    fn poll(&mut self)->EngineSnapshot {self.state}
    // ------------------------=
    // FUNC: cancel
    // DESC: Records the cancellation request without prematurely acknowledging a running worker.
    // ------------------=
    fn cancel(&mut self,id:u64) {assert_eq!(id,self.state.id);self.cancels+=1;}
    // ------------------------=
    // FUNC: output
    // DESC: Exposes fixture RGB only at the same ready boundary as the native engine.
    // ------------------=
    fn output<R>(&mut self,id:u64,read:impl FnOnce(Image<'_>)->R)->Option<R> {
        (id==self.state.id&&self.state.phase==EnginePhase::Ready).then(||read(Image{width:256,height:256,bytes:&self.rgb}))
    }
    // ------------------------=
    // FUNC: release
    // DESC: Records terminal reclamation and scrubs the copied prompt.
    // ------------------=
    fn release(&mut self,id:u64) {assert_eq!(id,self.state.id);self.releases+=1;self.prompt.fill(0);}
}
struct Files {calls:usize,writes:Vec<Vec<u8>>,fail:bool}
impl Files {
    // ------------------------=
    // FUNC: new
    // DESC: Begins with no persisted image or implicit successful write.
    // ------------------=
    fn new()->Self {Self{calls:0,writes:Vec::new(),fail:false}}
}
impl Store for Files {
    // ------------------------=
    // FUNC: save
    // DESC: Models atomic publication and captures actual production-encoded bitmap bytes.
    // ------------------=
    fn save(&mut self,job:Snapshot,image:Image<'_>)->Result<Artifact,Error> {
        self.calls+=1;assert_eq!(job.actor,ACTOR);if self.fail{return Err(Error::Storage);}
        let (width,height)=(image.width,image.height);let mut bytes=vec![0;54+width as usize*height as usize*3];
        let n=encode_bmp(image,&mut bytes)?;bytes.truncate(n);self.writes.push(bytes);
        let name=b"/home/Test/documents/image-0000001.bmp";let mut path=[0;96];path[..name.len()].copy_from_slice(name);
        Ok(Artifact{path,path_len:name.len(),object:[9;16],version:1,width,height})
    }
}
// ------------------------=
// FUNC: request
// DESC: Constructs one explicitly owned request while keeping fixture size within actual engine bounds.
// ------------------=
fn request(prompt:&[u8])->Request<'_> {Request{format:Format::Bmp,actor:ACTOR,origin:Origin::Widget,correlation:88,prompt,seed:9,width:256,height:256,deadline_ns:1000}}
// ------------------------=
// FUNC: fixture
// DESC: Creates independent deterministic boundaries for each policy test.
// ------------------=
fn fixture()->(Manager,Engine,Files,Permission) {(Manager::new(),Engine::new(),Files::new(),Permission{live:Cell::new(true)})}
// ------------------------=
// FUNC: complete_only_after_atomic_publication
// DESC: Requires Ready→Saving→Complete, exact source bytes, real counters and an actual decodable BMP receipt.
// ------------------=
#[test] fn complete_only_after_atomic_publication() {
    let (mut manager,mut engine,mut files,permission)=fixture();let prompt="A blue lake — calm water".as_bytes();
    let id=manager.submit(request(prompt),&mut engine,&permission).unwrap();assert_eq!(engine.prompt,prompt);
    engine.state.phase=EnginePhase::Denoising;engine.state.step=2;engine.state.peak_bytes=123;
    assert!(manager.poll(&mut engine,&mut files,&permission));let job=manager.status(ACTOR,&permission).unwrap();
    assert_eq!((job.id,job.step,job.total_steps,job.peak_bytes),(id,2,4,123));
    engine.state.phase=EnginePhase::Ready;manager.poll(&mut engine,&mut files,&permission);
    assert_eq!(manager.status(ACTOR,&permission).unwrap().phase,Phase::Saving);assert_eq!(files.calls,0);
    manager.poll(&mut engine,&mut files,&permission);let job=manager.status(ACTOR,&permission).unwrap();
    assert_eq!(job.phase,Phase::Complete);assert_eq!(job.artifact.unwrap().object,[9;16]);assert_eq!(files.writes.len(),1);
    let image=bitmap::RuntimeBitmap::parse(&files.writes[0]).unwrap();assert_eq!((image.width(),image.height()),(256,256));
    assert_eq!(engine.releases,1);assert!(engine.prompt.iter().all(|byte|*byte==0));
    assert!(!manager.poll(&mut engine,&mut files,&permission));assert_eq!(files.writes.len(),1);
}
// ------------------------=
// FUNC: ownership_and_duplicate_admission
// DESC: Prevents foreign sessions from observing or cancelling jobs and rejects overlapping requests without replacing ownership.
// ------------------=
#[test] fn ownership_and_duplicate_admission() {
    let (mut manager,mut engine,_,permission)=fixture();let id=manager.submit(request(b"lake"),&mut engine,&permission).unwrap();
    let stranger=Actor{owner:[1;16],session:[3;16]};assert_eq!(manager.status(stranger,&permission),Err(Error::Denied));
    assert_eq!(manager.cancel(stranger,id,&mut engine,&permission),Err(Error::Denied));assert_eq!(engine.cancels,0);
    assert_eq!(manager.submit(request(b"replacement"),&mut engine,&permission),Err(Error::Busy));assert_eq!(engine.prompt,b"lake");
}
// ------------------------=
// FUNC: cancellation_discards_late_ready_output
// DESC: Retains worker memory until acknowledgement and never writes an image that completed after cancellation.
// ------------------=
#[test] fn cancellation_discards_late_ready_output() {
    let (mut manager,mut engine,mut files,permission)=fixture();let id=manager.submit(request(b"lake"),&mut engine,&permission).unwrap();
    assert_eq!(manager.cancel(ACTOR,id,&mut engine,&permission),Ok(true));
    manager.poll(&mut engine,&mut files,&permission);assert_eq!(engine.releases,0);
    assert_eq!(manager.status(ACTOR,&permission).unwrap().phase,Phase::Cancelling);
    assert_eq!(manager.submit(request(b"next"),&mut engine,&permission),Err(Error::Busy));
    engine.state.phase=EnginePhase::Ready;manager.poll(&mut engine,&mut files,&permission);
    assert_eq!(manager.status(ACTOR,&permission).unwrap().phase,Phase::Cancelled);assert_eq!(files.calls,0);assert_eq!(engine.releases,1);
    assert!(manager.submit(request(b"next"),&mut engine,&permission).unwrap()>id);
}
// ------------------------=
// FUNC: revoked_session_cannot_publish_ready_image
// DESC: Rechecks authority at the durable-save boundary and releases output without creating a file after revocation.
// ------------------=
#[test] fn revoked_session_cannot_publish_ready_image() {
    let (mut manager,mut engine,mut files,permission)=fixture();manager.submit(request(b"lake"),&mut engine,&permission).unwrap();
    engine.state.phase=EnginePhase::Ready;manager.poll(&mut engine,&mut files,&permission);permission.live.set(false);
    manager.poll(&mut engine,&mut files,&permission);assert_eq!(manager.status(ACTOR,&permission),Err(Error::Denied));
    assert_eq!((engine.cancels,engine.releases,files.calls),(1,1,0));permission.live.set(true);
    assert_eq!(manager.status(ACTOR,&permission).unwrap().phase,Phase::Cancelled);
}
// ------------------------=
// FUNC: storage_and_native_failures_never_report_complete
// DESC: Requires failed atomic writes and native errors to preserve no artifact while reclaiming terminal output once.
// ------------------=
#[test] fn storage_and_native_failures_never_report_complete() {
    for storage in [true,false] {
        let (mut manager,mut engine,mut files,permission)=fixture();manager.submit(request(b"lake"),&mut engine,&permission).unwrap();
        files.fail=storage;engine.state.phase=if storage{EnginePhase::Ready}else{EnginePhase::Failed};engine.state.error=Some(Error::Memory);
        manager.poll(&mut engine,&mut files,&permission);manager.poll(&mut engine,&mut files,&permission);
        let job=manager.status(ACTOR,&permission).unwrap();assert_eq!(job.phase,Phase::Failed);assert_eq!(job.artifact,None);
        assert_eq!(job.error,Some(if storage{Error::Storage}else{Error::Memory}));assert_eq!(files.writes.len(),0);assert_eq!(engine.releases,1);
    }
}
// ------------------------=
// FUNC: admission_and_malformed_output_are_bounded
// DESC: Rejects unsupported resource admission, oversized prompts and invalid RGB without truncation or publishing partial files.
// ------------------=
#[test] fn admission_and_malformed_output_are_bounded() {
    let (mut manager,mut engine,mut files,permission)=fixture();
    assert_eq!(manager.submit(request(&vec![b'x';4097]),&mut engine,&permission),Err(Error::InvalidPrompt));assert_eq!(engine.starts,0);
    engine.refuse=true;assert_eq!(manager.submit(request(b"lake"),&mut engine,&permission),Err(Error::ProcessorCapacity));
    assert_eq!(manager.status(ACTOR,&permission),Err(Error::NotFound));engine.refuse=false;
    manager.submit(request(b"lake"),&mut engine,&permission).unwrap();engine.rgb.pop();engine.state.phase=EnginePhase::Ready;
    manager.poll(&mut engine,&mut files,&permission);manager.poll(&mut engine,&mut files,&permission);
    assert_eq!(manager.status(ACTOR,&permission).unwrap().error,Some(Error::InvalidOutput));assert_eq!(files.calls,0);
}
// ------------------------=
// FUNC: bitmap_orientation_channels_and_padding
// DESC: Roundtrips known RGB through the actual BMP encoder and production preview decoder, including row padding.
// ------------------=
#[test] fn bitmap_orientation_channels_and_padding() {
    let rgb=[255,0,0, 0,255,0, 0,0,255, 255,255,255];let mut out=[0;70];
    let n=encode_bmp(Image{width:2,height:2,bytes:&rgb},&mut out).unwrap();assert_eq!(n,70);
    let bitmap=bitmap::RuntimeBitmap::parse(&out).unwrap();
    assert_eq!(bitmap.rgba(0,0),Some([255,0,0,255]));assert_eq!(bitmap.rgba(1,0),Some([0,255,0,255]));
    assert_eq!(bitmap.rgba(0,1),Some([0,0,255,255]));assert_eq!(bitmap.rgba(1,1),Some([255,255,255,255]));
    assert_eq!(&out[60..62],&[0,0]);assert_eq!(encode_bmp(Image{width:2,height:2,bytes:&rgb},&mut [0;69]),Err(Error::InvalidOutput));
}
// ------------------------=
// FUNC: result_actions_require_committed_image_and_fit_compact_viewports
// DESC: Uses actual UI geometry and typed job state to verify cancellation, opening and bounded button targets.
// ------------------=
#[test] fn result_actions_require_committed_image_and_fit_compact_viewports() {
    use image_generation::{View,Geometry,Action};use geometry::{Rect,Point};
    let (mut manager,mut engine,mut files,permission)=fixture();manager.submit(request(b"lake"),&mut engine,&permission).unwrap();
    let mut view=View{actor:ACTOR,job:Some(manager.status(ACTOR,&permission).unwrap()),error:None,visible:true};
    assert_eq!(view.primary(),Some(Action::Cancel));assert_eq!(view.artifact(),None);
    for (width,height,scale) in [(240,132,1),(360,300,1),(720,600,2)] {
        let viewport=Rect{x:25,y:30,width,height};let g=Geometry::new(viewport,scale);
        for rect in [g.card,g.title,g.message,g.primary,g.dismiss] {
            assert!(rect.x>=viewport.x&&rect.y>=viewport.y&&rect.right()<=viewport.right()&&rect.bottom()<=viewport.bottom());
        }
        assert_eq!(g.hit(view,Point{x:g.primary.x+1,y:g.primary.y+1}),Some(Action::Cancel));
        assert_eq!(g.hit(view,Point{x:g.dismiss.x+1,y:g.dismiss.y+1}),Some(Action::Dismiss));
    }
    engine.state.phase=EnginePhase::Ready;manager.poll(&mut engine,&mut files,&permission);manager.poll(&mut engine,&mut files,&permission);
    view.job=Some(manager.status(ACTOR,&permission).unwrap());assert_eq!(view.primary(),Some(Action::Open));assert!(view.artifact().is_some());
}
