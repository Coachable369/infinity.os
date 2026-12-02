//! Login-only admission to the unchanged shared recognition engine.
pub const PREPARATION_NS: u64 = 90_000_000_000;
const RETRY_NS: u64 = 1_000_000_000;

pub trait Backend {
    // ------------------------=
    // FUNC: service
    // DESC: Advances existing worker admission and capability expiry without taking another caller's transcript.
    // ------------------=
    fn service(&mut self);
    // ------------------------=
    // FUNC: busy
    // DESC: Protects queued, running and unconsumed recognition owned by any caller.
    // ------------------=
    fn busy(&self) -> bool;
    // ------------------------=
    // FUNC: prepared
    // DESC: Reports completed native model preparation.
    // ------------------=
    fn prepared(&self) -> bool;
    // ------------------------=
    // FUNC: failed
    // DESC: Reports the shared engine's latched fault without clearing it.
    // ------------------=
    fn failed(&self) -> bool;
    // ------------------------=
    // FUNC: prepare
    // DESC: Requests existing asynchronous preparation without running inference inline.
    // ------------------=
    fn prepare(&mut self) -> bool;
    // ------------------------=
    // FUNC: recover
    // DESC: Requests the existing bounded recovery API only when recognition has drained.
    // ------------------=
    fn recover(&mut self) -> bool;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status { Waiting, Ready, Expired }

pub struct Gate { started: u64, deadline: u64, retry_at: u64 }
impl Gate {
    // ------------------------=
    // FUNC: new
    // DESC: Creates an inactive gate with no engine or microphone authority.
    // ------------------=
    pub const fn new() -> Self { Self { started: 0, deadline: 0, retry_at: 0 } }
    // ------------------------=
    // FUNC: begin
    // DESC: Binds preparation or submission waiting to an existing absolute phase deadline.
    // ------------------=
    pub fn begin(&mut self, now: u64, deadline: u64) {
        self.started = now; self.deadline = deadline; self.retry_at = now;
    }
    // ------------------------=
    // FUNC: poll
    // DESC: Preserves foreign work and rate-limits asynchronous preparation/recovery without restarting the deadline.
    // ------------------=
    pub fn poll(&mut self, now: u64, backend: &mut impl Backend) -> Status {
        if now < self.started || now >= self.deadline { return Status::Expired; }
        backend.service();
        if backend.busy() { return Status::Waiting; }
        if backend.prepared() { return Status::Ready; }
        if now >= self.retry_at {
            self.retry_at = now.saturating_add(RETRY_NS);
            if backend.failed() { let _ = backend.recover(); }
            else if backend.prepare() { return Status::Ready; }
        }
        Status::Waiting
    }
}

// ------------------------=
// FUNC: phase_deadline
// DESC: Caps a phase by the remaining ordered biometric proof lifetime without extending either budget.
// ------------------=
pub fn phase_deadline(now: u64, remaining_ms: Option<u64>, phase_ns: u64) -> Option<u64> {
    let remaining = remaining_ms?.checked_mul(1_000_000)?;
    (remaining > 0).then(|| now.saturating_add(remaining.min(phase_ns)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Default)]
    struct Engine { busy: bool, ready: bool, failed: bool, preparations: usize, recoveries: usize, services: usize, expired: bool }
    impl Backend for Engine {
        // ------------------------=
        // FUNC: service
        // DESC: Models the provider releasing only work whose existing authority has expired.
        // ------------------=
        fn service(&mut self) { self.services += 1; if self.expired { self.busy=false; } }
        // ------------------------=
        // FUNC: busy
        // DESC: Models ownership of queued, running or undelivered recognition.
        // ------------------=
        fn busy(&self) -> bool { self.busy }
        // ------------------------=
        // FUNC: prepared
        // DESC: Models asynchronous warmup completion.
        // ------------------=
        fn prepared(&self) -> bool { self.ready }
        // ------------------------=
        // FUNC: failed
        // DESC: Models a fatal native fault that persists until recovery completes.
        // ------------------=
        fn failed(&self) -> bool { self.failed }
        // ------------------------=
        // FUNC: prepare
        // DESC: Records preparation without completing it synchronously.
        // ------------------=
        fn prepare(&mut self) -> bool { self.preparations += 1; false }
        // ------------------------=
        // FUNC: recover
        // DESC: Models a temporarily refused recovery without modifying foreign work.
        // ------------------=
        fn recover(&mut self) -> bool { self.recoveries += 1; false }
    }
    // ------------------------=
    // FUNC: failed_engine_drains_recovers_and_prepares_before_capture
    // DESC: Requires fault recovery and completed warmup while preserving an occupied recognizer.
    // ------------------=
    #[test]
    fn failed_engine_drains_recovers_and_prepares_before_capture() {
        let mut gate=Gate::new();gate.begin(10,PREPARATION_NS+10);
        let mut engine=Engine{busy:true,failed:true,..Engine::default()};
        for now in [10,1_000_000_010,2_000_000_010] { assert_eq!(gate.poll(now,&mut engine),Status::Waiting); }
        assert_eq!((engine.recoveries,engine.preparations),(0,0));
        engine.busy=false;
        assert_eq!(gate.poll(2_000_000_011,&mut engine),Status::Waiting);
        assert_eq!(engine.recoveries,1);
        for now in 2_000_000_012..2_000_000_100 { assert_eq!(gate.poll(now,&mut engine),Status::Waiting); }
        assert_eq!(engine.recoveries,1);
        engine.failed=false;
        assert_eq!(gate.poll(3_000_000_011,&mut engine),Status::Waiting);
        assert_eq!(engine.preparations,1);
        engine.ready=true;
        assert_eq!(gate.poll(3_000_000_012,&mut engine),Status::Ready);
    }
    // ------------------------=
    // FUNC: busy_ready_buffer_and_refused_recovery_remain_bounded
    // DESC: Keeps foreign transcripts untouched and expires persistent contention without microphone reopen loops.
    // ------------------=
    #[test]
    fn busy_ready_buffer_and_refused_recovery_remain_bounded() {
        for busy in [false,true] {
            let mut gate=Gate::new();gate.begin(10,PREPARATION_NS+10);
            let mut engine=Engine{busy,ready:busy,failed:!busy,..Engine::default()};
            for second in 0..90 { assert_eq!(gate.poll(10+second*RETRY_NS,&mut engine),Status::Waiting); }
            assert_eq!(gate.poll(PREPARATION_NS+10,&mut engine),Status::Expired);
            assert_eq!(engine.preparations,0);assert_eq!(engine.recoveries,if busy{0}else{90});
            assert_eq!(gate.poll(9,&mut engine),Status::Expired);
        }
    }
    // ------------------------=
    // FUNC: ready_engine_and_delayed_admission_keep_phase_deadline
    // DESC: Preserves the same sample's deadline across transient contention and never infers readiness from an idle engine alone.
    // ------------------=
    #[test]
    fn ready_engine_and_delayed_admission_keep_phase_deadline() {
        let mut gate=Gate::new();gate.begin(1,46_000_000_001);
        let mut engine=Engine{ready:true,..Engine::default()};
        assert_eq!(gate.poll(1,&mut engine),Status::Ready);
        engine.busy=true;assert_eq!(gate.poll(20_000_000_001,&mut engine),Status::Waiting);
        engine.busy=false;assert_eq!(gate.poll(40_000_000_001,&mut engine),Status::Ready);
        assert_eq!(gate.poll(46_000_000_001,&mut engine),Status::Expired);
        assert_eq!((engine.preparations,engine.recoveries),(0,0));
        assert_eq!(phase_deadline(20_000_000_000,Some(70_000),45_000_000_000),Some(65_000_000_000));
        assert_eq!(phase_deadline(65_000_000_000,Some(25_000),60_000_000_000),Some(90_000_000_000));
        assert_eq!(phase_deadline(90_000_000_000,None,60_000_000_000),None);
        assert_eq!(phase_deadline(90_000_000_000,Some(0),60_000_000_000),None);
    }
    // ------------------------=
    // FUNC: foreign_work_progresses_under_its_existing_authority
    // DESC: Services queued or undelivered work without stealing it and admits login only after the provider releases expired authority.
    // ------------------=
    #[test]
    fn foreign_work_progresses_under_its_existing_authority() {
        let mut gate=Gate::new();gate.begin(1,PREPARATION_NS+1);
        let mut engine=Engine{busy:true,ready:true,..Engine::default()};
        for now in [1,2,3] { assert_eq!(gate.poll(now,&mut engine),Status::Waiting); }
        assert!(engine.busy);assert_eq!(engine.services,3);
        assert_eq!((engine.preparations,engine.recoveries),(0,0));
        engine.expired=true;
        assert_eq!(gate.poll(4,&mut engine),Status::Ready);
        assert_eq!(engine.services,4);
        assert_eq!((engine.preparations,engine.recoveries),(0,0));
    }
}
