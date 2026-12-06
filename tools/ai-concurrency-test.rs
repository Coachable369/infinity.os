//! Behavioral concurrent ingress checks; model inference and image pixels have separate acceptance.
use crate::runtime::ai::{AiRuntime,chat,kit::RequestOrigin,control::Command,image_service::Error};

// ------------------------=
// FUNC: contract
// DESC: Keeps a real admitted coding plan intact while independent image and desktop commands traverse their own brokers.
// ------------------=
pub fn contract() {
    crate::runtime::initialize(false);
    for origin in [RequestOrigin::DesktopChat,RequestOrigin::Voice] {
        let mut ai=Box::new(AiRuntime::new());ai.bind_chat_owner([61;16]);ai.load_hermes_memory([62;16],None);
        ai.chat.select_model_index(5);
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
}
