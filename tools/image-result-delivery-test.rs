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

#[test]
// ------------------------=
// FUNC: speech_coalesces_phases_and_respects_exact_ownership
// DESC: Exercises settled progress, terminal priority, no duplicates, conversation replacement, mute and session revocation through the production queue.
// ------------------=
fn speech_coalesces_phases_and_respects_exact_ownership() {
    let actor=Actor{owner:[1;16],session:[2;16]};
    let mut speech=delivery::Speech::new();
    assert_eq!(speech.observe(Some(snapshot(1,actor,Phase::Queued)),true,0),None);
    assert_eq!(speech.next(1_999_999_999),None);
    speech.observe(Some(snapshot(1,actor,Phase::Encoding)),true,1_000_000_000);
    speech.observe(Some(snapshot(1,actor,Phase::Denoising)),true,2_000_000_000);
    assert_eq!(speech.next(3_999_999_999),None);
    assert_eq!(speech.next(4_000_000_000),Some(Phase::Denoising));
    speech.submitted(17);
    assert_eq!(speech.next(10_000_000_000),None);
    speech.completed(Some(17),false);
    assert_eq!(speech.output,Some(17));
    speech.observe(Some(snapshot(1,actor,Phase::Decoding)),true,10_000_000_000);
    speech.observe(Some(snapshot(1,actor,Phase::Complete)),true,11_000_000_000);
    assert_eq!(speech.next(11_000_000_000),None);
    speech.completed(Some(18),false); // A foreground answer replaced our request.
    assert_eq!(speech.output,None);
    assert_eq!(speech.next(11_000_000_000),Some(Phase::Complete));
    speech.submitted(19);speech.completed(Some(19),true);
    speech.observe(Some(snapshot(1,actor,Phase::Complete)),true,20_000_000_000);
    assert_eq!(speech.next(20_000_000_000),None);
    speech.observe(Some(snapshot(2,actor,Phase::Denoising)),true,21_000_000_000);
    speech.submitted(20);
    assert_eq!(speech.observe(None,false,22_000_000_000),Some((actor,20)));
    assert_eq!(speech.job,None);assert_eq!(speech.next(u64::MAX),None);
    let other=Actor{owner:actor.owner,session:[3;16]};
    speech.observe(Some(snapshot(3,actor,Phase::Denoising)),true,30_000_000_000);speech.submitted(21);
    assert_eq!(speech.observe(Some(snapshot(3,other,Phase::Failed)),true,31_000_000_000),Some((actor,21)));
    assert_eq!(speech.next(31_000_000_000),Some(Phase::Failed));
    speech.submitted(22);
    assert_eq!(speech.observe(Some(snapshot(3,other,Phase::Failed)),false,32_000_000_000),Some((other,22)));
    speech.observe(Some(snapshot(3,other,Phase::Failed)),true,33_000_000_000);
    assert_eq!(speech.next(u64::MAX),None); // Unmuting must not replay an old result.

}

#[test]
// ------------------------=
// FUNC: worker_completion_survives_engine_retirement
// DESC: Announces retained worker completion once, never a foreign session or obsolete job.
// ------------------=
fn worker_completion_survives_engine_retirement(){
    let actor=Actor{owner:[1;16],session:[2;16]};
    let completed=snapshot(4,actor,Phase::Complete);
    let mut speech=delivery::Speech::new();
    let job=delivery::narration_snapshot(actor,None,Some(completed));assert_eq!(job,Some(completed));
    speech.observe(job,true,1);assert_eq!(speech.next(1),Some(Phase::Complete));
    speech.submitted(20);speech.completed(Some(20),true);speech.observe(job,true,2);assert_eq!(speech.next(2),None);
    let newer=Snapshot{origin:Origin::Widget,..snapshot(5,actor,Phase::Loading)};
    assert_eq!(delivery::narration_snapshot(actor,Some(newer),Some(completed)),Some(newer));
    assert_eq!(delivery::narration_snapshot(Actor{session:[9;16],..actor},None,Some(completed)),None);
}
