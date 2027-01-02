//! Host probe transport. Only the evaluator sees labels, scoring rules or reference populations.
use infinity_ariaes::{
    dialogue::Engine,
    ariaes::{Error, State},
    specialist::Core,
};
use std::io::{self, BufRead, Write};

// ------------------------=
// FUNC: main
// DESC: Stream choice logits for arbitrary explicitly paired checkpoints, never falling back to a default.
// ------------------=
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [model, file, digest, mode] = args.as_slice() else {
        return Err("expected model, bank, sha256 and task".into());
    };
    let base = std::fs::read(model)?;
    let weights = std::fs::read(file)?;
    let mut hash = [0u8; 32];
    if digest.len() != 64 || !digest.is_ascii() {
        return Err("invalid digest".into());
    }
    for (i, v) in hash.iter_mut().enumerate() {
        *v = u8::from_str_radix(&digest[i * 2..i * 2 + 2], 16)?;
    }
    let mut core = Core::paired(&base, &weights, &hash).map_err(|_| "bank mismatch")?;
    if mode == "joint" {
        core.enable_joint_views()
            .map_err(|_| "missing view model")?;
    }
    if mode == "dependencies" || mode == "joint" {
        core.enable_dependencies()
            .map_err(|_| "missing intersection route")?;
    }
    if mode == "pixels" {
        use std::io::Read;
        let mut input = io::stdin().lock();
        let mut out = io::BufWriter::new(io::stdout().lock());
        let mut pixels = [0; 196];
        while !input.fill_buf()?.is_empty() {
            input.read_exact(&mut pixels)?;
            for value in core
                .classify_digit(&pixels)
                .ok_or("invalid image or unsupported bank")?
            {
                out.write_all(&value.to_le_bytes())?;
            }
        }
        out.flush()?;
        return Ok(());
    }
    let mut state = State::new();
    let engine = Engine::Sparse(core);
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut scores = [0f32; 10];
        let result = match mode.as_str() {
            "binary" | "dependencies" | "joint" => engine
                .label_margin(&mut state, line.as_bytes(), [b"A", b"B"])
                .map(|v| {
                    scores[0] = v;
                    1
                }),
            "coding" | "memory" => {
                let labels: &[u8] = if mode == "memory" {
                    b"0123456789"
                } else {
                    b"abcdefghi"
                };
                let parts: Vec<_> = line.split('\t').collect();
                if parts.len() != if mode == "memory" { 3 } else { 1 } {
                    return Err("phase count".into());
                }
                let Engine::Sparse(c) = &engine else {
                    unreachable!()
                };
                c.probe(&mut state, &parts, labels, &mut scores[..labels.len()])
                    .map(|_| labels.len())
            }
            _ => return Err("unknown protocol".into()),
        };
        let n = match result {
            Ok(n) => n,
            Err(Error::Unsupported | Error::TooLong) => {
                scores.fill(0.);
                match mode.as_str() {
                    "memory" => 10,
                    "coding" => 9,
                    _ => 1,
                }
            }
            Err(_) => return Err("invalid trial".into()),
        };
        for v in &scores[..n] {
            out.write_all(&v.to_le_bytes())?;
        }
        out.flush()?;
    }
    Ok(())
}
