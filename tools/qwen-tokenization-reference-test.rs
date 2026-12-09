//! Compares native token IDs against an independently captured GGUF reference.
#![allow(dead_code)]
#[path="../kernel/runtime/ai/qwen/gguf.rs"] mod gguf;
#[path="../kernel/runtime/ai/qwen/tokenizer.rs"] mod tokenizer;

// ------------------------=
// FUNC: main
// DESC: Encodes trusted chat framing separately from ordinary text and compares numeric token identities.
// ------------------=
fn main() {
    let args:Vec<_>=std::env::args().collect();assert_eq!(args.len(),4);
    let bytes=std::fs::read(&args[1]).unwrap();
    let model=gguf::Model::parse(&bytes).unwrap();
    let count=|key:&[u8]| {let (_,mut value)=model.metadata(key).unwrap();
        assert_eq!(value.u32().unwrap(),8);value.u64().unwrap() as usize};
    let mut vocab=vec![tokenizer::EMPTY;count(b"tokenizer.ggml.tokens")];
    let mut merges=vec![tokenizer::EMPTY;count(b"tokenizer.ggml.merges")];
    let encoder=tokenizer::Tokenizer::load(model,&mut vocab,&mut merges).unwrap();
    let text=std::fs::read_to_string(&args[2]).unwrap();
    let mut rest=text.as_str();let mut actual=Vec::new();
    while !rest.is_empty() {
        if let Some(control)=["<|im_start|>","<|im_end|>"].into_iter().find(|control|rest.starts_with(control)) {
            actual.push(encoder.special(control.as_bytes()).unwrap());rest=&rest[control.len()..];
        } else {
            let end=rest.find("<|im_").unwrap_or(rest.len());assert!(end>0);
            let mut tokens=vec![0;end+1];let n=encoder.encode(&rest[..end],&mut tokens).unwrap();
            actual.extend_from_slice(&tokens[..n]);rest=&rest[end..];
        }
    }
    let reference:Vec<u32>=std::fs::read_to_string(&args[3]).unwrap().trim()
        .trim_start_matches('[').trim_end_matches(']').split(',')
        .filter(|value|!value.trim().is_empty()).map(|value|value.trim().parse().unwrap()).collect();
    let first=actual.iter().zip(&reference).position(|(a,b)|a!=b);
    if let Some(index)=first {eprintln!("First mismatch at {index}: native={:?} reference={:?}",
        &actual[index..actual.len().min(index+12)],&reference[index..reference.len().min(index+12)]);}
    assert!(first.is_none() && actual.len()==reference.len(),"native={} reference={}",actual.len(),reference.len());
    println!("{} token identities match the independent reference",actual.len());
}
