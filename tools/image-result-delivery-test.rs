//! Behavioral receipts for node-to-widget image delivery; no rendered-copy oracle.
#[path="../kernel/runtime/ai/image_service.rs"] pub mod image_service;
mod runtime {pub mod ai {pub use crate::image_service;}}
#[path="../kernel/core/console_image_delivery.rs"] mod delivery;
use image_service::{Actor,Artifact,Origin,Phase,Snapshot,Format};
// ------------------------=
// FUNC: snapshot
// DESC: Builds explicit owned progress and durable-result fixtures without invoking inference.
// ------------------=
fn snapshot(id:u64,actor:Actor,phase:Phase)->Snapshot {
    Snapshot{id,actor,phase,origin:Origin::Agent,correlation:id+100,step:0,total_steps:4,peak_bytes:0,
        width:512,height:512,format:Format::Png,error:None,
        artifact:(phase==Phase::Complete).then_some(Artifact{path:[0;96],path_len:0,
            object:[3;16],version:1,width:512,height:512})}
}
#[test]
// ------------------------=
// FUNC: delivery_is_owned_once_and_keeps_exact_artifact
// DESC: Exercises changing phases, duplicate polls, queued newer work and stale completed receipts through production routing state.
// ------------------=
fn delivery_is_owned_once_and_keeps_exact_artifact() {
    let actor=Actor{owner:[1;16],session:[2;16]};let mut route=delivery::ChildDelivery::new();
    for phase in [Phase::Queued,Phase::Loading,Phase::Encoding,Phase::Denoising,Phase::Decoding,Phase::Saving,Phase::Complete] {
        let job=snapshot(1,actor,phase);
        assert_eq!(route.observe(actor,true,Some(job)),Some(job));
        for _ in 0..4 {assert_eq!(route.observe(actor,true,Some(job)),None);}
    }
    let next=snapshot(2,actor,Phase::Loading);
    assert_eq!(route.observe(actor,true,Some(next)),Some(next));
    assert_eq!(route.observe(actor,true,Some(snapshot(1,actor,Phase::Complete))),None);
    let completed=snapshot(2,actor,Phase::Complete);
    assert_eq!(route.observe(actor,true,Some(completed)).unwrap().artifact,completed.artifact);
}
#[test]
// ------------------------=
// FUNC: delivery_rejects_foreign_and_revoked_sessions
// DESC: Proves permissions, full sessions and agent origin gate results independently of human-readable status.
// ------------------=
fn delivery_rejects_foreign_and_revoked_sessions() {
    let actor=Actor{owner:[1;16],session:[2;16]};let mut route=delivery::ChildDelivery::new();
    let job=snapshot(1,actor,Phase::Complete);
    assert_eq!(route.observe(actor,false,Some(job)),None);
    let other=Actor{session:[4;16],..actor};
    assert_eq!(route.observe(other,true,Some(job)),None);
    let remote=Snapshot{origin:Origin::Remote,..job};
    assert_eq!(route.observe(actor,true,Some(remote)),None);
    assert_eq!(route.observe(actor,true,Some(job)),Some(job));
    route.synchronize(other,true);
    assert_eq!(route.observe(other,true,Some(job)),None);
    assert_eq!(route.observe(other,true,Some(snapshot(1,other,Phase::Complete))),Some(snapshot(1,other,Phase::Complete)));
}
