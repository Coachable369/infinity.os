//! Login-only handoff from completed private PCM to recognition with hardware off.
const CLOSE_NS:u64=2_000_000_000;
pub trait Backend {
 // ------------------------=
 // FUNC: stop_capture
 // DESC: Confirms physical input has stopped; contention must return false without discarding ownership.
 // ------------------=
 fn stop_capture(&mut self)->bool;
 // ------------------------=
 // FUNC: grant
 // DESC: Grants a distinct private recognition capability bounded by the existing phase deadline.
 // ------------------=
 fn grant(&mut self,deadline_ns:u64)->Option<u64>;
 // ------------------------=
 // FUNC: retire
 // DESC: Retires only the capability minted for this immutable recording.
 // ------------------=
 fn retire(&mut self,cap:u64);
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Status {Waiting,Ready(u64),Expired,Unavailable}
pub struct Handoff {started:u64,close_until:u64,deadline:u64,stopped:bool,cap:u64}
impl Handoff {
 // ------------------------=
 // FUNC: new
 // DESC: Creates an inactive handoff without capture or recognition authority.
 // ------------------=
 pub const fn new()->Self{Self{started:0,close_until:0,deadline:0,stopped:false,cap:0}}
 // ------------------------=
 // FUNC: begin
 // DESC: Starts one bounded close after the caller validates a complete fresh recording and its active login attempt.
 // ------------------=
 pub fn begin(&mut self,now:u64,deadline:u64)->bool{
  if self.deadline!=0||now>=deadline{return false;}
  self.started=now;self.deadline=deadline;self.close_until=deadline.min(now.saturating_add(CLOSE_NS));true
 }
 // ------------------------=
 // FUNC: poll
 // DESC: Defers admission while capture remains live and grants recognition exactly once after confirmed physical stop.
 // ------------------=
 pub fn poll(&mut self,now:u64,backend:&mut impl Backend)->Status{
  if now<self.started||now>=self.deadline{return Status::Expired;}
  if !self.stopped{
   if now>=self.close_until{return Status::Expired;}
   if !backend.stop_capture(){return Status::Waiting;}
   self.stopped=true;
  }
  if self.cap==0{
   let Some(cap)=backend.grant(self.deadline).filter(|cap|*cap!=0)else{return Status::Unavailable;};
   self.cap=cap;
  }
  Status::Ready(self.cap)
 }
 // ------------------------=
 // FUNC: capability
 // DESC: Exposes only this handoff's private recognition capability for typed ownership tests and cleanup.
 // ------------------=
 pub fn capability(&self)->Option<u64>{(self.cap!=0).then_some(self.cap)}
 // ------------------------=
 // FUNC: retire
 // DESC: Retires recognition authority exactly once on transcript delivery, failure or cancellation.
 // ------------------=
 pub fn retire(&mut self,backend:&mut impl Backend){
  if self.cap!=0{backend.retire(self.cap);}
  *self=Self::new();
 }
}

#[cfg(test)]
mod tests {
 use super::*;
 #[derive(Default)]
 struct Device{blocked:bool,recording:bool,stops:usize,grants:usize,retired:Vec<u64>,fail_grant:bool,deadline:u64}
 impl Backend for Device {
  // ------------------------=
  // FUNC: stop_capture
  // DESC: Models hardware-stop contention while retaining the live recording until an acknowledged close.
  // ------------------=
  fn stop_capture(&mut self)->bool{self.stops+=1;if self.blocked{return false;}self.recording=false;true}
  // ------------------------=
  // FUNC: grant
  // DESC: Asserts the physical ordering before supplying a synthetic private capability.
  // ------------------=
  fn grant(&mut self,deadline:u64)->Option<u64>{assert!(!self.recording);self.grants+=1;self.deadline=deadline;(!self.fail_grant).then_some(42)}
  // ------------------------=
  // FUNC: retire
  // DESC: Records exact capability cleanup without changing another recording.
  // ------------------=
  fn retire(&mut self,cap:u64){self.retired.push(cap);}
 }
 // ------------------------=
 // FUNC: physical_stop_precedes_single_capability_grant
 // DESC: Keeps a completed sample waiting through contention and avoids repeated hardware work or grants during recognition.
 // ------------------=
 #[test]
 fn physical_stop_precedes_single_capability_grant(){
  let(mut h,mut d)=(Handoff::new(),Device{blocked:true,recording:true,..Device::default()});
  assert!(h.begin(10,45_000_000_010));
  for now in [10,20,30]{assert_eq!(h.poll(now,&mut d),Status::Waiting);assert!(d.recording);assert_eq!(d.grants,0);}
  d.blocked=false;assert_eq!(h.poll(40,&mut d),Status::Ready(42));assert_eq!(d.stops,4);
  for now in [50,1_000_000_000,44_000_000_000]{assert_eq!(h.poll(now,&mut d),Status::Ready(42));}
  assert_eq!((d.stops,d.grants,d.deadline),(4,1,45_000_000_010));
  h.retire(&mut d);h.retire(&mut d);assert_eq!(d.retired,vec![42]);assert_eq!(h.capability(),None);
 }
 // ------------------------=
 // FUNC: blocked_stop_and_expired_phase_never_authorize_recognition
 // DESC: Enforces the shorter close budget, clock monotonicity and cleanup after a granted phase expires.
 // ------------------=
 #[test]
 fn blocked_stop_and_expired_phase_never_authorize_recognition(){
  let(mut h,mut d)=(Handoff::new(),Device{blocked:true,recording:true,..Device::default()});
  assert!(h.begin(10,45_000_000_010));assert!(!h.begin(11,90_000_000_000));
  assert_eq!(h.poll(9,&mut d),Status::Expired);
  assert_eq!(h.poll(2_000_000_010,&mut d),Status::Expired);assert_eq!(d.grants,0);
  h.retire(&mut d);assert!(d.retired.is_empty());d.blocked=false;
  assert!(h.begin(3_000_000_000,3_500_000_000));assert_eq!(h.poll(3_000_000_001,&mut d),Status::Ready(42));
  assert_eq!(h.poll(3_500_000_000,&mut d),Status::Expired);
  h.retire(&mut d);assert_eq!(d.retired,vec![42]);
 }
 // ------------------------=
 // FUNC: allocation_failure_and_cancel_leave_no_capability
 // DESC: Fails closed after stopped hardware when capability allocation fails, and cancels a pending close without grants.
 // ------------------=
 #[test]
 fn allocation_failure_and_cancel_leave_no_capability(){
  let(mut h,mut d)=(Handoff::new(),Device{recording:true,fail_grant:true,..Device::default()});
  assert!(h.begin(1,100));assert_eq!(h.poll(2,&mut d),Status::Unavailable);
  assert!(!d.recording);assert_eq!(h.capability(),None);h.retire(&mut d);assert!(d.retired.is_empty());
  d.recording=true;d.blocked=true;assert!(h.begin(3,100));assert_eq!(h.poll(4,&mut d),Status::Waiting);
  h.retire(&mut d);assert_eq!(h.capability(),None);assert_eq!(d.grants,1);
 }
}
