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
