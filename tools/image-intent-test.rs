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
// FUNC: contract
// DESC: Verifies closed decisions, exact original bytes, one-shot policy dispatch and lifecycle revocation independently of generated prose.
// ------------------=
pub fn contract() {
    diagnostic_contract();
    for (record,decision) in [(b"OS_IMAGE:generate".as_slice(),Decision::Generate),(b"OS_IMAGE:answer",Decision::Answer),
        (b"OS_TOOLS",Decision::GeneralTools),(b"OS_SOURCE:update_current",Decision::UpdateCurrent)] {
        assert_eq!(Decision::decode(record),Some(decision));
        for end in 0..=record.len(){assert!(image_intent::grammar(&record[..end],false));
            assert_eq!(image_intent::grammar(&record[..end],true),end==record.len());}
        for byte in 0..=255 {let mut extra=record.to_vec();extra.push(byte);
            assert!(!image_intent::grammar(&extra,false));assert!(!image_intent::grammar(&extra,true));}
    }
    for forbidden in [b"OS_TOOLS".as_slice(),b"OS_SOURCE:update_current",b"OS_IMAGE:generate /tmp/out.png",
        b"OS_IMAGE:generate\nOS_OPEN:browser"] {assert!(!image_intent::advice_grammar(forbidden,true));}
    let mut ai=Box::new(AiRuntime::new());bind(&mut ai,1);
    let input=b"I would love a watercolor of a quiet harbor.";
    route(&mut ai,input,RequestOrigin::DesktopChat);
    assert!(ai.take_image_request().is_none());
    assert!(!ai.acceptance_image_intent(b"OS_IMAGE:generate",false));
    assert!(ai.take_control([1;16],true).is_none());
    assert!(ai.acceptance_image_intent(b"OS_IMAGE:generate",true));
    assert!(ai.take_image_request().is_none());
    assert_eq!(ai.take_control([1;16],true),Some(Command::ImageGenerate));
    let receipt=ai.take_image_request().unwrap();
    assert_eq!(&receipt.request[..receipt.length],input);assert_eq!(receipt.owner,[1;16]);
    assert_eq!(receipt.session,[0x51;16]);assert_eq!(receipt.surface,Surface::Widget);
    assert!(ai.take_image_request().is_none());ai.finish_control(Command::ImageGenerate,true);
    assert!(!ai.acceptance_image_intent(b"OS_IMAGE:generate",true));
    for origin in [RequestOrigin::Voice,RequestOrigin::Model,RequestOrigin::Application(2)] {
        bind(&mut ai,2);route(&mut ai,input,origin);
        assert!(!ai.acceptance_image_intent(b"OS_IMAGE:generate",true));
        assert!(ai.take_control([2;16],true).is_none());
    }
    for change in 0..4 {
        bind(&mut ai,3);route(&mut ai,input,RequestOrigin::DesktopChat);
        match change {0=>{ai.cancel_chat();},1=>ai.bind_chat_owner([4;16]),
            2=>ai.load_hermes_memory([0x52;16],None),_=>{assert!(ai.acceptance_image_intent(b"OS_IMAGE:generate",true));
                assert!(ai.take_control([3;16],false).is_none());}}
        assert!(!ai.acceptance_image_intent(b"OS_IMAGE:generate",true));assert!(ai.take_image_request().is_none());
    }
    bind(&mut ai,5);assert!(ai.acceptance_image_advice(input));
    assert!(!ai.acceptance_source_intent(b"OS_OPEN:browser",true));
    assert!(ai.take_control([5;16],true).is_none());
    assert!(ai.acceptance_image_advice(input));assert!(ai.acceptance_image_intent(b"OS_IMAGE:generate",true));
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
    assert!(ai.acceptance_image_intent(b"OS_IMAGE:generate",true));
    assert_eq!(ai.take_control([6;16],true),Some(Command::ImageGenerate));
    let image=ai.take_image_request().unwrap();assert_eq!(&image.request[..image.length],exclusions);
    ai.finish_control(Command::ImageGenerate,true);
    assert_eq!(ai.acceptance_route_request(b"What is my favorite color?",RequestOrigin::DesktopChat),
        Ok(RequestRoute::Inference(InferenceMode::Conversation)));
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
    assert!(ai.acceptance_image_intent(b"OS_IMAGE:generate",true));
    let admitted=image_intent::acceptance_diagnostic();
    assert_eq!((admitted[0],admitted[1]),(0x494e46494d474931,1));
    assert_eq!((admitted[3],admitted[5],admitted[6]),(R::ImageAdmitted as u64,1,1));
    assert_eq!((admitted[13],admitted[20],admitted[21]),(17,101,29));
    assert_eq!(admitted[22]&0b11100,0b11100);
    assert!(admitted[4]>0&&admitted[2]>0);assert_eq!(admitted[2]&1,0);assert_eq!(admitted[2],admitted[23]);
    assert_eq!(ai.take_control([41;16],true),Some(Command::ImageGenerate));
    let receipt=ai.take_image_request().unwrap();assert_eq!(admitted[4],receipt.correlation);
    ai.qwen_tokens=0;ai.qwen_metrics.prefill_work_ns=0;ai.qwen_metrics.decode_work_ns=0;
    assert_eq!(image_intent::acceptance_diagnostic(),admitted);
    ai.finish_control(Command::ImageGenerate,true);
    route(&mut ai,input,RequestOrigin::DesktopChat);ai.qwen_tokens=23;
    assert!(!ai.acceptance_image_intent(b"OS_IMAGE:generate unexpected",true));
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
        let console=index>=10;
        if console {assert!(ai.submit_image_or_advice(owner,input,crate::runtime::ai::text_request::AdviceMode::Answer,None,true).is_ok());}
        else {for byte in *input {assert!(ai.chat.push_input(*byte));}assert!(ai.submit_chat());}
        let started=std::time::Instant::now();let mut command=None;let mut image=None;
        loop {
            ai.poll_qwen();
            if let Some(value)=ai.take_control(owner,true) {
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
        assert_eq!(command,*expected,"case{index}, reply={:?}",ai.chat.message(ai.chat.message_count().saturating_sub(1))
            .map(|message|String::from_utf8_lossy(message.text())));
        assert_eq!(ai.chat.generation_state,GenerationState::Complete,"case{index} must finish its actual response");
        if expected.is_none() {let (decision,answer_tokens)=ai.acceptance_image_decision().unwrap();
            assert_eq!(decision,Decision::Answer);assert!(answer_tokens>0,"case{index} must generate a real text answer after classification");
            assert!(crate::runtime::ai::text_request::response(&ai.chat).is_some_and(|text|!text.is_empty()));}
        if let Some(previous)=previous {assert!(!previous.is_empty());assert!(ai.acceptance_native_context().unwrap().0.starts_with(&previous),
            "ordinary answer must retain the actual prior Hermes conversation");}
        assert_eq!(image.is_some(),*expected==Some(Command::ImageGenerate));
        if let Some(image)=image {assert_eq!(&image.request[..image.length],*input);assert_eq!(image.owner,owner);
            assert_eq!(image.surface,if console{Surface::Console}else{Surface::Widget});}
        assert!(ai.qwen_tokens>0);assert!(ai.take_image_request().is_none());
        println!("PASS image semantic case {index}: action={command:?}, elapsed_ms={}, prefill={}",started.elapsed().as_millis(),ai.qwen_metrics.prefill_tokens);
        ai.cancel_chat();
    }
}
