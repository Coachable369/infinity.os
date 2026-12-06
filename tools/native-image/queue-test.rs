//! Production Rust queue and authorization behavior; the C boundary is controlled, never claimed as inference.
#![allow(dead_code, unused_mut)]
#[path = "../../kernel/runtime/ai/image_generation/backend.rs"] mod backend;
#[path = "../../kernel/runtime/ai/image_service.rs"] mod service;
use std::sync::Mutex;
use std::cell::Cell;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Raw {id:u64,peak:u64,stage:u32,step:u32,error:u32,width:u32,height:u32}
#[derive(Default)]
struct Native {raw:Raw,prompt:Vec<u8>,deadline:u64,prepared:usize,executed:usize,polls:usize,
    cancelled:bool,retry:bool,expired:bool,events:Vec<u8>}
static NATIVE:Mutex<Native>=Mutex::new(Native{raw:Raw{id:0,peak:0,stage:0,step:0,error:0,width:0,height:0},
    prompt:Vec::new(),deadline:0,prepared:0,executed:0,polls:0,cancelled:false,retry:false,expired:false,events:Vec::new()});

// ------------------------=
// FUNC: infinity_image_configure
// DESC: Provides a link boundary only; these tests never claim boot-resource or native inference acceptance.
// ------------------=
#[no_mangle] pub extern "C" fn infinity_image_configure(_: *const u8,_:usize,_:*mut u8,_:usize,_:extern "C" fn()->u64)->i32 {0}
// ------------------------=
// FUNC: infinity_image_available
// DESC: Exposes the linked fixture boundary to the production Rust adapter.
// ------------------=
#[no_mangle] pub extern "C" fn infinity_image_available()->i32 {1}
// ------------------------=
// FUNC: infinity_image_prepare
// DESC: Captures the exact native arguments once and refuses replacement of an owned request.
// ------------------=
#[no_mangle] pub unsafe extern "C" fn infinity_image_prepare(id:u64,prompt:*const u8,len:usize,_:u64,width:u32,height:u32,deadline:u64)->i32 {
    let mut state=NATIVE.lock().unwrap();
    if state.raw.stage!=0{return 2;}
    state.raw=Raw{id,stage:1,width,height,..Raw::default()};
    state.prompt=unsafe{std::slice::from_raw_parts(prompt,len)}.to_vec();
    state.deadline=deadline;state.prepared+=1;state.cancelled=false;state.expired=false;state.retry=false;0
}
// ------------------------=
// FUNC: infinity_image_snapshot
// DESC: Supplies controlled atomic-equivalent progress without dispatching work.
// ------------------=
#[no_mangle] pub unsafe extern "C" fn infinity_image_snapshot(out:*mut Raw) {unsafe{*out=NATIVE.lock().unwrap().raw;}}
// ------------------------=
// FUNC: infinity_image_execute
// DESC: Records one worker entry without manufacturing pixels or successful inference.
// ------------------=
#[no_mangle] pub extern "C" fn infinity_image_execute() {
    let mut state=NATIVE.lock().unwrap();state.executed+=1;assert_eq!(state.raw.stage,1);state.raw.stage=2;
}
// ------------------------=
// FUNC: infinity_image_poll_queued
// DESC: Supplies explicit wait, retry and terminal boundaries while recording cancellation-before-admission ordering.
// ------------------=
#[no_mangle] pub extern "C" fn infinity_image_poll_queued(id:u64)->i32 {
    let mut state=NATIVE.lock().unwrap();state.polls+=1;state.events.push(2);assert_eq!(id,state.raw.id);
    if state.cancelled||state.expired {
        state.raw.stage=if state.cancelled{7}else{8};state.raw.error=if state.cancelled{0}else{7};
        state.prompt.fill(0);return 2;
    }
    if state.retry {state.retry=false;1}else{0}
}
// ------------------------=
// FUNC: infinity_image_cancel
// DESC: Records exact-id cancellation without acknowledging a worker-owned request prematurely.
// ------------------=
#[no_mangle] pub extern "C" fn infinity_image_cancel(id:u64)->i32 {
    let mut state=NATIVE.lock().unwrap();if id==0||id!=state.raw.id{return 0;}
    state.cancelled=true;state.events.push(1);1
}
// ------------------------=
// FUNC: infinity_image_release
// DESC: Allows only a matching terminal fixture to relinquish its request.
// ------------------=
#[no_mangle] pub extern "C" fn infinity_image_release(id:u64)->i32 {
    let mut state=NATIVE.lock().unwrap();if id==0||id!=state.raw.id||state.raw.stage<6{return 0;}
    state.raw=Raw::default();state.prompt.fill(0);1
}
// ------------------------=
// FUNC: infinity_image_rgb
// DESC: Forbids output because these queue tests do not execute the image model.
// ------------------=
#[no_mangle] pub extern "C" fn infinity_image_rgb(_:u64,_:*mut usize)->*const u8 {std::ptr::null()}
// ------------------------=
// FUNC: request
// DESC: Produces a valid request with a fixed absolute deadline independent of retries.
// ------------------=
fn request(id:u64,prompt:&[u8])->backend::Request<'_> {
    backend::Request{id,prompt,seed:42,width:256,height:256,deadline_ns:9_000_000_000}
}
// ------------------------=
// FUNC: reset
// DESC: Resets fixture observations only after production retirement has returned to idle.
// ------------------=
fn reset() {let mut state=NATIVE.lock().unwrap();assert_eq!(state.raw.stage,0);*state=Native::default();}
// ------------------------=
// FUNC: transient_worker_and_delayed_entry
// DESC: Proves retained bytes, one prepare, bounded retry decisions and no duplicate lease before a delayed worker starts.
// ------------------=
fn transient_worker_and_delayed_entry() {
    reset();let mut prompt=b"blue mountain image".to_vec();let original=prompt.clone();let attempts=Cell::new(0);
    backend::start(request(1,&prompt),|_|{attempts.set(attempts.get()+1);false}).unwrap();prompt.fill(b'x');
    assert_eq!(backend::poll().stage,backend::Stage::Queued);assert_eq!(NATIVE.lock().unwrap().polls,0);
    for _ in 0..4 {assert_eq!(backend::poll_admission(|_|panic!("retry not due")).stage,backend::Stage::Queued);}
    assert_eq!(backend::start(request(2,b"replacement"),|_|panic!("intrinsic busy must not spawn")),Err(backend::Error::Busy));
    NATIVE.lock().unwrap().retry=true;
    backend::poll_admission(|_|{attempts.set(attempts.get()+1);false});
    NATIVE.lock().unwrap().retry=true;let mut entry=None;
    backend::poll_admission(|worker|{entry=Some(worker);attempts.set(attempts.get()+1);true});
    let queued_polls=NATIVE.lock().unwrap().polls;
    for _ in 0..3 {backend::poll_admission(|_|panic!("accepted mailbox must not be duplicated"));}
    {let state=NATIVE.lock().unwrap();assert_eq!(state.prompt,original);assert_eq!(state.prepared,1);
        assert_eq!(state.deadline,9_000_000_000);assert_eq!(state.polls,queued_polls);assert_eq!(state.executed,0);}
    assert!(backend::cancel(1));assert_eq!(backend::poll_admission(|_|panic!("leased cancellation is worker-owned")).stage,backend::Stage::Queued);
    assert!(!backend::release(1));assert_eq!(NATIVE.lock().unwrap().polls,queued_polls);
    unsafe{entry.unwrap()();}assert_eq!(NATIVE.lock().unwrap().executed,1);
    NATIVE.lock().unwrap().raw.stage=7;assert!(backend::release(1));assert_eq!(attempts.get(),3);
}
// ------------------------=
// FUNC: queued_terminal_and_reuse
// DESC: Proves unleased cancellation and absolute expiry avoid dispatch and permit exact-id terminal reuse.
// ------------------=
fn queued_terminal_and_reuse() {
    for expired in [false,true] {
        reset();backend::start(request(10,b"private prompt"),|_|false).unwrap();
        assert!(!backend::cancel(11));assert!(!backend::release(11));
        if expired {NATIVE.lock().unwrap().expired=true;} else {assert!(backend::cancel(10));}
        let value=backend::poll_admission(|_|panic!("terminal queued request must not launch"));
        assert_eq!(value.stage,if expired{backend::Stage::Failed}else{backend::Stage::Cancelled});
        assert_eq!(value.error,if expired{Some(backend::Error::Deadline)}else{None});
        {let state=NATIVE.lock().unwrap();assert_eq!(state.executed,0);assert!(state.prompt.iter().all(|b|*b==0));}
        assert!(backend::release(10));backend::start(request(11,b"new owner request"),|_|false).unwrap();
        assert!(backend::cancel(11));backend::poll_admission(|_|panic!("cancelled reuse must not launch"));assert!(backend::release(11));
    }
}

struct Access(Cell<bool>);
impl service::Access for Access {
    // ------------------------=
    // FUNC: allowed
    // DESC: Supplies live revocation to the production service manager.
    // ------------------=
    fn allowed(&self,_:service::Actor)->bool {self.0.get()}
}
struct Bridge {attempts:usize}
impl service::Backend for Bridge {
    // ------------------------=
    // FUNC: start
    // DESC: Uses production native preparation with an unavailable dedicated worker.
    // ------------------=
    fn start(&mut self,value:service::EngineRequest<'_>)->Result<(),service::Error> {
        backend::start(backend::Request{id:value.id,prompt:value.prompt,seed:value.seed,width:value.width,height:value.height,deadline_ns:value.deadline_ns},
            |_|{self.attempts+=1;false}).map_err(|_|service::Error::Busy)
    }
    // ------------------------=
    // FUNC: poll
    // DESC: Uses the same post-authorization native retry hook as the installed adapter.
    // ------------------=
    fn poll(&mut self)->service::EngineSnapshot {
        let state=backend::poll_admission(|_|{self.attempts+=1;true});
        service::EngineSnapshot{id:state.id,phase:match state.stage{backend::Stage::Cancelled=>service::EnginePhase::Cancelled,
            backend::Stage::Queued=>service::EnginePhase::Queued,_=>panic!("unexpected phase")},step:0,total_steps:4,peak_bytes:0,error:None}
    }
    // ------------------------=
    // FUNC: cancel
    // DESC: Passes production service revocation to exact native cancellation.
    // ------------------=
    fn cancel(&mut self,id:u64){assert!(backend::cancel(id));}
    // ------------------------=
    // FUNC: output
    // DESC: Rejects output access because a revoked queued job has no pixels.
    // ------------------=
    fn output<R>(&mut self,_:u64,_:impl FnOnce(service::Image<'_>)->R)->Option<R>{panic!("revoked queue has no output")}
    // ------------------------=
    // FUNC: release
    // DESC: Requires successful native retirement before service completion.
    // ------------------=
    fn release(&mut self,id:u64){assert!(backend::release(id));}
}
struct Store;
impl service::Store for Store {
    // ------------------------=
    // FUNC: save
    // DESC: Forbids any durable write from a revoked queued request.
    // ------------------=
    fn save(&mut self,_:service::Snapshot,_:service::Image<'_>)->Result<service::Artifact,service::Error>{panic!("revoked queue cannot save")}
}
// ------------------------=
// FUNC: revoked_session_precedes_retry
// DESC: Exercises real Manager ordering so revoked queued work is cancelled before newly available worker admission.
// ------------------=
fn revoked_session_precedes_retry() {
    reset();let actor=service::Actor{owner:[1;16],session:[2;16]};let access=Access(Cell::new(true));
    let mut manager=service::Manager::new();let mut bridge=Bridge{attempts:0};
    manager.submit(service::Request{format:service::Format::Png,actor,origin:service::Origin::Console,correlation:8,prompt:b"private mountain",seed:42,
        width:256,height:256,deadline_ns:9_000_000_000},&mut bridge,&access).unwrap();
    NATIVE.lock().unwrap().retry=true;access.0.set(false);
    assert!(manager.poll(&mut bridge,&mut Store,&access));assert_eq!(bridge.attempts,1);
    let state=manager.diagnostic_snapshot().unwrap();assert_eq!(state.phase,service::Phase::Cancelled);assert_eq!(state.error,Some(service::Error::Denied));
    let native=NATIVE.lock().unwrap();assert_eq!(native.events,vec![1,2]);assert_eq!(native.executed,0);assert_eq!(native.raw.stage,0);
}
// ------------------------=
// FUNC: main
// DESC: Runs production queue scheduling and authority contracts without model inference or host-service substitution.
// ------------------=
fn main() {transient_worker_and_delayed_entry();queued_terminal_and_reuse();revoked_session_precedes_retry();println!("Image pending queue: PASS");}
