//! Production semantic request admission and actual Hermes image decisions.
use crate::runtime::ai::{AiRuntime,chat::GenerationState,control::Command,
    image_intent::{self,AdmittedRequest,Decision,Surface},kit::{RequestOrigin,RequestRoute,InferenceMode}};

// ------------------------=
// FUNC: bind
// DESC: Establishes the same authenticated owner and session used by native console dispatch.
// ------------------=
fn bind(ai:&mut AiRuntime,index:u8) {
    ai.bind_chat_owner([index;16]);ai.load_hermes_memory([0x51;16],None);
}
// ------------------------=
// FUNC: route
// DESC: Sends unrecognized natural language through the actual AIKit ingress rather than a literal image verb table.
// ------------------=
fn route(ai:&mut AiRuntime,input:&[u8],origin:RequestOrigin) {
    assert_eq!(ai.acceptance_route_request(input,origin),Ok(RequestRoute::Inference(InferenceMode::DesktopTools)));
}
// ------------------------=
// FUNC: envelope_contract
// DESC: Verifies complete JSON data escaping, UTF-8 fidelity, overflow rejection and unchanged original action bytes across the native broker.
// ------------------=
fn envelope_contract() {
    let input="A café, \"blue\"\\white\n\t".as_bytes();let mut quoted=[0;256];
    let n=image_intent::quote_data(input,&mut quoted).unwrap();
    assert_eq!(&quoted[..n],"\"A café, \\\"blue\\\"\\\\white\\u000a\\u0009\"".as_bytes());
    for byte in (0u8..32).chain([127]) {
        let n=image_intent::quote_data(&[byte],&mut quoted).unwrap();
        assert_eq!(&quoted[..n],format!("\"\\u{byte:04x}\"").as_bytes());
    }
    assert!(image_intent::quote_data(&[255],&mut quoted).is_none());
    assert!(image_intent::quote_data(b"\"",&mut [0;3]).is_none());
    let mut task=[0;1024];let n=image_intent::classification_request(input,b"prior \"data\"",&mut task).unwrap();
    assert!(image_intent::classification_request(input,b"prior \"data\"",&mut task[..n-1]).is_none());
    assert!(image_intent::classification_request(&[b'a';4097],b"",&mut [0;8192]).is_none());
    assert!(image_intent::classification_request(&[b'\n';4096],b"",&mut [0;8192]).is_none());
    for legacy in [b"OS_IMAGE:generate".as_slice(),b"OS_IMAGE:answer",b"OS_TOOLS",b"OS_SOURCE:update_current"] {
        assert_eq!(Decision::decode(legacy),None);assert!(!image_intent::grammar(legacy,false));
    }
    let mut ai=Box::new(AiRuntime::new());bind(&mut ai,42);
    assert!(matches!(ai.acceptance_route_request(input,RequestOrigin::DesktopChat),Ok(RequestRoute::Inference(_))));
    assert!(ai.acceptance_image_intent(b"picture",true));
    let receipt=take_agent_image(&mut ai,[42;16]);assert_eq!(&receipt.request[..receipt.length],input);
}
// ------------------------=
// FUNC: take_agent_image
// DESC: Executes the real child authorization broker and consumes its exact image receipt, then releases the test job.
// ------------------=
fn take_agent_image(ai:&mut AiRuntime,owner:[u8;16])->AdmittedRequest {
    assert!(ai.take_control(owner,true).is_none());
    let (_,action)=ai.poll_children(owner,[0x51;16],true,1);
    let (slot,id,command)=action.expect("authorized image agent");assert_eq!(command,Command::ImageGenerate);
    let receipt=ai.take_child_image(slot,id).unwrap();
    assert_eq!(receipt.surface,Surface::Agent);
    ai.child_image_result(slot,id,Err(crate::runtime::ai::image_service::Error::Memory),2);
    receipt
}
// ------------------------=
// FUNC: overflow_admission_contract
// DESC: Exercises the real widget admission path with oversized escaped context and verifies that neither stale source nor image authority survives rejection.
// ------------------=
fn overflow_admission_contract() {
    let mut ai=Box::new(AiRuntime::new());bind(&mut ai,43);
    ai.set_source_context(Some(crate::runtime::ai::source_intent::Context::new([43;16],[0x51;16],
        [0x61;16],7,0x1234,crate::ui::app_assistant::editor_compile_intent::SourceLanguage::Python,
        b"/home/default/documents/calculator.py").unwrap()));
    ai.chat.agent_notice(&[b'\n';256]);ai.chat.agent_notice(&[b'\n';256]);
    let input=b"Could you add an image button to this app?";
    for &byte in input {assert!(ai.chat.push_input(byte));}
    assert!(!ai.submit_chat());assert_eq!(ai.chat.generation_state,GenerationState::Failed);
    assert_eq!(ai.chat.input(),input);
    assert!(!ai.acceptance_image_intent(b"picture",true));
    assert!(!ai.acceptance_source_intent(b"OS_SOURCE:update_current",true));
    assert!(ai.take_control([43;16],true).is_none());
    assert!(ai.take_source_update().is_none());assert!(ai.take_image_request().is_none());
    assert!(ai.software_execution([43;16]).is_none());
}

// ------------------------=
// FUNC: prompt_count
// DESC: Measures actual first-request tokenization for the installed prompt and bound-app case while verifying exact ordinary-context restoration on cancellation.
// ------------------=
fn prompt_count(ai:&mut AiRuntime) {
    for (source,input) in [(false,b"I would love a watercolor of a small blue glass sphere on a white table.".as_slice()),
        (true,b"Could you add an image button to this app?".as_slice())] {
        let owner=if source{49}else{48};bind(ai,owner);ai.prime_desktop_context();
        let previous=ai.acceptance_native_context().map(|(tokens,desktop)|(tokens.to_vec(),desktop)).unwrap();
        assert!(!previous.0.is_empty());
        if source {ai.set_source_context(Some(crate::runtime::ai::source_intent::Context::new([owner;16],[0x51;16],
            [0x61;16],7,0x1234,crate::ui::app_assistant::editor_compile_intent::SourceLanguage::Python,
            b"/home/default/documents/calculator.py").unwrap()));}
        for &byte in input {assert!(ai.chat.push_input(byte));}assert!(ai.submit_chat());
        let count=ai.qwen_metrics.prefill_tokens;assert!(count>0&&count<365);
        println!("Image task-envelope token count: source={source}, prompt_tokens={count}");
        ai.cancel_chat();
        assert_eq!(ai.acceptance_native_context().map(|(tokens,desktop)|(tokens.to_vec(),desktop)),Some(previous));
    }
}

// ------------------------=
// FUNC: diagnostic
// DESC: Prints actual model token selection and terminal numeric state for diagnosis without using generated prose as a test oracle.
// ------------------=
fn diagnostic(ai:&AiRuntime) {
    if !std::env::args().any(|arg|arg=="--image-intent-diagnostic"){return;}
    println!("Image diagnostic: decision={:?}, native_tokens={}, snapshot={:?}",
        ai.acceptance_image_decision(),ai.qwen_tokens,image_intent::acceptance_diagnostic());
    for &(predicted,selected) in ai.acceptance_image_token_trace() {
        let mut raw=[0;128];let mut chosen=[0;128];
        let n=ai.acceptance_image_token_bytes(predicted,&mut raw).unwrap_or(0);
        let m=ai.acceptance_image_token_bytes(selected,&mut chosen).unwrap_or(0);
        println!("Classifier token: predicted={predicted} {:?}, selected={selected} {:?}",
            String::from_utf8_lossy(&raw[..n]),String::from_utf8_lossy(&chosen[..m]));
    }
}
// ------------------------=
// FUNC: contract
// DESC: Verifies closed decisions, exact original bytes, one-shot policy dispatch and lifecycle revocation independently of generated prose.
// ------------------=
pub fn contract() {
    explicit_widget_models();
    diagnostic_contract();
    envelope_contract();
    overflow_admission_contract();
    for (record,decision) in [(b"picture".as_slice(),Decision::Generate),(b"chat",Decision::Answer),
        (b"action",Decision::GeneralTools),(b"code",Decision::UpdateCurrent)] {
        assert_eq!(Decision::decode(record),Some(decision));
        for end in 0..=record.len(){assert_eq!(image_intent::grammar(&record[..end],false),end==record.len());
            assert_eq!(image_intent::grammar(&record[..end],true),end==record.len());}
        for byte in 0..=255 {let mut extra=record.to_vec();extra.push(byte);
            assert!(!image_intent::grammar(&extra,false));assert!(!image_intent::grammar(&extra,true));}
    }
    for forbidden in [b"action".as_slice(),b"code",b"picture /tmp/out.png",
        b"picture\nOS_OPEN:browser"] {assert!(!image_intent::advice_grammar(forbidden,true));}
    let mut ai=Box::new(AiRuntime::new());bind(&mut ai,1);
    let input=b"I would love a watercolor of a quiet harbor.";
    route(&mut ai,input,RequestOrigin::DesktopChat);
    assert!(ai.take_image_request().is_none());
    assert!(!ai.acceptance_image_intent(b"picture",false));
    assert!(ai.take_control([1;16],true).is_none());
    assert!(ai.acceptance_image_intent(b"picture",true));
    assert!(ai.take_image_request().is_none());
    let receipt=take_agent_image(&mut ai,[1;16]);
    assert_eq!(&receipt.request[..receipt.length],input);assert_eq!(receipt.owner,[1;16]);
    assert_eq!(receipt.session,[0x51;16]);assert_eq!(receipt.surface,Surface::Agent);
    assert!(ai.take_image_request().is_none());ai.finish_control(Command::ImageGenerate,true);
    assert!(!ai.acceptance_image_intent(b"picture",true));
    for origin in [RequestOrigin::Voice,RequestOrigin::Model,RequestOrigin::Application(2)] {
        bind(&mut ai,2);route(&mut ai,input,origin);
        assert!(!ai.acceptance_image_intent(b"picture",true));
        assert!(ai.take_control([2;16],true).is_none());
    }
    for change in 0..4 {
        bind(&mut ai,3);route(&mut ai,input,RequestOrigin::DesktopChat);
        match change {0=>{ai.cancel_chat();},1=>ai.bind_chat_owner([4;16]),
            2=>ai.load_hermes_memory([0x52;16],None),_=>{assert!(ai.acceptance_image_intent(b"picture",true));
                assert!(ai.poll_children([3;16],[0x51;16],false,1).1.is_none());}}
        assert!(!ai.acceptance_image_intent(b"picture",true));assert!(ai.take_image_request().is_none());
    }
    bind(&mut ai,5);assert!(ai.acceptance_image_advice(input));
    assert!(!ai.acceptance_source_intent(b"OS_OPEN:browser",true));
    assert!(ai.take_control([5;16],true).is_none());
    assert!(ai.acceptance_image_advice(input));assert!(ai.acceptance_image_intent(b"picture",true));
    assert_eq!(ai.take_control([5;16],true),Some(Command::ImageGenerate));
    assert_eq!(ai.take_image_request().unwrap().surface,Surface::Console);ai.finish_control(Command::ImageGenerate,true);
    let unicode="An ink drawing of a café\nblue roofs".as_bytes();
    let raw=AdmittedRequest::explicit([1;16],[2;16],7,Surface::Remote,unicode).unwrap();
    assert_eq!(&raw.request[..raw.length],unicode);
    assert!(AdmittedRequest::explicit([0;16],[2;16],7,Surface::Remote,input).is_err());
    assert!(AdmittedRequest::explicit([1;16],[0;16],7,Surface::Remote,input).is_err());
    assert!(AdmittedRequest::explicit([1;16],[2;16],0,Surface::Remote,input).is_err());
    assert!(AdmittedRequest::explicit([1;16],[2;16],7,Surface::Remote,&vec![b'a';4097]).is_err());
    bind(&mut ai,6);
    let exclusions=b"Create a landscape, no clouds, no text, no people.";
    assert_eq!(ai.acceptance_route_request(exclusions,RequestOrigin::DesktopChat),
        Ok(RequestRoute::Inference(InferenceMode::Conversation)));
    assert!(ai.acceptance_image_intent(b"picture",true));
    let image=take_agent_image(&mut ai,[6;16]);assert_eq!(&image.request[..image.length],exclusions);
    ai.finish_control(Command::ImageGenerate,true);
    assert_eq!(ai.acceptance_route_request(b"What is my favorite color?",RequestOrigin::DesktopChat),
        Ok(RequestRoute::Inference(InferenceMode::Conversation)));
}

// ------------------------=
// FUNC: explicit_widget_models
// DESC: Exercises the widget ingress with every model selection and verifies exact request ownership through the normal authorization broker.
// ------------------=
fn explicit_widget_models() {
    let input=b"Create an image of a cat riding a horse";
    for index in 0..crate::runtime::ai::chat::CHAT_MODELS.len() {
        let mut ai=Box::new(AiRuntime::new());bind(&mut ai,44);
        assert!(ai.chat.select_model_index(index));
        for &byte in input {assert!(ai.chat.push_input(byte));}
        assert!(ai.submit_chat());
        assert!(ai.take_image_request().is_none());
        let image=take_agent_image(&mut ai,[44;16]);
        assert_eq!(image.owner,[44;16]);assert_eq!(image.session,[0x51;16]);
        assert_eq!(&image.request[..image.length],input);
        assert_ne!(ai.chat.generation_state,GenerationState::Running);
    }
    let mut ai=Box::new(AiRuntime::new());bind(&mut ai,45);
    ai.chat.select_model_index(2);
    for &byte in input {assert!(ai.chat.push_input(byte));}
    assert!(ai.submit_chat());
    assert!(ai.take_control([46;16],true).is_none());
    assert!(ai.take_image_request().is_none());
    for index in [4,5] {
        for input in [b"Hello".as_slice(), b"Do not create an image of a cat", b"Explain image generation"] {
            let mut ai=Box::new(AiRuntime::new());bind(&mut ai,47);
            assert!(ai.chat.select_model_index(index));
            assert!(matches!(ai.acceptance_route_request(input,RequestOrigin::DesktopChat).unwrap(),RequestRoute::Inference(_)));
            assert!(ai.take_control([47;16],true).is_none());
            assert!(ai.take_image_request().is_none());
        }
    }
}

// ------------------------=
// FUNC: diagnostic_contract
// DESC: Exercises native request cleanup and terminal outcomes while checking that numeric observations survive ticket consumption and remain seqlock-consistent.
// ------------------=
fn diagnostic_contract() {
    use image_intent::DiagnosticReason as R;
    assert_eq!(R::blocked(true,true,true),Some(R::Deadline));
    assert_eq!(R::blocked(false,false,true),Some(R::ChatDisabled));
    assert_eq!(R::blocked(false,true,false),Some(R::ModelChanged));
    assert_eq!(R::blocked(false,true,true),None);
    assert_eq!(R::stopped(false,None),R::Incomplete);
    assert_eq!(R::stopped(true,None),R::InvalidDecision);
    assert_eq!(R::stopped(true,Some(Decision::Generate)),R::AdmissionDenied);
    let mut ai=Box::new(AiRuntime::new());bind(&mut ai,41);
    let input=b"I would love a watercolor of a quiet harbor.";
    route(&mut ai,input,RequestOrigin::DesktopChat);
    ai.qwen_tokens=17;ai.qwen_metrics.prefill_work_ns=101;ai.qwen_metrics.decode_work_ns=29;
    assert!(ai.acceptance_image_intent(b"picture",true));
    let admitted=image_intent::acceptance_diagnostic();
    assert_eq!((admitted[0],admitted[1]),(0x494e46494d474931,1));
    assert_eq!((admitted[3],admitted[5],admitted[6]),(R::ImageAdmitted as u64,1,1));
    assert_eq!((admitted[13],admitted[20],admitted[21]),(17,101,29));
    assert_eq!(admitted[22]&0b11100,0b11100);
    assert!(admitted[4]>0&&admitted[2]>0);assert_eq!(admitted[2]&1,0);assert_eq!(admitted[2],admitted[23]);
    let receipt=take_agent_image(&mut ai,[41;16]);assert_eq!(admitted[4],receipt.correlation);
    ai.qwen_tokens=0;ai.qwen_metrics.prefill_work_ns=0;ai.qwen_metrics.decode_work_ns=0;
    assert_eq!(image_intent::acceptance_diagnostic(),admitted);
    ai.finish_control(Command::ImageGenerate,true);
    route(&mut ai,input,RequestOrigin::DesktopChat);ai.qwen_tokens=23;
    assert!(!ai.acceptance_image_intent(b"picture unexpected",true));
    let invalid=image_intent::acceptance_diagnostic();
    assert_eq!((invalid[3],invalid[6],invalid[13]),(R::InvalidDecision as u64,0,23));
    assert!(invalid[4]!=admitted[4]&&invalid[2]>admitted[2]);assert_eq!(invalid[2],invalid[23]);
    assert!(ai.take_control([41;16],true).is_none());assert!(ai.take_image_request().is_none());
    route(&mut ai,input,RequestOrigin::DesktopChat);assert!(!ai.poll_qwen());
    let missing=image_intent::acceptance_diagnostic();assert_eq!(missing[3],R::MissingService as u64);
    assert_eq!(missing[22]&(1<<5),0);assert!(ai.take_image_request().is_none());
    ai.chat.set_enabled(false);assert!(ai.poll_qwen());
    let disabled=image_intent::acceptance_diagnostic();assert_eq!(disabled[3],R::ChatDisabled as u64);
    assert_eq!(disabled[4],missing[4]);assert_eq!(disabled[22]&(1<<2),0);
    assert_eq!(disabled[2],disabled[23]);assert!(ai.take_control([41;16],true).is_none());
    ai.chat.set_enabled(true);route(&mut ai,input,RequestOrigin::DesktopChat);ai.cancel_chat();
    let cancelled=image_intent::acceptance_diagnostic();assert_eq!(cancelled[3],R::Cancelled as u64);
    assert!(cancelled[4]!=disabled[4]);assert_eq!(cancelled[2],cancelled[23]);
    assert!(ai.take_image_request().is_none());
}

// ------------------------=
// FUNC: native
// DESC: Uses real Hermes decisions for paraphrases, questions, normal conversation and existing-source context; never invokes the image backend or treats reply wording as evidence.
// ------------------=
pub fn native(ai:&mut AiRuntime) {
    assert!(ai.acceptance_image_atomic_labels(),"all categories must be whole native tokens");
    if std::env::args().any(|arg|arg=="--image-intent-count") {prompt_count(ai);return;}
    let cases:&[(&[u8],Option<Command>,bool)]=&[
        (b"Create an image of a lighthouse at sunset.",Some(Command::ImageGenerate),false),
        (b"I would love a watercolor of a quiet harbor.",Some(Command::ImageGenerate),false),
        (b"What is SDXL and how does image generation work?",None,false),
        (b"How are mountain ranges formed?",None,false),
        (b"Could you add an image button to this app?",Some(Command::SourceUpdateCurrent),true),
        (b"Could you bring up Infinity's web browser?",Some(Command::Browser),true),
        (b"Don't create an image; explain how watercolor works.",None,false),
        (b"Make it blue.",None,true),
        (b"Create a landscape, no clouds, no text, no people.",Some(Command::ImageGenerate),false),
        (b"Do not generate an image.",None,false),
        (b"Please paint a night market with no readable text.",Some(Command::ImageGenerate),false),
        (b"Explain how SDXL creates images.",None,false),
        (b"Please create an image of a small blue glass sphere on a white table.",Some(Command::ImageGenerate),false),
        (b"Please create an image of a small blue glass sphere on a white table.",Some(Command::ImageGenerate),true),
        (b"Set the desktop theme to blue.",Some(Command::Setting(crate::runtime::ai::control::setting_command::Request::Primary(0x168cff))),true),
    ];
    let only=std::env::args().find_map(|arg|arg.strip_prefix("--image-intent-case=").map(|n|n.parse::<usize>().unwrap()));
    let selected=std::env::args().find_map(|arg|arg.strip_prefix("--image-intent-cases=")
        .map(|value|value.split(',').map(|n|n.parse::<usize>().unwrap()).collect::<Vec<_>>()));
    let limit=std::env::args().find_map(|arg|arg.strip_prefix("--image-intent-limit=").map(|n|n.parse::<usize>().unwrap())).unwrap_or(cases.len());
    for (index,(input,expected,source)) in cases.iter().enumerate() {
        if index>=limit {break;}
        if only.is_some_and(|i|i!=index)||selected.as_ref().is_some_and(|ids|!ids.contains(&index)){continue;}
        let owner=[index as u8+1;16];bind(ai,index as u8+1);
        if *source {ai.set_source_context(Some(crate::runtime::ai::source_intent::Context::new(owner,[0x51;16],
            [0x61;16],7,0x1234,crate::ui::app_assistant::editor_compile_intent::SourceLanguage::Python,
            b"/home/default/documents/calculator.py").unwrap()));}
        let previous=if index==11 {
            let start=std::time::Instant::now();
            ai.submit_text_advice(owner,b"Our project is called Cedar. Acknowledge briefly.",
                crate::runtime::ai::text_request::AdviceMode::Answer,None,true).unwrap();
            while ai.chat.generation_state==GenerationState::Running {ai.poll_qwen();assert!(start.elapsed().as_secs()<180);}
            assert_eq!(ai.chat.generation_state,GenerationState::Complete);
            println!("Baseline ordinary Hermes answer: elapsed_ms={}",start.elapsed().as_millis());
            Some(ai.acceptance_native_context().unwrap().0.to_vec())
        }else{None};
        let console=matches!(index,10|11);
        if console {assert!(ai.submit_image_or_advice(owner,input,crate::runtime::ai::text_request::AdviceMode::Answer,None,true).is_ok());}
        else {for byte in *input {assert!(ai.chat.push_input(*byte));}assert!(ai.submit_chat());}
        let started=std::time::Instant::now();let mut command=None;let mut image=None;
        loop {
            ai.poll_qwen();
            if let Some(value)=ai.take_control(owner,true) {
                if std::env::args().any(|arg|arg=="--image-intent-diagnostic") {
                    println!("Native route diagnostic: action={value:?}, decision={:?}, native_tokens={}, snapshot={:?}",
                        ai.acceptance_image_decision(),ai.qwen_tokens,image_intent::acceptance_diagnostic());
                    diagnostic(ai);
                }
                assert_eq!(Some(value),*expected,"case{index}, prefill={}, tokens={}, output={}",ai.qwen_metrics.prefill_tokens,
                    ai.qwen_tokens,String::from_utf8_lossy(ai.acceptance_native_output()));
                assert!(command.replace(value).is_none());image=ai.take_image_request();
                if value!=Command::SourceUpdateCurrent {ai.finish_control(value,true);}
            }
            if ai.chat.generation_state!=GenerationState::Running {break;}
            assert!(started.elapsed().as_secs()<180,"case{index}, output={}",String::from_utf8_lossy(ai.acceptance_native_output()));
        }
        for _ in 0..4 {ai.poll_qwen();if let Some(value)=ai.take_control(owner,true){assert_eq!(Some(value),*expected);
            assert!(command.replace(value).is_none());image=ai.take_image_request();}}
        if !console && *expected==Some(Command::ImageGenerate) {
            image=Some(take_agent_image(ai,owner));assert!(command.replace(Command::ImageGenerate).is_none());
        }
        diagnostic(ai);
        assert_eq!(command,*expected,"case{index}, reply={:?}",ai.chat.message(ai.chat.message_count().saturating_sub(1))
            .map(|message|String::from_utf8_lossy(message.text())));
        if !console && *expected==Some(Command::ImageGenerate) {
            assert_ne!(ai.chat.generation_state,GenerationState::Running,"image agent must release foreground chat");
        } else {assert_eq!(ai.chat.generation_state,GenerationState::Complete,"case{index} must finish its actual response");}
        if expected.is_none() {let (decision,answer_tokens)=ai.acceptance_image_decision().unwrap();
            assert_eq!(decision,Decision::Answer);
            assert!(answer_tokens>0,"case{index} must generate a real text answer after classification");
            assert!(crate::runtime::ai::text_request::response(&ai.chat).is_some_and(|text|!text.is_empty()));}
        if let Some(previous)=previous {assert!(!previous.is_empty());assert!(ai.acceptance_native_context().unwrap().0.starts_with(&previous),
            "ordinary answer must retain the actual prior Hermes conversation");}
        assert_eq!(image.is_some(),*expected==Some(Command::ImageGenerate));
        if *expected==Some(Command::SourceUpdateCurrent) {
            let update=ai.take_source_update().expect("source action must retain its original native ticket");
            assert_eq!(&update.request[..update.length],*input);assert_eq!(update.context.owner,owner);
            assert_eq!(update.context.session,[0x51;16]);assert_eq!(update.context.object,[0x61;16]);
            assert_eq!((update.context.version,update.context.revision),(7,0x1234));
            assert!(ai.take_source_update().is_none());
        }
        if let Some(image)=image {assert_eq!(&image.request[..image.length],*input);assert_eq!(image.owner,owner);
            assert_eq!(image.surface,if console{Surface::Console}else{Surface::Agent});}
        if console || !crate::runtime::ai::image_request::explicit(input) {assert!(ai.qwen_tokens>0);}
        assert!(ai.take_image_request().is_none());
        println!("PASS image semantic case {index}: action={command:?}, elapsed_ms={}, prefill={}",started.elapsed().as_millis(),ai.qwen_metrics.prefill_tokens);
        ai.cancel_chat();
    }
}
