//! Content-free image admission output routing, pinned before asynchronous broker dispatch.
use crate::runtime::ai::image_service::Actor;
use crate::runtime::ai::image_service::Snapshot;

#[derive(Clone,Copy)]
pub(super) struct ChildDelivery {last:Option<Snapshot>}
impl ChildDelivery {
    // ------------------------=
    // FUNC: new
    // DESC: Starts without an image delivery receipt or authority.
    // ------------------=
    pub(super) const fn new()->Self {Self{last:None}}
    // ------------------------=
    // FUNC: synchronize
    // DESC: Revokes retained delivery identity across permission loss or a different authenticated session.
    // ------------------=
    pub(super) fn synchronize(&mut self,actor:Actor,allowed:bool) {
        if !allowed||self.last.is_some_and(|old|old.actor!=actor){self.last=None;}
    }
    // ------------------------=
    // FUNC: observe
    // DESC: Delivers each changed owned node snapshot once and rejects older results after a newer image has arrived.
    // ------------------=
    pub(super) fn observe(&mut self,actor:Actor,allowed:bool,job:Option<Snapshot>)->Option<Snapshot> {
        self.synchronize(actor,allowed);
        let job=job?;
        if !allowed||job.actor!=actor||job.origin!=crate::runtime::ai::image_service::Origin::Agent
            ||self.last.is_some_and(|old|old==job||old.id>job.id){return None;}
        self.last=Some(job);Some(job)
    }
}
#[derive(Clone,Copy)]
pub(super) struct Route {pub actor:Actor,pub correlation:u64,pub terminal:bool}
impl Route {
    // ------------------------=
    // FUNC: terminal
    // DESC: Restores an original terminal destination only for the exact authenticated image request.
    // ------------------=
    pub(super) fn terminal(self,actor:Actor,correlation:u64)->Option<bool> {
        (self.actor==actor&&self.correlation==correlation&&correlation!=0).then_some(self.terminal)
    }
}

/// One current, coalesced image announcement; never a backlog of obsolete phases.
pub(super) struct Speech {
    pub job:Option<Snapshot>,
    pending:Option<crate::runtime::ai::image_service::Phase>,
    since:u64,
    spoken:u16,
    pub output:Option<u64>,
}
impl Speech {
    // ------------------------=
    // FUNC: new
    // DESC: Creates an empty application narration lease without audio ownership.
    // ------------------=
    pub(super) const fn new()->Self {Self{job:None,pending:None,since:0,spoken:0,output:None}}
    // ------------------------=
    // FUNC: observe
    // DESC: Coalesces actual stage changes and retires speech belonging to a replaced or unauthorized image job.
    // ------------------=
    pub(super) fn observe(&mut self,job:Option<Snapshot>,allowed:bool,now:u64)->Option<(Actor,u64)> {
        let next=job;
        let replaced=match(self.job,next){(Some(old),Some(new))=>old.actor!=new.actor||old.id!=new.id,
            (None,None)=>false,_=>true};
        let retired=if replaced||!allowed {self.job.and_then(|old|self.output.map(|request|(old.actor,request)))}else{None};
        if replaced {*self=Self::new();}
        if !allowed {
            self.job=next;self.pending=None;self.output=None;
            if let Some(job)=next {self.spoken|=1<<job.phase as u8;}
            return retired;
        }
        if let Some(job)=next {
            if self.job.is_none_or(|old|old.phase!=job.phase) {
                self.pending=(self.spoken&(1<<job.phase as u8)==0).then_some(job.phase);
                self.since=now;
            }
        }
        self.job=next;retired
    }
    // ------------------------=
    // FUNC: next
    // DESC: Skips brief preparation stages while allowing terminal outcomes and sustained actual stages to speak once.
    // ------------------=
    pub(super) fn next(&self,now:u64)->Option<crate::runtime::ai::image_service::Phase> {
        let phase=self.pending?;
        (self.output.is_none()&&(!phase.active()||now.saturating_sub(self.since)>=2_000_000_000)).then_some(phase)
    }
    // ------------------------=
    // FUNC: submitted
    // DESC: Pins the accepted speech request and consumes its current phase without retry loops.
    // ------------------=
    pub(super) fn submitted(&mut self,request:u64) {
        if let Some(phase)=self.pending.take(){self.spoken|=1<<phase as u8;self.output=Some(request);}
    }
    // ------------------------=
    // FUNC: completed
    // DESC: Releases only the exact speech receipt or an externally replaced request, never cancelling another speaker.
    // ------------------=
    pub(super) fn completed(&mut self,current:Option<u64>,terminal:bool) {
        if self.output.is_some()&&(self.output!=current||terminal){self.output=None;}
    }
}

// ------------------------=
// FUNC: narration_snapshot
// DESC: Selects the newest owned widget or worker receipt, including durable agent completion after engine retirement.
// ------------------=
pub(super) fn narration_snapshot(actor:Actor,engine:Option<Snapshot>,child:Option<Snapshot>)->Option<Snapshot>{
    [engine,child].into_iter().flatten().filter(|job|job.actor==actor
        &&matches!(job.origin,crate::runtime::ai::image_service::Origin::Widget|crate::runtime::ai::image_service::Origin::Agent))
        .max_by_key(|job|(job.id,job.phase as u8))
}
