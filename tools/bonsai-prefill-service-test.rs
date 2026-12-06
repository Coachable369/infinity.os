//! Real-model service acceptance for committed batched prompt work and cancellation.
#[path = "../kernel/runtime/ai/qwen/mod.rs"]
mod qwen;
use qwen::service::{Service, SubmissionKind};
use std::time::{Duration, Instant};

// ------------------------=
// FUNC: first_token
// DESC: Advances the real service while checking committed prompt progress and absence of output before prediction.
// ------------------=
fn first_token(service: &mut Service) -> (usize, usize) {
    let prompt_tokens = service.progress().prompt_tokens;
    let mut previous = service.progress();
    let mut batches = 0;
    let deadline = Instant::now() + Duration::from_secs(180);
    loop {
        assert!(Instant::now() < deadline);
        let emitted = service.poll().unwrap();
        let progress = service.progress();
        assert_eq!(progress.prompt_tokens, prompt_tokens);
        assert!(progress.processed_tokens >= previous.processed_tokens);
        let advance = progress.processed_tokens - previous.processed_tokens;
        assert!(advance <= 3);
        batches += usize::from(advance == 3);
        if emitted {
            assert_eq!(progress.generated_tokens, 1);
            assert_eq!(progress.processed_tokens, prompt_tokens);
            assert!(progress.output_bytes > 0);
            return (prompt_tokens, batches);
        }
        assert_eq!(progress.generated_tokens, 0);
        assert_eq!(progress.output_bytes, 0);
        previous = progress;
    }
}

// ------------------------=
// FUNC: main
// DESC: Runs the production service against pinned Bonsai weights and real worker ownership through cancellation and reuse.
// ------------------=
fn main() {
    #[cfg(target_arch = "aarch64")]
    let supports_batches = std::arch::is_aarch64_feature_detected!("dotprod");
    #[cfg(not(target_arch = "aarch64"))]
    let supports_batches = false;
    let bytes = Box::leak(std::fs::read("model-cache/Ternary-Bonsai-2-27B-PQ2_0.gguf")
        .unwrap().into_boxed_slice());
    let arena = Box::leak(vec![0u128; 1280 * 1024 * 1024 / 16].into_boxed_slice());
    let arena = unsafe { std::slice::from_raw_parts_mut(arena.as_mut_ptr().cast::<u8>(), arena.len() * 16) };
    let mut service = Service::load_bonsai(bytes, arena).unwrap();
    let threads: Vec<_> = (0..6).map(|index| std::thread::spawn(move || unsafe {
        qwen::workers::run_host_worker(index);
    })).collect();
    let ready = Instant::now();
    while qwen::workers::online() != 6 {
        assert!(ready.elapsed().as_secs() < 10);
        std::thread::yield_now();
    }
    let request = b"Write a Python function that adds two numbers.";
    service.submit_with_preferences(request, SubmissionKind::ApplicationSource, "[]").unwrap();
    assert_eq!(service.progress().processed_tokens, 0);
    for _ in 0..20 { assert!(!service.poll().unwrap()); }
    assert_eq!(service.progress().processed_tokens, 0);
    service.cancel();
    assert!(!service.busy());
    assert!(service.acceptance_context().0.is_empty());
    assert_eq!(service.progress_tokens(), 0);
    service.submit_with_preferences(request, SubmissionKind::ApplicationSource, "[]").unwrap();
    let (tokens, batches) = first_token(&mut service);
    assert_eq!(batches > 0, supports_batches);
    let first_output = service.output().to_vec();
    service.cancel();
    service.clear_conversation();
    service.submit_with_preferences(request, SubmissionKind::ApplicationSource, "[]").unwrap();
    let replay = first_token(&mut service);
    assert_eq!(replay, (tokens, batches));
    assert_eq!(service.output(), first_output);
    service.cancel();
    drop(service);
    unsafe { qwen::workers::stop_host_workers(); }
    for thread in threads { thread.join().unwrap(); }
    println!("{{\"service_batch_contract_passed\":true,\"prompt_tokens\":{tokens},\"committed_batches\":{batches}}}");
}
