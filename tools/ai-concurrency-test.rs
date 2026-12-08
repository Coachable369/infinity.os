//! Behavioral concurrent ingress checks; model inference and image pixels have separate acceptance.
use crate::runtime::ai::{AiRuntime,chat,kit::RequestOrigin,control::Command,image_service::Error};

// ------------------------=
// FUNC: contract
// DESC: Keeps a real admitted coding plan intact while independent image and desktop commands traverse their own brokers.
// ------------------=
pub fn contract() {
    crate::runtime::initialize(false);
    keyed_child_progress_contract();
    for origin in [RequestOrigin::DesktopChat,RequestOrigin::Voice] {
        let mut ai=Box::new(AiRuntime::new());ai.bind_chat_owner([61;16]);ai.load_hermes_memory([62;16],None);
        ai.chat.select_model_index(chat::CHAT_MODELS.iter().position(|model|model.id==chat::IMAGE_MODEL_ID).unwrap());
        assert_eq!(ai.acceptance_route_request(b"Generate an image of a cat riding a horse",origin).unwrap(),crate::runtime::ai::kit::RequestRoute::Control(Command::ImageGenerate));
        assert!(ai.take_image_request().is_none());
        assert_eq!(ai.pending_control_origin(),Some(origin));
        assert_eq!(ai.take_control([61;16],true),Some(Command::ImageGenerate));
        assert_eq!(ai.active_control_origin(),Some(origin));
        assert!(ai.take_image_request().is_some());ai.finish_control(Command::ImageGenerate,false);
        assert_eq!(ai.chat.generation_state,chat::GenerationState::Complete);
        for &byte in b"open file navigator" {assert!(ai.chat.push_input(byte));}
        assert!(ai.submit_voice_chat());assert_eq!(ai.take_control([61;16],true),Some(Command::FileNavigator));
        ai.finish_control(Command::FileNavigator,true);
        ai.cancel_chat();
    }
    for voice in [false,true] {
        let mut ai=Box::new(AiRuntime::new());let owner=[61;16];let session=[62;16];
        ai.bind_chat_owner(owner);ai.load_hermes_memory(session,None);
        for &byte in b"Create an image of a cat riding a horse" {assert!(ai.chat.push_input(byte));}
        assert!(ai.routes_to_child());
        assert!(if voice {ai.submit_voice_chat()}else{ai.submit_chat()});
        assert!(ai.take_image_request().is_none());
        let (_,action)=ai.poll_children(owner,session,true,1);let (slot,id,command)=action.unwrap();
        assert_eq!(command,Command::ImageGenerate);
        let ticket=ai.take_child_image(slot,id).unwrap();assert_eq!(ticket.surface,crate::runtime::ai::image_intent::Surface::Agent);
        ai.child_image_result(slot,id,Err(Error::Memory),2);
        assert!(!ai.children.visible()[0].unwrap().1);
        for &byte in b"open file navigator" {assert!(ai.chat.push_input(byte));}
        assert!(ai.submit_chat());assert_eq!(ai.take_control(owner,true),Some(Command::FileNavigator));
        ai.finish_control(Command::FileNavigator,true);
    }
    for selected in [4,5] {
        let mut ai=Box::new(AiRuntime::new());
        let owner=[61;16];let session=[62;16];
        ai.bind_chat_owner(owner);ai.load_hermes_memory(session,None);
        ai.chat.select_model_index(selected);
        assert_eq!(ai.chat.communication_model(),chat::HERMES_MODEL_ID);
        let crate::runtime::ai::kit::RequestRoute::Goal(id)=ai.acceptance_route_request(b"Create a calculator application",RequestOrigin::DesktopChat).unwrap() else {panic!("coding plan not admitted");};
        let goal=id; let state=ai.intelligence_plan(goal,owner).unwrap().state; assert!(ai.routes_to_child());
        let prompt=b"Create an image of a cat riding a horse";
        for &byte in prompt {assert!(ai.chat.push_input(byte));}
        assert!(ai.submit_chat());
        assert_eq!(ai.intelligence_plan(goal,owner).unwrap().state,state);
        let (slot,_)=ai.children.visible().into_iter().flatten().next().unwrap();
        ai.child_image_result(slot,1,Err(Error::Memory),0);
        assert!(ai.take_child_image(slot,1).is_none());
        assert!(ai.take_image_request().is_none());
        let (_,action)=ai.poll_children(owner,session,true,1);
        let (actual,id,command)=action.unwrap();assert_eq!(actual,slot);assert_eq!(command,Command::ImageGenerate);
        ai.child_image_result(slot,id,Err(Error::Memory),1);
        assert!(ai.take_child_image(slot,id+1).is_none());
        let ticket=ai.take_child_image(slot,id).unwrap();
        assert_eq!((ticket.owner,ticket.session),(owner,session));assert_eq!(&ticket.request[..ticket.length],prompt);
        assert!(ai.take_child_image(slot,id).is_none());
        ai.child_image_result(slot,id,Err(Error::ProcessorCapacity),2);
        assert!(!ai.children.visible()[0].unwrap().1);
        assert_eq!(ai.intelligence_plan(goal,owner).unwrap().state,state);
        for &byte in b"open file navigator" {assert!(ai.chat.push_input(byte));}
        assert!(ai.submit_chat());
        let (_,action)=ai.poll_children(owner,session,true,3);
        let (slot,id,command)=action.unwrap();assert_eq!(command,Command::FileNavigator);
        ai.child_action_result(slot,id,command,Some(true),4);
        assert_eq!(ai.intelligence_plan(goal,owner).unwrap().state,state);
        for &byte in prompt {assert!(ai.chat.push_input(byte));}
        assert!(ai.submit_chat());
        assert!(ai.poll_children(owner,[63;16],true,5).1.is_none());
        assert!(ai.children.visible().into_iter().flatten().all(|(_,active)|!active));
        assert_eq!(ai.intelligence_plan(goal,owner).unwrap().state,state);
        ai.cancel_chat();
    }
    image_progress_contract();
}

// ------------------------=
// FUNC: keyed_child_progress_contract
// DESC: Verifies stable keyed notices, bounded rollover and foreground isolation using message identity rather than rendered wording.
// ------------------=
fn keyed_child_progress_contract() {
    let mut chat=chat::ChatRuntime::new();chat.generation_state=chat::GenerationState::Running;
    chat.update_native_response(b"foreground fixture");
    let foreground=*chat.message(0).unwrap();
    for id in 1..=4 {
        assert!(chat.child_progress(id,b"first fixture"));
        assert!(!chat.child_progress(id,b"first fixture"));
    }
    assert_eq!(chat.message_count(),5);
    for id in 1..=4 {
        assert!(chat.child_progress(id,b"next fixture"));
        assert!(!chat.child_progress(id,b"next fixture"));
        assert_eq!((0..chat.message_count()).filter(|i|chat.message(*i).unwrap().child_progress_id()==Some(id)).count(),1);
    }
    assert_eq!(chat.message(chat.message_count()-1),Some(&foreground));
    assert_eq!(chat.generation_state,chat::GenerationState::Running);
    let count=chat.message_count();assert!(!chat.child_progress(0,b"invalid fixture"));assert_eq!(chat.message_count(),count);
    for _ in 0..6 {chat.agent_notice(b"unrelated fixture");}
    assert!(chat.child_progress(1,b"retained fixture"));
    assert_eq!(chat.message_count(),chat::CHAT_MESSAGE_CAPACITY);
    assert_eq!((0..chat.message_count()).filter(|i|chat.message(*i).unwrap().child_progress_id()==Some(1)).count(),1);
    assert_eq!(chat.message(chat.message_count()-1),Some(&foreground));
    chat.set_timeline_scroll_metrics(400);assert!(chat.scroll_timeline(-250));
    assert_eq!(chat.timeline_scroll_offset(),150);
    assert!(chat.child_progress(5,b"new keyed fixture"));assert_eq!(chat.timeline_scroll_offset(),400);
    assert!(chat.scroll_timeline(-200));assert_eq!(chat.timeline_scroll_offset(),200);
    assert!(chat.child_progress(5,b"updated keyed fixture"));assert_eq!(chat.timeline_scroll_offset(),200);
    assert!(!chat.child_progress(5,b"updated keyed fixture"));assert_eq!(chat.timeline_scroll_offset(),200);
}

// ------------------------=
// FUNC: image_progress_contract
// DESC: Exercises real child admission followed by typed worker stages, duplicate suppression, durable completion and session revocation.
// ------------------=
fn image_progress_contract() {
    use crate::runtime::ai::image_service::{Actor,Artifact,Format,Origin,Phase,Snapshot};
    let owner=[71;16];let session=[72;16];let actor=Actor{owner,session};
    let mut ai=Box::new(AiRuntime::new());ai.bind_chat_owner(owner);ai.load_hermes_memory(session,None);
    ai.chat.generation_state=chat::GenerationState::Running;
    ai.chat.update_native_response(b"retained foreground fixture");
    let foreground=*ai.chat.message(0).unwrap();let turn=ai.chat.turn_id();
    assert!(ai.chat.paste_input(b"Generate an image of a blue sphere"));assert!(ai.submit_chat());
    let count=ai.chat.message_count();assert_eq!(count,2);
    let (_,action)=ai.poll_children(owner,session,true,1);let (slot,id,command)=action.unwrap();
    assert_eq!(command,Command::ImageGenerate);
    let ticket=ai.take_child_image(slot,id).unwrap();ai.child_image_result(slot,id,Ok(41),2);
    let mut snapshot=Snapshot{id:41,correlation:ticket.correlation,actor,origin:Origin::Agent,phase:Phase::Queued,
        step:0,total_steps:4,peak_bytes:0,width:512,height:512,format:Format::Png,artifact:None,error:None};
    for invalid in [Snapshot{actor:Actor{owner:[73;16],session},..snapshot},
        Snapshot{actor:Actor{owner,session:[73;16]},..snapshot},Snapshot{id:42,..snapshot},
        Snapshot{correlation:ticket.correlation+1,..snapshot},Snapshot{origin:Origin::Widget,..snapshot}] {
        assert!(!ai.acceptance_child_image_snapshot(slot,id,invalid,3));
        assert!(ai.child_image_snapshot().is_none());
    }
    assert!(!ai.acceptance_child_image_snapshot(slot,id+1,snapshot,3));
    assert!(!ai.acceptance_child_image_snapshot(slot+1,id,snapshot,3));
    assert!(ai.chat.paste_input(b"unsubmitted fixture"));
    for (phase,step) in [(Phase::Queued,0),(Phase::Loading,0),(Phase::Encoding,0),
        (Phase::Denoising,1),(Phase::Denoising,2),(Phase::Denoising,3),(Phase::Denoising,4),
        (Phase::Decoding,4),(Phase::Saving,4)] {
        snapshot.phase=phase;snapshot.step=step;
        assert!(ai.acceptance_child_image_snapshot(slot,id,snapshot,4));
        for _ in 0..4 {assert!(!ai.acceptance_child_image_snapshot(slot,id,snapshot,4));}
        assert_eq!(ai.child_image_snapshot(),Some(snapshot));
        assert_eq!(ai.chat.message_count(),count);
        assert_eq!((0..count).filter(|i|ai.chat.message(*i).unwrap().child_progress_id()==Some(id)).count(),1);
        assert_eq!(ai.chat.message(count-1),Some(&foreground));
        assert_eq!(ai.chat.generation_state,chat::GenerationState::Running);
        assert_eq!(ai.chat.turn_id(),turn);assert_eq!(ai.chat.input(),b"unsubmitted fixture");
        if phase==Phase::Denoising && step==4 {
            assert!(!ai.acceptance_child_image_snapshot(slot,id,Snapshot{step:3,..snapshot},5));
            assert!(!ai.acceptance_child_image_snapshot(slot,id,Snapshot{phase:Phase::Loading,..snapshot},5));
        }
    }
    assert!(!ai.acceptance_child_image_snapshot(slot,id,Snapshot{phase:Phase::Complete,..snapshot},5));
    let name=b"/home/fixture/documents/image.png";let mut path=[0;96];path[..name.len()].copy_from_slice(name);
    let artifact=Artifact{path,path_len:name.len(),object:[74;16],version:3,width:512,height:512};
    snapshot.phase=Phase::Complete;snapshot.artifact=Some(artifact);
    assert!(ai.acceptance_child_image_snapshot(slot,id,snapshot,6));
    assert!(!ai.acceptance_child_image_snapshot(slot,id,snapshot,7));
    assert!(!ai.children.visible()[0].unwrap().1);
    assert_eq!(ai.child_image_snapshot(),Some(snapshot));assert_eq!(ai.chat.message_count(),count);
    ai.inspect_child(slot);ai.inspect_child(slot);assert_eq!(ai.chat.message_count(),count);
    ai.chat.clear_input();assert!(ai.chat.paste_input(b"Generate an image of a quiet lake"));assert!(ai.submit_chat());
    let (_,action)=ai.poll_children(owner,session,true,8);let (next_slot,next_id,command)=action.unwrap();
    assert_eq!(command,Command::ImageGenerate);assert_ne!(next_id,id);
    let next_ticket=ai.take_child_image(next_slot,next_id).unwrap();ai.child_image_result(next_slot,next_id,Ok(42),9);
    assert_eq!(ai.child_image_snapshot().unwrap().artifact,Some(artifact));
    let next=Snapshot{id:42,correlation:next_ticket.correlation,phase:Phase::Loading,step:0,artifact:None,..snapshot};
    assert!(ai.acceptance_child_image_snapshot(next_slot,next_id,next,10));
    assert_eq!(ai.child_image_snapshot(),Some(next));
    assert!(!ai.acceptance_child_image_snapshot(next_slot,next_id,snapshot,10));
    assert!(ai.acceptance_child_image_snapshot(next_slot,next_id,Snapshot{phase:Phase::Cancelling,..next},11));
    assert!(!ai.acceptance_child_image_snapshot(next_slot,next_id,Snapshot{phase:Phase::Complete,artifact:Some(artifact),..next},12));
    assert!(ai.acceptance_child_image_snapshot(next_slot,next_id,Snapshot{phase:Phase::Cancelled,..next},13));
    assert!(ai.child_image_snapshot().unwrap().artifact.is_none());
    assert_eq!(ai.child_image_snapshot().unwrap().phase,Phase::Cancelled);
    ai.load_hermes_memory([73;16],None);assert!(ai.child_image_snapshot().is_none());
    assert!(!ai.acceptance_child_image_snapshot(slot,id,snapshot,14));
}
