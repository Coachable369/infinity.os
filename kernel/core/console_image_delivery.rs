//! Content-free image admission output routing, pinned before asynchronous broker dispatch.
use crate::runtime::ai::image_service::Actor;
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
