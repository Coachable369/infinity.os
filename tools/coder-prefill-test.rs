//! Actual pinned Qwen weights: causal batch equivalence, cancellation and latency.
#[path="../kernel/runtime/ai/qwen/mod.rs"] mod qwen;
use qwen::{gguf::Model,transformer::{Engine,Weights,Progress,CODER_WORK_FLOATS,CONTEXT}};
use std::time::Instant;
// ------------------------=
// FUNC: finish
// DESC: Advances the native cooperative engine to a committed boundary with a bounded test deadline.
// ------------------=
fn finish(engine:&mut Engine)->Progress {
    let start=Instant::now();loop {assert!(start.elapsed().as_secs()<90);
        let state=engine.step().unwrap();if state!=Progress::Working{return state;}}
}
// ------------------------=
// FUNC: run
// DESC: Evaluates the identical prefix with scalar-token or tiled prefill and returns actual first-token logits and elapsed time.
// ------------------=
fn run(engine:&mut Engine,tokens:&[u32],batch:bool)->(u32,Vec<f32>,f64) {
    engine.reset();let start=Instant::now();let mut i=0;
    while i+1<tokens.len() {
        let n=if batch{engine.begin_prefill(&tokens[i..tokens.len()-1]).unwrap()}else{0};
        if n==0 {engine.begin_with_prediction(tokens[i],false).unwrap();}
        assert_eq!(engine.committed_prefix(),i);
        assert_eq!(finish(engine),Progress::Prefilled);i+=n.max(1);
        assert_eq!(engine.committed_prefix(),i);
    }
    engine.begin(tokens[i]).unwrap();let Progress::Token(token)=finish(engine) else{panic!("missing prediction")};
    (token,engine.acceptance_logits().to_vec(),start.elapsed().as_secs_f64())
}
// ------------------------=
// FUNC: main
// DESC: Uses production Qwen quantization and worker reservations, comparing predictions and sampled logits before publishing timing.
// ------------------=
fn main() {
    let bytes=std::fs::read("model-cache/qwen2.5-coder-7b-instruct-q4_k_m.gguf").unwrap();
    let model=Model::parse(&bytes).unwrap();let weights=Weights::load_coder(model).unwrap();
    let count=|key:&[u8]|{let (_,mut value)=model.metadata(key).unwrap();assert_eq!(value.u32().unwrap(),8);value.u64().unwrap() as usize};
    let mut vocabulary=vec![qwen::tokenizer::EMPTY;count(b"tokenizer.ggml.tokens")];
    let mut merges=vec![qwen::tokenizer::EMPTY;count(b"tokenizer.ggml.merges")];
    let tokenizer=qwen::tokenizer::Tokenizer::load(model,&mut vocabulary,&mut merges).unwrap();
    let mut tokens=[0;512];
    let count=tokenizer.encode("<|im_start|>system\nYou are Qwen, created by Alibaba Cloud. You are a helpful assistant.<|im_end|>\n<|im_start|>user\nWrite a Python calculator. It must handle decimal arithmetic, negative numbers, division by zero, invalid input, clear and reset. Keep arithmetic separate from its user interface. Return complete source code only.<|im_end|>\n<|im_start|>assistant\n",&mut tokens).unwrap();
    let mut kv=vec![0f32;28*CONTEXT*512*2];let mut work=vec![0f32;CODER_WORK_FLOATS];
    let mut engine=Engine::new(weights,&mut kv,&mut work).unwrap();
    let threads:Vec<_>=(0..6).map(|i|std::thread::spawn(move||unsafe{qwen::workers::run_host_worker(i)})).collect();
    while qwen::workers::online()!=6 {std::thread::yield_now();}
    if std::env::args().any(|arg| arg == "--timing") {
        let (mut token, _, first) = run(&mut engine, &tokens[..count], true);
        let start = Instant::now();
        let mut generated = vec![token];
        for _ in 0..16 {
            engine.begin(token).unwrap();
            let Progress::Token(next) = finish(&mut engine) else { panic!("missing prediction") };
            generated.push(next);
            token = next;
        }
        println!("{{\"prefill_tokens\":{count},\"first_seconds\":{first},\"decode_seconds\":{},\"tokens\":{generated:?}}}", start.elapsed().as_secs_f64());
        drop(engine);
        unsafe { qwen::workers::stop_host_workers(); }
        for thread in threads { thread.join().unwrap(); }
        return;
    }
    let before=run(&mut engine,&tokens[..count],false);
    let after=run(&mut engine,&tokens[..count],true);
    assert_eq!(before.0,after.0);
    let mut max_error=0f32;
    for index in (0..before.1.len()).step_by(997) {max_error=max_error.max((before.1[index]-after.1[index]).abs());}
    assert!(max_error<0.0001,"logit error {max_error}");
    engine.reset();assert_eq!(engine.begin_prefill(&tokens[..4]).unwrap(),4);
    for _ in 0..150 {engine.step().unwrap();}
    engine.cancel();assert_eq!(engine.resume_prefix(),0);
    let replay=run(&mut engine,&tokens[..count],true);assert_eq!(replay.0,before.0);
    println!("{{\"tokens\":{count},\"sequential_seconds\":{},\"batch_seconds\":{},\"replay_seconds\":{},\"sampled_logit_max_error\":{max_error},\"cancel_replay_passed\":true}}",before.2,after.2,replay.2);
    drop(engine);unsafe{qwen::workers::stop_host_workers();}for thread in threads{thread.join().unwrap();}
}
