#[path = "../kernel/runtime/ai/qwen/mod.rs"]
mod qwen;

// ------------------------=
// FUNC: main
// DESC: Exercises pinned real Hermes weights, cancellation and optional native forward execution; not guest proof.
// ------------------=
fn main() {
    let forward_prompt = std::env::var("HERMES_TEST_PROMPT").unwrap_or_else(|_| "hello".into());
    let bytes = Box::leak(
        std::fs::read("model-cache/Hermes-3-Llama-3.2-3B.Q4_K_M.gguf")
            .unwrap()
            .into_boxed_slice(),
    );
    let arena = Box::leak(vec![0u128; 1280 * 1024 * 1024 / 16].into_boxed_slice());
    let arena = unsafe {
        std::slice::from_raw_parts_mut(arena.as_mut_ptr().cast::<u8>(), arena.len() * 16)
    };
    // Hermes must not be admitted through the pinned coding-model loader.
    let invalid_arena = Box::leak(vec![0u8; 16].into_boxed_slice());
    assert!(qwen::service::Service::load_bonsai(bytes, invalid_arena).is_err());
    let mut service = qwen::service::Service::load_hermes(bytes, arena).unwrap();
    // Compare actual tokens for two different user preferences and a subsequent clear.
    let mut prompts = Vec::new();
    for preferences in [r#"["Use SI units."]"#, r#"["Use feet."]"#, "[]"] {
        service.submit_with_preferences(b"How far?", qwen::service::SubmissionKind::Conversation, preferences).unwrap();
        prompts.push(service.acceptance_context().0.to_vec());
        service.cancel();
    }
    assert_ne!(prompts[0], prompts[1]);
    assert!(prompts[2].len() < prompts[0].len());
    service.submit(b"hello").unwrap();
    assert!(service.busy());
    service.cancel();
    assert!(!service.busy());
    assert!(service.acceptance_context().0.is_empty());
    for _ in 0..3 {
        service.submit_desktop(b"Hello.", b"A cancelled tool directory must not accumulate in history. ").unwrap();
        assert!(service.acceptance_context().1);
        for _ in 0..20 { service.poll().unwrap(); }
        service.cancel();
        assert!(service.acceptance_context().0.is_empty());
        assert!(!service.acceptance_context().1);
    }
    service.clear_conversation();
    let workers = std::env::var("HERMES_TEST_WORKERS")
        .ok()
        .map(|value| value.parse::<usize>().unwrap())
        .unwrap_or(0);
    assert!(workers <= 16);
    let threads: Vec<_> = (0..workers)
        .map(|index| std::thread::spawn(move || unsafe { qwen::workers::run_host_worker(index) }))
        .collect();
    let ready_started = std::time::Instant::now();
    while qwen::workers::online() != workers {
        assert!(ready_started.elapsed().as_secs() < 10);
        std::thread::yield_now();
    }
    if std::env::args().nth(1).as_deref() == Some("--child-pair") {
        let tasks: Vec<_> = std::env::args().skip(2).collect();
        assert_eq!(tasks.len(), 2);
        let mut children = [service.child_engine().unwrap(), service.child_engine().unwrap()];
        for text in ["Explain Harrainvos form in 100 words.", "Explain Harrainbo's form in 100 words."] {
            assert!(service.uncertain_spoken_name(text.as_bytes()).is_some(), "{text}");
        }
        for (child, task) in children.iter_mut().zip(&tasks) {
            assert!(child.uncertain_spoken_name(task.as_bytes()).is_none());
            child.submit(task.as_bytes()).unwrap();
        }
        assert!(children.iter().all(|child| child.busy()));
        while children.iter().any(|child| child.busy()) {
            for child in &mut children {
                if child.busy() { child.poll().unwrap(); }
            }
        }
        for (index, child) in children.iter().enumerate() {
            assert!(child.completed());
            println!("Agent {}\n{}\n{}", index + 1, tasks[index], String::from_utf8_lossy(child.output()));
        }
    }
    if std::env::args().any(|arg| arg == "--forward") {
        let turns = std::env::var("HERMES_TEST_TURNS")
            .ok()
            .map(|v| v.parse::<usize>().unwrap())
            .unwrap_or(1);
        assert!((1..=16).contains(&turns));
        for turn in 0..turns {
            let start = std::time::Instant::now();
            service.submit(forward_prompt.as_bytes()).unwrap();
            if turn > 0 {
                assert!(service.reused_tokens > 0);
            }
            let reused = service.reused_tokens;
            let prefill = service.prefill_tokens;
            let mut tokens = 0;
            let mut token_times = Vec::new();
            let verify_poll_contract = std::env::var_os("HERMES_TEST_POLL_CONTRACT").is_some();
            let mut observed_output = Vec::new();
            let mut total_polls = 0u64;
            let mut unchanged_polls = 0u64;
            // Optional real-model scheduler experiment. The delay represents host
            // event/firmware work, not measured guest latency. Default stays unpaced.
            let pump = std::env::var("HERMES_TEST_PUMP").unwrap_or_default();
            assert!(matches!(pump.as_str(), "" | "legacy" | "deadline"));
            let io_us = std::env::var("HERMES_TEST_IO_US")
                .ok()
                .map(|v| v.parse::<u64>().unwrap())
                .unwrap_or(0);
            while service.busy() && tokens < 32 {
                let mut budget =
                    qwen::pump::PumpBudget::new(Some(start.elapsed().as_nanos() as u64));
                let mut polls = 0;
                while service.busy() && tokens < 32 {
                    if pump == "legacy" && polls >= 256 {
                        break;
                    }
                    if !pump.is_empty() && !budget.next(Some(start.elapsed().as_nanos() as u64)) {
                        break;
                    }
                    polls += 1;
                    total_polls += 1;
                    let before_length = service.output().len();
                    let emitted = service.poll().unwrap();
                    if !emitted {
                        unchanged_polls += 1;
                        assert_eq!(service.output().len(), before_length);
                        if verify_poll_contract { assert_eq!(service.output(), observed_output); }
                    }
                    if emitted {
                        if verify_poll_contract {
                            assert_eq!(&service.output()[..observed_output.len()], observed_output);
                            observed_output.clear();
                            observed_output.extend_from_slice(service.output());
                        }
                        tokens += 1;
                        token_times.push(start.elapsed().as_nanos() as u64);
                        if !pump.is_empty() {
                            break;
                        }
                    }
                }
                if !pump.is_empty() && service.busy() && io_us != 0 {
                    std::thread::sleep(std::time::Duration::from_micros(io_us));
                }
            }
            assert!(tokens > 0);
            assert!(
                !service.busy(),
                "Timing requires a complete response, not the token limit"
            );
            assert!(!service.output().is_empty());
            let final_output = service.output().to_vec();
            assert!(service.completed());
            assert!(!service.poll().unwrap());
            assert_eq!(service.output(), final_output);
            if let Some(mut path) = std::env::var_os("HERMES_TEST_REPORT") {
                // Binary timing and generated-byte evidence avoids using formatted
                // console output or a particular answer as the test oracle.
                let mut report = Vec::new();
                for value in [
                    1,
                    tokens as u64,
                    start.elapsed().as_nanos() as u64,
                    service.output().len() as u64,
                ] {
                    report.extend_from_slice(&value.to_le_bytes());
                }
                for time in token_times {
                    report.extend_from_slice(&time.to_le_bytes());
                }
                report.extend_from_slice(service.output());
                if turns > 1 {
                    path.push(format!(".turn{turn}"));
                }
                std::fs::write(&path, report).unwrap();
                path.push(".polls.json");
                std::fs::write(path, format!("{{\"polls\":{total_polls},\"unchanged_polls\":{unchanged_polls},\"output_events\":{tokens},\"byte_contract_checked\":{verify_poll_contract}}}\n")).unwrap();
            }
            println!(
                "turn={turn} reused={reused} prefill={prefill} tokens={tokens} complete_ms={:.3}",
                start.elapsed().as_secs_f64() * 1000.0
            );
        }
    }
    unsafe {
        qwen::workers::stop_host_workers();
    }
    for thread in threads {
        thread.join().unwrap();
    }
}
