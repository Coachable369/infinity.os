//! One thread, greedy token selection, cold context per prompt, no system guidance.
#[path = "../../kernel/runtime/ai/qwen/mod.rs"]
#[allow(dead_code, unused_imports, unused_variables)]
mod qwen;
use infinity_ariaes::{ariaes, specialist::Core};
use qwen::{gguf, tokenizer, transformer as tr};
use sha2::{Digest, Sha256};
use std::{
    io::{self, BufRead, Write},
    time::Instant,
};
const LIMIT: usize = 40;

// ------------------------=
// FUNC: record
// DESC: Return typed timings, output lengths and completion status separately from reply bytes.
// ------------------=
fn record(start: Instant, first: u64, tokens: usize, done: bool, bytes: &[u8]) {
    let elapsed = start.elapsed().as_nanos() as u64;
    let mut out = io::stdout().lock();
    for n in [
        first,
        elapsed,
        tokens as u64,
        done as u64,
        bytes.len() as u64,
    ] {
        out.write_all(&n.to_le_bytes()).unwrap();
    }
    out.write_all(bytes).unwrap();
    out.flush().unwrap();
}

// ------------------------=
// FUNC: hermes
// DESC: Drive the production transformer with Hermes ChatML, a bounded KV arena and no helper threads.
// ------------------=
fn hermes(dialogue: bool) {
    let mode = std::env::args().nth(1).unwrap();
    let timed = mode == "coding";
    let choices = timed || matches!(mode.as_str(), "choices" | "tokenize" | "turns" | "digits");
    let weights = std::fs::read("model-cache/Hermes-3-Llama-3.2-3B.Q4_K_M.gguf").unwrap();
    assert_eq!(
        Sha256::digest(&weights)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>(),
        "91776fe0f6cd7483d9d5e06162fdd1f8f0262c15ced269791b4d96a655e8a5a2"
    );
    let m = gguf::Model::parse(&weights).unwrap();
    let entries = |name: &[u8]| {
        let mut v = m.metadata(name).unwrap().1;
        assert_eq!(v.u32().unwrap(), 8);
        vec![tokenizer::EMPTY; v.u64().unwrap() as usize]
    };
    let mut vocab = entries(b"tokenizer.ggml.tokens");
    let mut merges = entries(b"tokenizer.ggml.merges");
    let tok = tokenizer::Tokenizer::load(m, &mut vocab, &mut merges).unwrap();
    let mut kv = vec![0.; 28 * 1024 * 2 * 512];
    let mut work = vec![0.; tr::WORK_FLOATS];
    let mut engine =
        tr::Engine::new(tr::Weights::load_hermes(m).unwrap(), &mut kv, &mut work).unwrap();
    let begin = tok.special(b"<|im_start|>").unwrap();
    let end = tok.special(b"<|im_end|>").unwrap();
    let mut history = Vec::new();
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let start = Instant::now();
        engine.reset();
        if dialogue && line == "/reset" {
            history.clear();
            record(start, 0, 0, true, &[]);
            continue;
        }
        let mut ids = history.clone();
        ids.push(begin);
        let mut buf = [0; 512];
        // An assessment may include prior user turns with a fixed neutral acknowledgement.
        let mut line = line.as_str();
        if mode == "turns" || mode == "digits" {
            while let Some((prior, tail)) = line.split_once('\t') {
                for (text, control) in [
                    (format!("user\n{prior}"), end),
                    ("\n".into(), begin),
                    ("assistant\nOK".into(), end),
                    ("\n".into(), begin),
                ] {
                    let n = tok.encode(&text, &mut buf).unwrap();
                    ids.extend_from_slice(&buf[..n]);
                    ids.push(control);
                }
                line = tail;
            }
        }
        for (text, special) in [
            (format!("user\n{line}"), Some(end)),
            ("\n".into(), Some(begin)),
            ("assistant\n".into(), None),
        ] {
            let n = tok.encode(&text, &mut buf).unwrap();
            ids.extend_from_slice(&buf[..n]);
            if let Some(s) = special {
                ids.push(s);
            }
        }
        assert!(ids.len() + LIMIT <= 512);
        if choices {
            let mut labels = [0; 4];
            for (i, label) in ["A", "B", "C", "D"].iter().enumerate() {
                assert_eq!(tok.encode(label, &mut buf).unwrap(), 1);
                labels[i] = buf[0];
            }
            if mode == "digits" {
                let mut digits = [0; 10];
                for (i, v) in digits.iter_mut().enumerate() {
                    assert_eq!(tok.encode(&i.to_string(), &mut buf).unwrap(), 1);
                    *v = buf[0];
                }
                println!("{:?}", [digits.to_vec(), ids].concat());
            } else if mode == "turns" {
                assert_eq!(tok.encode("E", &mut buf).unwrap(), 1);
                println!("{:?}", [labels.to_vec(), vec![buf[0]], ids].concat());
            } else if mode == "tokenize" {
                println!("{:?}", [labels.to_vec(), ids].concat());
            } else {
                for (i, id) in ids.iter().enumerate() {
                    let mut status = engine
                        .begin_with_prediction(*id, i + 1 == ids.len())
                        .unwrap();
                    while status == tr::Progress::Working {
                        status = engine.step().unwrap();
                    }
                }
                if timed {
                    let mut scores = [0f32; 9];
                    for (v, c) in scores.iter_mut().zip(b'a'..=b'i') {
                        assert_eq!(tok.encode(&(c as char).to_string(), &mut buf).unwrap(), 1);
                        *v = engine.acceptance_logits()[buf[0] as usize];
                    }
                    let mut out = io::stdout().lock();
                    for v in scores {
                        out.write_all(&v.to_le_bytes()).unwrap();
                    }
                    out.flush().unwrap();
                } else {
                    println!(
                        "{:?}",
                        labels.map(|id| engine.acceptance_logits()[id as usize])
                    );
                }
            }
            continue;
        }
        let mut first = 0;
        let mut out = Vec::new();
        let mut count = 0;
        let mut done = false;
        let mut pos = 0;
        while count < LIMIT {
            let mut progress = engine
                .begin_with_prediction(ids[pos], pos + 1 == ids.len())
                .unwrap();
            while progress == tr::Progress::Working {
                progress = engine.step().unwrap();
            }
            pos += 1;
            match progress {
                tr::Progress::Prefilled => continue,
                tr::Progress::Token(t) => {
                    if t == end || t == 128001 || t == 128009 {
                        done = true;
                        break;
                    }
                    let mut piece = [0; 512];
                    let n = tok.decode(t, &mut piece).unwrap();
                    out.extend_from_slice(&piece[..n]);
                    ids.push(t);
                    count += 1;
                    if first == 0 && n > 0 {
                        first = start.elapsed().as_nanos() as u64;
                    }
                }
                _ => panic!("Unexpected decoder state {progress:?}"),
            }
        }
        if dialogue {
            ids.push(end);
            let n = tok.encode("\n", &mut buf).unwrap();
            ids.extend_from_slice(&buf[..n]);
            history = ids;
        }
        record(start, first, count, done, &out);
    }
}

// ------------------------=
// FUNC: small
// DESC: Measure both Ariaes models with the same token limit, without executing any generated text.
// ------------------=
fn small(use_core: bool, guided: bool, limit: usize) {
    let weights = use_core.then(|| {
        std::fs::read(std::env::var("ARIAES_CORE").expect("set ARIAES_CORE to core.bin")).unwrap()
    });
    let core = weights.as_ref().map(|w| {
        let encoded =
            std::env::var("ARIAES_SHA256").expect("set ARIAES_SHA256 to the training digest");
        Core::from_hex(w, &encoded).expect("incompatible or damaged Core bank")
    });
    let m = ariaes::Model::load(ariaes::MODEL).unwrap();
    let mut state = ariaes::State::new();
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let start = Instant::now();
        let (mut first, mut count, mut done) = (0, 0, false);
        let original = line.as_bytes();
        let prompt = if guided {
            infinity_ariaes::anchors::anchor(original).unwrap_or(original)
        } else {
            original
        };
        let start_result = match &core {
            Some(c) => c.start(&mut state, prompt),
            None => m.start(&mut state, prompt, false),
        };
        if start_result.is_ok() {
            while count < limit {
                let before = state.text().len();
                let result = match &core {
                    Some(c) if guided => c.adaptive_step(&mut state).map(|(p, _)| p),
                    Some(c) => c.step(&mut state).map(|(p, _)| p),
                    None => m.step(&mut state),
                };
                match result {
                    Ok(ariaes::Progress::Working) => {
                        if state.text().len() > before {
                            count += 1;
                            if first == 0 {
                                first = start.elapsed().as_nanos() as u64;
                            }
                        }
                    }
                    Ok(ariaes::Progress::Text) => {
                        done = true;
                        break;
                    }
                    _ => break,
                }
            }
        }
        record(start, first, count, done, state.text());
    }
}

// ------------------------=
// FUNC: main
// DESC: Select one engine per process so peak memory remains attributable.
// ------------------=
fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("hermes" | "choices" | "tokenize" | "turns" | "digits" | "coding") => hermes(false),
        Some("hermes-chat") => hermes(true),
        Some("small") => small(false, false, LIMIT),
        Some("core") => small(true, false, LIMIT),
        Some("check-core") => small(true, false, 112),
        Some("check-small") => small(false, false, 112),
        Some("check-guided") => small(true, true, 112),
        Some("check-guided-base") => small(false, true, 112),
        Some("guided") => small(true, true, LIMIT),
        _ => panic!("unknown engine"),
    }
}
