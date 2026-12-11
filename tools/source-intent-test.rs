//! Semantic intent evidence through the production ingress, protocol and native execution broker.
use crate::{runtime, ui};
use runtime::ai::{AiRuntime, chat::GenerationState, control::Command,
    intelligence::CapabilityId, kit::{InferenceMode,RequestOrigin,RequestRoute},
    source_intent::{AdmittedUpdate,Context}};
use ui::app_assistant::editor_compile_intent::SourceLanguage;

// ------------------------=
// FUNC: context
// DESC: Supplies a trusted document identity independently of all model output and request wording.
// ------------------=
fn context(owner:u8)->Context {
    Context::new([owner;16],[0x51;16],[0x61;16],7,0x1234,SourceLanguage::Python,
        b"/home/default/documents/calculator.py").unwrap()
}

// ------------------------=
// FUNC: bind
// DESC: Uses actual owner and session binding before publishing the native source context.
// ------------------=
fn bind(ai:&mut AiRuntime,current:Context){
    ai.bind_chat_owner(current.owner);
    ai.load_hermes_memory(current.session,None);
    ai.set_source_context(Some(current));
}

// ------------------------=
// FUNC: routed
// DESC: Asserts semantic requests enter inference instead of a deterministic source-changing command.
// ------------------=
fn routed(ai:&mut AiRuntime,input:&[u8],origin:RequestOrigin){
    assert_eq!(ai.acceptance_route_request(input,origin),
        Ok(RequestRoute::Inference(InferenceMode::DesktopTools)));
    assert!(ai.take_source_update().is_none());
}

// ------------------------=
// FUNC: receipt
// DESC: Requires actual DevKit scheduling and authorized broker consumption before a single-use update receipt is available.
// ------------------=
fn receipt(ai:&mut AiRuntime,current:Context,input:&[u8])->AdmittedUpdate {
    assert!(ai.take_source_update().is_none());
    for _ in 0..4 {ai.poll_qwen();}
    assert!(ai.take_source_update().is_none());
    assert_eq!(ai.take_control(current.owner,true),Some(Command::SourceUpdateCurrent));
    let update=ai.take_source_update().unwrap();
    assert_eq!(update.context,current);
    assert_eq!(&update.request[..update.length],input);
    assert_eq!(Some(update.goal),ai.software_execution_id());
    let plan=ai.intelligence_plan(update.goal,current.owner).unwrap();
    assert_eq!(plan.goal.owner,current.owner);
    assert_eq!(plan.goal.objective.as_bytes(),input);
    assert!(plan.tasks.iter().flatten().any(|task|task.capability==CapabilityId::DevKit));
    assert!(plan.tasks.iter().flatten().any(|task|task.capability==CapabilityId::UiServices));
    assert!(!plan.tasks.iter().flatten().any(|task|task.capability==CapabilityId::ApplicationInteraction));
    assert!(ai.take_source_update().is_none());
    assert_eq!(ai.take_control(current.owner,true),None);
    update
}

// ------------------------=
// FUNC: delegated_calculator
// DESC: Checks both request origins bind creation to a DevKit goal and keep the child active until native execution terminates.
// ------------------=
fn delegated_calculator() {
    use runtime::ai::intelligence::{PlanState, software::Event};
    let prompt = b"create a small Python app calculator.";
    for spoken in [false, true] {
        let mut ai = Box::new(AiRuntime::new());
        let current = context(1);
        bind(&mut ai, current);
        assert!(ai.chat.paste_input(b"Infinity, in a new agent, create a small Python app calculator."));
        assert!(if spoken { ai.submit_voice_chat() } else { ai.submit_chat() });
        let (_, immediate) = ai.poll_children(current.owner, current.session, true, 0);
        assert!(immediate.is_none());
        for _ in 0..4 { ai.poll_qwen(); }
        let goal = ai.software_goal_for_request(prompt).unwrap();
        let command = ai.take_control(current.owner, true).unwrap();
        assert!(matches!(command, Command::Context(_)));
        ai.finish_control(command, true);
        ai.poll_qwen();
        assert_eq!(ai.children.visible()[0], Some((0, true)));
        if spoken {
            assert!(ai.record_software_event(goal, current.owner, Event::Failed { code: 7 }));
        } else {
            for event in [Event::SourceSaved { object: [3;16], revision: 1 },
                          Event::Compiled { artifact: [4;16] }, Event::Launched { context: 5 }] {
                assert!(ai.record_software_event(goal, current.owner, event));
            }
        }
        for _ in 0..8 { ai.poll_qwen(); }
        assert_eq!(ai.intelligence_plan(goal, current.owner).unwrap().state,
                   if spoken { PlanState::Failed } else { PlanState::Completed });
        assert_eq!(ai.children.visible()[0], Some((0, false)));
    }
}

// ------------------------=
// FUNC: contract
// DESC: Exercises exact protocol authority, original-request preservation, source-ticket lifetime, origin policy and broker denial without invoking inference.
// ------------------=
pub fn contract(){
    delegated_calculator();
    completed_app_followup(b"Update the application. Implement a UI.");
    completed_app_followup(b"Update the Calculator app. Add a simple user interface.");
    completed_app_followup(b"Update the calculator app. Add a simple user interface.");
    completed_app_followup(b"Update the Python Calculator app. Add a simple user interface.");
    grounded_source_targets();
    decision_record_termination();
    answer_retires_action_authority();
    source_record_termination();
    restore_without_source_ticket();
    let requests:&[&[u8]]=&[
        b"Could you give this calculator sine and cosine buttons?",
        b"The calculator needs sine and cosine buttons. Please add them.",
        b"Please extend the app I have open with basic trigonometry.",
        b"update the app. Add simple sign, cosine calculations.",
    ];
    for origin in [RequestOrigin::DesktopChat,RequestOrigin::Voice,RequestOrigin::Application(2)] {
        for request in requests {
            let mut ai=Box::new(AiRuntime::new());let current=context(1);bind(&mut ai,current);
            routed(&mut ai,request,origin);
            assert!(ai.acceptance_source_intent(b"OS_SOURCE:update_current",true));
            receipt(&mut ai,current,request);
            assert!(!ai.acceptance_source_intent(b"OS_SOURCE:update_current",true));
        }
    }
    let request=requests[0];
    {
        let mut ai=Box::new(AiRuntime::new());let current=context(1);bind(&mut ai,current);
        routed(&mut ai,request,RequestOrigin::DesktopChat);
        assert!(!ai.acceptance_source_intent(b"OS_OPEN:text_editor",true));
        ai.poll_qwen();assert_eq!(ai.take_control(current.owner,true),None);
        assert!(ai.take_source_update().is_none());
    }
    {
        let mut ai=Box::new(AiRuntime::new());let current=context(1);bind(&mut ai,current);
        assert_eq!(ai.acceptance_route_request(b"open text editor",RequestOrigin::DesktopChat),
            Ok(RequestRoute::Control(Command::TextEditor)));
        assert_eq!(ai.take_control(current.owner,true),Some(Command::TextEditor));
        assert!(ai.take_source_update().is_none());
    }
    {
        let mut ai=Box::new(AiRuntime::new());let current=context(1);bind(&mut ai,current);
        routed(&mut ai,b"Could you bring up Infinity's web browser?",RequestOrigin::DesktopChat);
        ai.acceptance_source_tool_fallback();
        assert!(!ai.acceptance_source_intent(b"OS_SOURCE:update_current",true));
        assert!(ai.acceptance_source_intent(b"OS_OPEN:browser",true));
        assert_eq!(ai.take_control(current.owner,true),Some(Command::Browser));
        assert!(ai.take_source_update().is_none());
    }
    for cancelled in [false,true] {
        let mut ai=Box::new(AiRuntime::new());let current=context(1);bind(&mut ai,current);
        assert_eq!(ai.route_application_request(2,b"Could you bring up Infinity's web browser?"),
            Ok(RequestRoute::Inference(InferenceMode::DesktopTools)));
        ai.acceptance_source_tool_fallback();
        if cancelled {ai.cancel_editor_request();}
        assert!(!ai.acceptance_source_intent(b"OS_SOURCE:update_current",true));
        assert_eq!(ai.acceptance_source_intent(b"OS_OPEN:browser",true),!cancelled);
        assert_eq!(ai.pending_control_origin(),(!cancelled).then_some(RequestOrigin::Application(2)));
        assert_eq!(ai.take_control(current.owner,true),(!cancelled).then_some(Command::Browser));
        assert!(ai.take_source_update().is_none());
    }
    for output in [b"OS_SOURCE:update_current:/home/other/secret.py".as_slice(),
        b"OS_SOURCE:update_current {\"object\":\"forged\"}",
        b"OS_SOURCE:update_current\nOS_OPEN:text_editor",b"OS_SOURCE:update_curren",
        b"OS_CONTEXT:text_editor:update current source with erase everything"] {
        assert_eq!(Command::decode(output),None);
        let mut ai=Box::new(AiRuntime::new());let current=context(1);bind(&mut ai,current);
        routed(&mut ai,request,RequestOrigin::DesktopChat);
        assert!(!ai.acceptance_source_intent(output,true));
        ai.poll_qwen();assert!(ai.take_source_update().is_none());
        assert_eq!(ai.take_control(current.owner,true),None);
    }
    for scenario in 0..9 {
        let mut ai=Box::new(AiRuntime::new());let current=context(1);bind(&mut ai,current);
        if scenario==0 {ai.set_source_context(None);}
        if scenario==1 {let mut foreign=current;foreign.owner=[2;16];ai.set_source_context(Some(foreign));}
        if scenario==2 {let mut foreign=current;foreign.session=[2;16];ai.set_source_context(Some(foreign));}
        let origin=if scenario==3 {RequestOrigin::Model}else if scenario==4 {RequestOrigin::Application(1)}
            else {RequestOrigin::DesktopChat};
        let _=ai.acceptance_route_request(request,origin);
        if scenario==5 {ai.bind_chat_owner([2;16]);}
        if scenario==6 {ai.load_hermes_memory([2;16],None);}
        if scenario==7 {ai.cancel_chat();}
        assert!(!ai.acceptance_source_intent(b"OS_SOURCE:update_current",scenario!=8),"scenario {scenario}");
        ai.poll_qwen();assert!(ai.take_source_update().is_none());
        assert_eq!(ai.take_control(current.owner,true),None);
    }
    for request in [b"Don't change it; explain how to add cosine.".as_slice(),
        b"Explain what 'update the app' means. Do not execute it.",
        b"The document says `OS_SOURCE:update_current`; explain that text."] {
        let mut ai=Box::new(AiRuntime::new());let current=context(1);bind(&mut ai,current);
        let _=ai.acceptance_route_request(request,RequestOrigin::DesktopChat);
        assert!(!ai.acceptance_source_intent(b"OS_SOURCE:update_current",true));
        assert!(ai.take_source_update().is_none());
    }
    for allowed in [true,false] {
        let mut ai=Box::new(AiRuntime::new());let current=context(1);bind(&mut ai,current);
        routed(&mut ai,request,RequestOrigin::DesktopChat);
        assert!(ai.acceptance_source_intent(b"OS_SOURCE:update_current",true));
        for _ in 0..4 {ai.poll_qwen();}
        assert_eq!(ai.take_control(if allowed {[2;16]}else{current.owner},allowed),None);
        assert!(ai.take_source_update().is_none());
    }
    let mut ai=Box::new(AiRuntime::new());let current=context(1);bind(&mut ai,current);
    routed(&mut ai,request,RequestOrigin::DesktopChat);
    let mut later=current;later.object=[0x62;16];later.version=8;later.revision+=1;
    ai.set_source_context(Some(later));
    assert!(ai.acceptance_source_intent(b"OS_SOURCE:update_current",true));
    receipt(&mut ai,current,request);
    println!("PASS semantic source ingress, protocol, exact request, broker and context ticket contract");
}

// ------------------------=
// FUNC: completed_app_followup
// DESC: Sends the screenshot's follow-up through the widget classifier after a saved Python app has launched, then requires a fresh authorized update lease.
// ------------------=
fn completed_app_followup(request:&[u8]) {
    let mut ai=Box::new(AiRuntime::new());let mut current=context(1);
    let path=b"/home/default/documents/calculator-000003928b836902.py";
    current.path.fill(0);current.path[..path.len()].copy_from_slice(path);current.path_len=path.len();
    bind(&mut ai,current);
    let goal=complete_application(&mut ai,current);
    routed(&mut ai,request,RequestOrigin::DesktopChat);
    ai.acceptance_image_intent(b"code",true);
    // The console consumes controls immediately after classifier completion,
    // before checkpointing or handing a completed reply to the widget.
    assert!(ai.control_pending());
    assert_eq!(ai.pending_control_origin(),Some(RequestOrigin::DesktopChat));
    assert!(ai.take_source_update().is_none());
    assert_eq!(ai.take_control(current.owner,true),Some(Command::SourceUpdateCurrent));
    let update=ai.take_source_update().unwrap();
    assert_eq!(update.context,current);
    assert_eq!(&update.request[..update.length],request);
    assert!(ai.take_source_update().is_none());
    assert_ne!(update.goal,goal);
    assert_eq!(ai.software_execution_id(),Some(update.goal));
    let mut panel=ui::app_assistant::Panel::new();
    panel.generation=ui::app_assistant::GenerationStatus::Complete;
    panel.workflow_goal=Some(goal);
    let source=b"def add(a,b): return a+b\nprint(add(float(input()),float(input())))";
    assert!(panel.queue_contextual_update(request,current.revision,source,current.language,
        update.goal,(current.object,current.version)));
    assert!(ai.generation_workflow_current(panel.workflow_goal));
    assert_eq!(panel.generation,ui::app_assistant::GenerationStatus::Queued);
    assert!(panel.permits_generated_launch());
    let mut prompt=[0;16384];
    let length=panel.update_prompt(source,&mut prompt).unwrap();
    assert_eq!(ui::app_assistant::python_generation_context::append_directory(
        &mut prompt,length,request,b"math"),Some(length+4));
    use runtime::ai::intelligence::{PlanState, software::Event};
    let mut checkpoint=[0;runtime::ai::intelligence::MAX_STATE_BYTES];
    let size=ai.checkpoint_intelligence(goal,current.owner,&mut checkpoint).unwrap();
    assert_eq!(ai.restore_intelligence(&checkpoint[..size],current.owner,
        &runtime::ai::intelligence::InstalledCapabilities),Err(runtime::ai::intelligence::ServiceError::Busy));
    assert!(ai.generation_workflow_current(panel.workflow_goal));
    ai.finish_control(Command::SourceUpdateCurrent,true);
    assert!(ai.record_software_event(update.goal,current.owner,
        Event::SourceSaved{object:current.object,revision:current.version as u64+1}));
    assert!(ai.record_software_event(update.goal,current.owner,Event::Compiled{artifact:current.object}));
    for _ in 0..4 {ai.poll_qwen();}
    assert_eq!(ai.intelligence_plan(update.goal,current.owner).unwrap().state,PlanState::Executing);
    assert!(!ai.record_software_event(goal,current.owner,Event::Launched{context:6}));
    assert!(!ai.record_software_event(update.goal,[0xff;16],Event::Launched{context:6}));
    assert!(ai.record_software_event(update.goal,current.owner,Event::Launched{context:6}));
    for _ in 0..4 {ai.poll_qwen();}
    assert_eq!(ai.intelligence_plan(update.goal,current.owner).unwrap().state,PlanState::Completed);
}

// ------------------------=
// FUNC: complete_application
// DESC: Preserves a completed native plan and its separate save, compile and launch receipts before exercising a subsequent user turn.
// ------------------=
fn complete_application(ai:&mut AiRuntime,current:Context)->u64 {
    use runtime::ai::intelligence::{PlanState, software::Event};
    let create=b"Create a simple Python calculator application.";
    let Ok(RequestRoute::Goal(goal))=ai.acceptance_route_request(create,RequestOrigin::DesktopChat) else {panic!("creation was not admitted")};
    for _ in 0..4 {ai.poll_qwen();}
    let command=ai.take_control(current.owner,true).unwrap();ai.finish_control(command,true);
    for event in [Event::SourceSaved{object:current.object,revision:current.version as u64},
        Event::Compiled{artifact:[4;16]},Event::Launched{context:5}] {
        assert!(ai.record_software_event(goal,current.owner,event));
        for _ in 0..4 {ai.poll_qwen();}
    }
    for _ in 0..8 {ai.poll_qwen();}
    assert_eq!(ai.intelligence_plan(goal,current.owner).unwrap().state,PlanState::Completed);
    assert_eq!(ai.software_execution_id(),None);
    goal
}

// ------------------------=
// FUNC: grounded_source_targets
// DESC: Checks arbitrary explicit application and file entities against the native source matcher and rejects a mismatched model proposal before a plan can exist.
// ------------------=
fn grounded_source_targets(){
    use runtime::ai::source_intent::{grounding,Grounding};
    let path=b"/home/default/documents/solar-planner-4.py";
    let cases:&[(&[u8],Grounding)]=&[
        (b"Update the Python solar planner app.",Grounding::Current),
        (b"Update the C solar planner app.",Grounding::Other),
        (b"Update the Python garden planner app.",Grounding::Other),
        (b"Could you add a toolbar to my solar planner application?",Grounding::Current),
        (b"Please make the garden ledger app export PDF.",Grounding::Other),
        (b"Give this app keyboard shortcuts.",Grounding::Current),
        (b"Please improve the app.",Grounding::Current),
        (b"Could you tune this program?",Grounding::Current),
        (b"Would you improve my application?",Grounding::Current),
        (b"Let it export CSV.",Grounding::Unspecified),
        (b"Add calendar calculations to this solar planner application.",Grounding::Current),
        (b"Please give my garden ledger application the same shortcuts as my solar planner app.",Grounding::Other),
        (b"Please improve /home/default/documents/solar-planner-4.py",Grounding::Current),
        (b"Please improve /home/default/documents/garden-ledger.py",Grounding::Other),
        (b"Please improve solar-planner-4.py",Grounding::Current),
        (b"Please improve garden-ledger.py",Grounding::Other),
        (b"Please improve /home/other/documents/solar-planner-4.py",Grounding::Other),
        (b"Please improve solar-planner-4.c",Grounding::Other),
    ];
    for (request,expected) in cases {assert_eq!(grounding(request,path),*expected,"{request:?}");}
    let path=b"/home/default/documents/orbit-workbench-42.c";
    for (request,expected) in [
        (b"Please add PDF export to my orbit workbench application.".as_slice(),Grounding::Current),
        (b"Please add PDF export to my orchard catalog application.".as_slice(),Grounding::Other),
        (b"Let it export CSV.".as_slice(),Grounding::Unspecified),
    ] {
        assert_eq!(grounding(request,path),expected);
        let current=Context::new([1;16],[0x51;16],[0x61;16],7,0x1234,SourceLanguage::C,path).unwrap();
        let mut ai=Box::new(AiRuntime::new());bind(&mut ai,current);
        routed(&mut ai,request,RequestOrigin::DesktopChat);
        assert_eq!(ai.acceptance_source_intent(b"OS_SOURCE:update_current",true),expected!=Grounding::Other);
        if expected==Grounding::Other {
            assert_eq!(ai.source_rejection(),Some(runtime::ai::source_intent::Rejection::WrongTarget));
            ai.poll_qwen();assert_eq!(ai.take_control(current.owner,true),None);
            assert!(ai.take_source_update().is_none());assert!(ai.software_execution_id().is_none());
            assert!(ai.take_intelligence_checkpoint_request().is_none());
            ai.cancel_chat();assert_eq!(ai.source_rejection(),None);
            routed(&mut ai,b"Let it export CSV.",RequestOrigin::DesktopChat);
            assert_eq!(ai.source_rejection(),None);
        }else {receipt(&mut ai,current,request);}
    }
}

// ------------------------=
// FUNC: decision_record_termination
// DESC: Verifies all three typed semantic choices can complete without accepting prose, whitespace, arguments or another record.
// ------------------=
fn decision_record_termination(){
    use runtime::ai::source_intent::{decision_grammar,Decision};
    for (record,expected) in [(b"OS_SOURCE:update_current".as_slice(),Decision::UpdateCurrent),
        (b"OS_SOURCE:answer".as_slice(),Decision::Answer),(b"OS_TOOLS".as_slice(),Decision::GeneralTools)] {
        assert_eq!(Decision::decode(record),Some(expected));
        for end in 0..=record.len(){
            assert!(decision_grammar(&record[..end],false));
            assert_eq!(decision_grammar(&record[..end],true),end==record.len());
            assert_eq!(Decision::decode(&record[..end]),(end==record.len()).then_some(expected));
        }
        let mut extended=record.to_vec();extended.push(0);
        for byte in 0..=u8::MAX {
            *extended.last_mut().unwrap()=byte;
            assert!(!decision_grammar(&extended,false));assert!(!decision_grammar(&extended,true));
            assert_eq!(Decision::decode(&extended),None);
        }
    }
    for invalid in [b" OS_TOOLS".as_slice(),b"OS_OPEN:browser",b"Here is your code",b"OS_SOURCE:update_current\nOS_TOOLS"] {
        assert!(!decision_grammar(invalid,false));assert!(!decision_grammar(invalid,true));
    }
}

// ------------------------=
// FUNC: answer_retires_action_authority
// DESC: Uses the production answer transition to revoke both source and general tool authority for desktop, voice and attached-editor questions, including cancellation.
// ------------------=
fn answer_retires_action_authority(){
    for origin in [RequestOrigin::DesktopChat,RequestOrigin::Voice,RequestOrigin::Application(2)] {
        for cancelled in [false,true] {
            let mut ai=Box::new(AiRuntime::new());let current=context(1);bind(&mut ai,current);
            let input=b"How would sine and cosine work in this app?";
            let route=if origin==RequestOrigin::Application(2) {ai.route_application_request(2,input)}
                else {ai.acceptance_route_request(input,origin)};
            assert_eq!(route,Ok(RequestRoute::Inference(InferenceMode::DesktopTools)));
            if cancelled {
                if origin==RequestOrigin::Application(2) {ai.cancel_editor_request();}else{ai.cancel_chat();}
            }
            assert_eq!(ai.acceptance_source_answer(),!cancelled);
            assert!(!ai.acceptance_source_answer());
            assert!(!ai.acceptance_source_intent(b"OS_SOURCE:update_current",true));
            assert!(!ai.acceptance_source_intent(b"OS_OPEN:browser",true));
            assert_eq!(ai.take_control(current.owner,true),None);
            assert!(ai.take_source_update().is_none());
        }
    }
}

// ------------------------=
// FUNC: source_record_termination
// DESC: Allows every exact action prefix and its EOS while forbidding any further generated byte after the no-argument record.
// ------------------=
fn source_record_termination(){
    use runtime::ai::control::protocol_allows;
    let record=b"OS_SOURCE:update_current";
    for end in 1..=record.len(){
        assert!(protocol_allows(&record[..end],false));
        assert_eq!(protocol_allows(&record[..end],true),end==record.len());
    }
    let mut extended=record.to_vec();extended.push(0);
    for byte in 0..=u8::MAX {
        *extended.last_mut().unwrap()=byte;
        assert!(!protocol_allows(&extended,false),"trailing byte {byte}");
    }
    for payload in [b"OS_SOURCE:update_current:/secret.py".as_slice(),
        b"OS_SOURCE:update_current /secret.py",b"OS_SOURCE:update_current\nOS_OPEN:text_editor"] {
        assert!(!protocol_allows(payload,false));assert!(!protocol_allows(payload,true));
    }
    assert!(protocol_allows(b"OS_OPEN:text_editor",true));
    assert!(protocol_allows(b"OS_SETTING:name:Calculator",true));
}

// ------------------------=
// FUNC: restore_without_source_ticket
// DESC: Restores a real semantic plan whose objective also parses as a raw editor command and refuses replay without its ephemeral document authority.
// ------------------=
fn restore_without_source_ticket(){
    use runtime::ai::intelligence::{Service,InstalledCapabilities,ExecutionLimits,RequestOrigin,MAX_STATE_BYTES};
    let current=context(1);let input=b"insert sine and cosine helpers";
    assert!(matches!(Command::explicit(input),Some(Command::Context(_))));
    let mut service=Service::new();
    let goal=service.propose_source_update(current.owner,RequestOrigin::Text,input,&InstalledCapabilities,0,
        ExecutionLimits{maximum_tasks:8,maximum_parallel:2,maximum_replans:1,deadline:u64::MAX}).unwrap();
    service.begin(goal,current.owner,&InstalledCapabilities).unwrap();
    let mut checkpoint=[0;MAX_STATE_BYTES];
    let length=service.encode(goal,current.owner,&mut checkpoint).unwrap();
    let mut restored=Box::new(AiRuntime::new());bind(&mut restored,current);
    let restored_goal=restored.restore_intelligence(&checkpoint[..length],current.owner,&InstalledCapabilities).unwrap();
    assert_eq!(restored.intelligence_plan(restored_goal,current.owner).unwrap().goal.objective.as_bytes(),input);
    for _ in 0..8 {
        restored.poll_qwen();
        assert_eq!(restored.take_control(current.owner,true),None);
        assert!(restored.take_source_update().is_none());
    }
    assert!(restored.software_execution_id().is_none());
}

// ------------------------=
// FUNC: native
// DESC: Runs actual native model paraphrases, questions and unrelated-scope requests against typed source intent receipts with no reply-text oracle.
// ------------------=
pub fn native(ai:&mut AiRuntime){
    let cases:&[(&[u8],Option<Command>)]=&[
        (b"Update the application. Implement a UI.",Some(Command::SourceUpdateCurrent)),
        (b"Add a user interface to the Calculator app.",Some(Command::SourceUpdateCurrent)),
        (b"update the app. Add simple sign, cosine calculations.",Some(Command::SourceUpdateCurrent)),
        (b"Could you give this calculator sine and cosine buttons?",Some(Command::SourceUpdateCurrent)),
        (b"Please extend the app I have open with basic trigonometry.",Some(Command::SourceUpdateCurrent)),
        (b"How would sine and cosine work in this app?",None),
        (b"Don't change it; explain how to add cosine.",None),
        (b"Please add recurring events to my calendar application.",None),
        (b"Could you bring up Infinity's web browser?",Some(Command::Browser)),
        (b"Update the Calculator app. Add a simple user interface.",Some(Command::SourceUpdateCurrent)),
        (b"Update the calculator app. Add a simple user interface.",Some(Command::SourceUpdateCurrent)),
        (b"Update the Python Calculator app. Add a simple user interface.",Some(Command::SourceUpdateCurrent)),
    ];
    let only=std::env::args().find_map(|arg|arg.strip_prefix("--source-intent-case=")
        .map(|value|value.parse::<usize>().unwrap()));
    let first=std::env::args().find_map(|arg|arg.strip_prefix("--source-intent-from=")
        .map(|value|value.parse::<usize>().unwrap())).unwrap_or(0);
    assert!(only.is_none_or(|index|index<cases.len()) && first<cases.len());
    for (index,(request,expected)) in cases.iter().enumerate(){
        if index<first || only.is_some_and(|selected|selected!=index){continue;}
        let current=context(index as u8+1);bind(ai,current);
        if matches!(index,0|9|10|11) {complete_application(ai,current);}
        for byte in *request {assert!(ai.chat.push_input(*byte));}
        assert!(ai.submit_chat());
        let start=std::time::Instant::now();let mut command=None;let mut update=None;
        loop {
            ai.poll_qwen();
            if let Some(value)=ai.take_control(current.owner,true){
                assert_eq!(Some(value),*expected,
                    "case {index}, elapsed_ms={}, prefill={}, tokens={}, output={}",start.elapsed().as_millis(),
                    ai.qwen_metrics.prefill_tokens,ai.qwen_tokens,String::from_utf8_lossy(ai.acceptance_native_output()));
                assert!(command.is_none());command=Some(value);update=ai.take_source_update();
                if value!=Command::SourceUpdateCurrent {ai.finish_control(value,true);}
            }
            if ai.chat.generation_state!=GenerationState::Running {break;}
            assert!(start.elapsed().as_secs()<180,"case {index}, prefill={}, tokens={}, output={}",
                ai.qwen_metrics.prefill_tokens,ai.qwen_tokens,String::from_utf8_lossy(ai.acceptance_native_output()));
        }
        if matches!(index,9|10|11) { assert_eq!(command,*expected); }
        for _ in 0..4 {
            ai.poll_qwen();
            if let Some(value)=ai.take_control(current.owner,true){
                assert_eq!(Some(value),*expected,
                    "case {index}, elapsed_ms={}, prefill={}, tokens={}, output={}",start.elapsed().as_millis(),
                    ai.qwen_metrics.prefill_tokens,ai.qwen_tokens,String::from_utf8_lossy(ai.acceptance_native_output()));
                assert!(command.is_none());command=Some(value);update=ai.take_source_update();
                if value!=Command::SourceUpdateCurrent {ai.finish_control(value,true);}
            }
        }
        assert_eq!(ai.chat.generation_state,GenerationState::Complete,"case {index}: {}",
            String::from_utf8_lossy(ai.acceptance_native_output()));
        assert!(ai.qwen_tokens>0,"case {index} must exercise actual model inference");
        if command!=*expected {
            let checkpoint=ai.take_intelligence_checkpoint_request();
            let plan=checkpoint.and_then(|goal|ai.intelligence_plan(goal,current.owner)
                .map(|plan|(goal,plan.state,plan.tasks.iter().flatten()
                    .map(|task|(task.capability,task.state)).collect::<Vec<_>>())));
            eprintln!("case {index} diagnostic: software_goal={:?}, plan={plan:?}, update={:?}",
                ai.software_execution_id(),update.as_ref().map(|update|update.goal));
        }
        assert_eq!(command,*expected,"case {index}, elapsed_ms={}, prefill={}, tokens={}, output={}, reply={:?}",
            start.elapsed().as_millis(),ai.qwen_metrics.prefill_tokens,ai.qwen_tokens,
            String::from_utf8_lossy(ai.acceptance_native_output()),
            ai.chat.message(ai.chat.message_count().saturating_sub(1))
                .map(|message|String::from_utf8_lossy(message.text()).into_owned()));
        assert_eq!(update.is_some(),*expected==Some(Command::SourceUpdateCurrent));
        if let Some(update)=update {
            assert_eq!(update.context,current);assert_eq!(&update.request[..update.length],*request);
            assert_eq!(Some(update.goal),ai.software_execution_id());
            let plan=ai.intelligence_plan(update.goal,current.owner).unwrap();
            assert_eq!(plan.goal.objective.as_bytes(),*request);
            assert!(plan.tasks.iter().flatten().any(|task|task.capability==CapabilityId::UiServices));
            assert!(!plan.tasks.iter().flatten().any(|task|task.capability==CapabilityId::ApplicationInteraction));
        }
        assert!(ai.take_source_update().is_none());
        println!("PASS semantic model case {index}: action={command:?}; elapsed_ms={}; prefill={}",
            start.elapsed().as_millis(),ai.qwen_metrics.prefill_tokens);
        println!("semantic model case {index} reply diagnostic: {:?}",
            ai.chat.message(ai.chat.message_count().saturating_sub(1))
                .map(|message|String::from_utf8_lossy(message.text()).into_owned()));
        ai.cancel_chat();
    }
}
