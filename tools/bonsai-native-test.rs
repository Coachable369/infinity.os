//! Real pinned Bonsai inference evidence on the host; does not establish installed-OS acceptance.
#[path = "../kernel/runtime/ai/qwen/mod.rs"] mod qwen;
use std::{io::Write,os::fd::AsRawFd};

// ------------------------=
// FUNC: mapped_model
// DESC: Maps verified model bytes read-only without a private seven-gigabyte heap copy.
// ------------------=
fn mapped_model() -> &'static [u8] {
    unsafe extern "C" { fn mmap(a:*mut core::ffi::c_void,n:usize,p:i32,f:i32,d:i32,o:i64)->*mut core::ffi::c_void; }
    let f=std::fs::File::open("model-cache/Ternary-Bonsai-2-27B-PQ2_0.gguf").unwrap();
    let length=f.metadata().unwrap().len() as usize;
    assert_eq!(length,7_206_168_928);
    let p=unsafe{mmap(core::ptr::null_mut(),length,1,2,f.as_raw_fd(),0)};
    assert_ne!(p as isize,-1);
    // This standalone test process retains the immutable mapping until exit.
    unsafe{core::slice::from_raw_parts(p.cast::<u8>(),length)}
}

// ------------------------=
// FUNC: main
// DESC: Exercises pinned admission and cancellation, or compares real native logits to Prism's independent runtime.
// ------------------=
fn main() {
    let args:Vec<_>=std::env::args().collect();
    let option=|key:&str|args.iter().position(|a|a==key).map(|i|args.get(i+1).expect("option value missing").as_str());
    let workers=option("--workers").map(|v|v.parse::<usize>().unwrap()).unwrap_or(0);
    let _workers=HostWorkers::start(workers);
    let bytes=mapped_model();
    if !args.iter().any(|a|a=="--forward") {
        let arena=Box::leak(vec![0u128;1280*1024*1024/16].into_boxed_slice());
        let arena=unsafe{std::slice::from_raw_parts_mut(arena.as_mut_ptr().cast::<u8>(),arena.len()*16)};
        let mut service=qwen::service::Service::load_bonsai(bytes,arena).unwrap();
        if let Some(path)=option("--prompt-count") {
            let prompt=std::fs::read(path).unwrap();
            service.submit_with_kind(&prompt,qwen::service::SubmissionKind::ApplicationSource).unwrap();
            println!("{{\"prompt_bytes\":{},\"prompt_tokens\":{},\"inference_executed\":false}}",prompt.len(),service.progress().prompt_tokens);
            return;
        }
        assert!(!service.busy());assert!(!service.needs_desktop_prime());
        service.submit_with_preferences(b"Write a Rust function that adds two integers.",qwen::service::SubmissionKind::ApplicationSource,"[]").unwrap();
        assert!(service.busy());assert!(service.progress().prompt_tokens>0);
        service.cancel();assert!(!service.busy());
        assert_eq!(service.stop_reason(),qwen::service::StopReason::Cancelled);
        service.clear_conversation();assert!(service.acceptance_context().0.is_empty());
        assert!(service.child_engine().is_none());
        println!("Pinned model admission, coding framing, cancellation and child isolation passed (host only).");
        return;
    }
    let model=qwen::gguf::Model::parse(bytes).unwrap();
    let mut memory=vec![0.;qwen::bonsai::required_floats()];
    let mut engine=qwen::bonsai::Engine::new(model,&mut memory).unwrap();
    if args.iter().any(|a|a=="--packed") { engine.acceptance_use_packed_matvec(true).unwrap(); }
    if args.iter().any(|a| a == "--timing") {
        let tokens = [9419, 11, 353, 2688, 264, 5286, 303];
        let start = std::time::Instant::now();
        let mut cursor = 0;
        while cursor < tokens.len() - 1 {
            let n = engine.begin_prefill(&tokens[cursor..tokens.len()-1]).unwrap();
            if n == 0 { engine.begin_with_prediction(tokens[cursor], false).unwrap(); }
            finish_token(&mut engine, false);
            cursor += n.max(1);
        }
        engine.begin(tokens[cursor]).unwrap();
        let mut token = finish_token(&mut engine, true).unwrap();
        let first = start.elapsed().as_secs_f64();
        let start = std::time::Instant::now();
        let mut generated = vec![token];
        for _ in 0..16 {
            engine.begin(token).unwrap();
            token = finish_token(&mut engine, true).unwrap();
            generated.push(token);
        }
        println!("{{\"prefill_tokens\":{},\"first_seconds\":{first},\"decode_seconds\":{},\"tokens\":{generated:?}}}", tokens.len(), start.elapsed().as_secs_f64());
        return;
    }
    if args.iter().any(|a| a == "--prefill-checks") { prefill_checks(&mut engine); return; }
    let tokens:Vec<u32>=option("--tokens").map(|p|std::fs::read_to_string(p).unwrap().split_whitespace().map(|s|s.parse().unwrap()).collect()).unwrap_or(vec![9419]);
    assert!(!tokens.is_empty());
    let began=std::time::Instant::now();let mut last=0;
    let mut phase_ns=[0u128;32];
    for (i,&token) in tokens.iter().enumerate() {
        engine.begin_with_prediction(token,i+1==tokens.len()).unwrap();
        let mut phase=engine.acceptance_phase();let mut phase_start=std::time::Instant::now();
        loop {
            let progress=engine.step().unwrap();
            let next=engine.acceptance_phase();
            if next!=phase || progress!=qwen::transformer::Progress::Working {
                let now=std::time::Instant::now();phase_ns[phase]+=now.duration_since(phase_start).as_nanos();
                phase=next;phase_start=now;
            }
            match progress {
                qwen::transformer::Progress::Working => (),
                qwen::transformer::Progress::Prefilled => {assert!(i+1<tokens.len());break;},
                qwen::transformer::Progress::Token(value) => {assert_eq!(i+1,tokens.len());last=value;break;},
                other=>panic!("unexpected progress {other:?}"),
            }
            assert!(began.elapsed().as_secs()<900,"native inference deadline");
        }
        eprintln!("native token {}/{} elapsed {:?}",i+1,tokens.len(),began.elapsed());
    }
    eprintln!("host_phase_ns={phase_ns:?}");
    let logits=engine.acceptance_logits();assert_eq!(logits.len(),248320);assert!(logits.iter().all(|v|v.is_finite()));
    if let Some(path)=option("--output") {
        let mut file=std::fs::File::create(path).unwrap();for value in logits {file.write_all(&value.to_le_bytes()).unwrap();}
    }
    if let Some(path)=option("--reference") {
        let raw=std::fs::read(path).unwrap();assert_eq!(raw.len(),logits.len()*4);
        let reference:Vec<_>=raw.chunks_exact(4).map(|b|f32::from_le_bytes(b.try_into().unwrap())).collect();
        let peak=reference.iter().enumerate().max_by(|a,b|a.1.total_cmp(b.1)).unwrap().0 as u32;
        let squared:f64=reference.iter().zip(logits).map(|(a,b)|((*a-*b) as f64).powi(2)).sum();
        let norm:f64=reference.iter().map(|v|(*v as f64).powi(2)).sum();
        let relative=(squared/norm).sqrt();
        let maximum=reference.iter().zip(logits).map(|(a,b)|(*a-*b).abs()).fold(0.,f32::max);
        println!("native={last} reference={peak} relative_rms={relative} max_abs={maximum}");
        assert_eq!(last,peak,"independent runtime greedy token differs");
        assert!(relative<0.02 && maximum<0.5,"independent runtime logit tolerance exceeded");
    }
    if args.iter().any(|a|a=="--state-checks") {
        assert_eq!(tokens.len(),2,"state fixture uses a two-token committed prefix");
        let expected=logits.to_vec();
        engine.reset();
        engine.begin_with_prediction(tokens[0],false).unwrap();
        finish_token(&mut engine,false);
        engine.begin(tokens[1]).unwrap();
        // Advance far enough to update a whole recurrent layer in the uncommitted bank.
        let interruption=std::time::Instant::now();
        while engine.acceptance_progress().first_recurrent_rows_written < 48*128 {
            assert_eq!(engine.step().unwrap(),qwen::transformer::Progress::Working);
            assert!(interruption.elapsed().as_secs()<90);
        }
        engine.cancel();assert_eq!(engine.step().unwrap(),qwen::transformer::Progress::Cancelled);
        assert_eq!(engine.resume_prefix(),1);
        engine.begin(tokens[1]).unwrap();finish_token(&mut engine,true);
        assert_eq!(engine.acceptance_logits(),expected);
        engine.rewind_prefix(1);assert_eq!(engine.resume_prefix(),1);
        engine.begin(tokens[1]).unwrap();finish_token(&mut engine,true);
        assert_eq!(engine.acceptance_logits(),expected);
        assert_eq!(engine.acceptance_position(),(2,2));
        println!("Interrupted recurrent state, resumed generation and rewind replay passed.");
    }
    if let Some(count)=option("--decode-count") {
        let count=count.parse::<usize>().unwrap();assert!((1..=64).contains(&count));
        let start=std::time::Instant::now();let mut timings=Vec::new();let mut decode_phase_ns=[0u128;32];
        for _ in 0..count {
            let token_start=std::time::Instant::now();engine.begin(last).unwrap();
            let mut phase=engine.acceptance_phase();let mut phase_start=std::time::Instant::now();
            loop {
                let progress=engine.step().unwrap();let next=engine.acceptance_phase();
                if next!=phase || progress!=qwen::transformer::Progress::Working {
                    let now=std::time::Instant::now();decode_phase_ns[phase]+=now.duration_since(phase_start).as_nanos();phase=next;phase_start=now;
                }
                match progress {
                    qwen::transformer::Progress::Working=>(),qwen::transformer::Progress::Token(value)=>{last=value;break;},other=>panic!("unexpected {other:?}"),
                };assert!(start.elapsed().as_secs()<180);
            }
            timings.push(token_start.elapsed().as_secs_f64());
        }
        eprintln!("decode_phase_ns={decode_phase_ns:?}");
        println!("decode_tokens={count} decode_seconds={} tokens_per_second={} token_seconds={timings:?}",start.elapsed().as_secs_f64(),count as f64/start.elapsed().as_secs_f64());
    }
    println!("Native forward completed in {:?}, argmax={last}; host evidence only.",began.elapsed());
}

// ------------------------=
// FUNC: finish_token
// DESC: Drives the cooperative engine to its expected observable boundary with a finite host deadline.
// ------------------=
fn finish_token(engine:&mut qwen::bonsai::Engine<'_, '_>,predict:bool) -> Option<u32> {
    let start=std::time::Instant::now();
    loop {
        match engine.step().unwrap() {
            qwen::transformer::Progress::Working=>(),
            qwen::transformer::Progress::Prefilled=>{assert!(!predict);return None;},
            qwen::transformer::Progress::Token(id)=>{assert!(predict);return Some(id);},
            other=>panic!("unexpected progress {other:?}"),
        }
        assert!(start.elapsed().as_secs()<900,"state acceptance deadline");
    }
}

struct HostWorkers(Vec<std::thread::JoinHandle<()>>);
impl HostWorkers {
    // ------------------------=
    // FUNC: start
    // DESC: Starts a bounded host cohort exercising the unchanged production AP mailbox protocol.
    // ------------------=
    fn start(count:usize)->Self {
        assert!(count<=12);
        let threads=(0..count).map(|index|std::thread::spawn(move||unsafe{qwen::workers::run_host_worker(index)})).collect();
        let start=std::time::Instant::now();
        while qwen::workers::online()!=count {assert!(start.elapsed().as_secs()<10);std::thread::yield_now();}
        Self(threads)
    }
}
impl Drop for HostWorkers {
    // ------------------------=
    // FUNC: drop
    // DESC: Drains owned inference jobs and joins every worker before the host acceptance process exits.
    // ------------------=
    fn drop(&mut self) {
        unsafe{qwen::workers::stop_host_workers();}
        for worker in self.0.drain(..) {worker.join().unwrap();}
        assert_eq!(qwen::workers::online(),0);
    }
}

// ------------------------=
// FUNC: prefill_checks
// DESC: Verifies full-model batch logits, atomic committed progress and cancelled scratch state against the unchanged sequential token path.
// ------------------=
fn prefill_checks(engine: &mut qwen::bonsai::Engine<'_, '_>) {
    let tokens = [9419, 11, 353, 2688, 264, 5286, 303];
    for (index, &token) in tokens.iter().enumerate() {
        engine.begin_with_prediction(token, index == 6).unwrap();
        finish_token(engine, index == 6);
    }
    let expected = engine.acceptance_logits().to_vec();
    engine.reset();
    if engine.begin_prefill(&tokens[..3]).unwrap() == 0 {
        assert_eq!(engine.acceptance_position(), (0, 0));
        for (index, &token) in tokens.iter().enumerate() {
            engine.begin_with_prediction(token, index == 6).unwrap(); finish_token(engine, index == 6);
        }
        assert_eq!(engine.acceptance_logits(), expected);
        println!("Unsupported batch ISA retained exact single-token fallback.");
        return;
    }
    engine.cancel();
    assert_eq!(engine.step().unwrap(), qwen::transformer::Progress::Cancelled);
    assert_eq!(engine.resume_prefix(), 0);
    assert_eq!(engine.begin_prefill(&[9419, u32::MAX, 353]), Err(qwen::gguf::Error::Format));
    assert_eq!(engine.acceptance_position(), (0, 0));
    for group in 0..2 {
        assert_eq!(engine.begin_prefill(&tokens[group * 3..]), Ok(3));
        assert_eq!(engine.committed_prefix(), group * 3);
        assert_eq!(engine.begin_prefill(&tokens), Err(qwen::gguf::Error::Format));
        finish_token(engine, false);
        assert_eq!(engine.acceptance_position(), ((group + 1) * 3, (group + 1) * 3));
    }
    engine.begin(tokens[6]).unwrap(); finish_token(engine, true);
    assert_eq!(engine.acceptance_logits(), expected);
    engine.reset();
    for &token in &tokens[..3] { engine.begin_with_prediction(token, false).unwrap(); finish_token(engine, false); }
    assert_eq!(engine.begin_prefill(&tokens[3..]), Ok(3));
    let started = std::time::Instant::now();
    while engine.acceptance_progress().layer < 4 {
        assert_eq!(engine.step().unwrap(), qwen::transformer::Progress::Working);
        assert_eq!(engine.committed_prefix(), 3);
        assert!(started.elapsed().as_secs() < 120);
    }
    engine.cancel(); assert_eq!(engine.step().unwrap(), qwen::transformer::Progress::Cancelled);
    assert_eq!(engine.resume_prefix(), 3);
    assert_eq!(engine.acceptance_position(), (3, 3));
    // A single-token continuation must see the old committed GDN/KV prefix.
    for (index, &token) in tokens[3..].iter().enumerate() {
        engine.begin_with_prediction(token, index == 3).unwrap(); finish_token(engine, index == 3);
    }
    assert_eq!(engine.acceptance_logits(), expected);
    engine.rewind_prefix(3);
    assert_eq!(engine.begin_prefill(&tokens[3..]), Ok(0));
    for (index, &token) in tokens[3..].iter().enumerate() {
        engine.begin_with_prediction(token, index == 3).unwrap(); finish_token(engine, index == 3);
    }
    assert_eq!(engine.acceptance_logits(), expected);
    println!("Full-model batch, nonzero-prefix, malformed-input, cancellation and replay parity passed.");
}
