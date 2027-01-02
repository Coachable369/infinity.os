//! Research-only typed status transport. No question templates, gold labels or score changes.
use infinity_ariaes::{
    dialogue::Engine,
    ariaes::{Error, State},
    relations,
    specialist::Core,
};
use std::io::{self, BufRead, Write};

// ------------------------=
// FUNC: main
// DESC: Preserve error categories erased by the historical zero-margin wire format.
// ------------------=
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [model, bank, digest] = args.as_slice() else {
        return Err("model, bank, digest required".into());
    };
    let (data, weights) = (std::fs::read(model)?, std::fs::read(bank)?);
    let mut hash = [0; 32];
    if digest.len() != 64 || !digest.is_ascii() {
        return Err("digest".into());
    }
    for (i, v) in hash.iter_mut().enumerate() {
        *v = u8::from_str_radix(&digest[2 * i..2 * i + 2], 16)?;
    }
    let mut core = Core::paired(&data, &weights, &hash).map_err(|_| "checkpoint")?;
    core.enable_joint_views().map_err(|_| "views")?;
    core.enable_dependencies().map_err(|_| "dependencies")?;
    let engine = Engine::Sparse(core);
    let mut state = State::new();
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let line = line?;
        let (status, value) = if let Some(q) = line.strip_prefix("calc\t") {
            match relations::solve(q).and_then(|s| s.parse::<i32>().ok()) {
                Some(n) => (3u8, n as f32),
                None => (4, 0.0),
            }
        } else {
            match engine.label_margin(&mut state, line.as_bytes(), [b"A", b"B"]) {
                Ok(m) => (0, m),
                Err(Error::Unsupported) => (1, 0.0),
                Err(Error::TooLong) => (2, 0.0),
                Err(_) => return Err("unexpected inference error".into()),
            }
        };
        out.write_all(&[status])?;
        out.write_all(&value.to_le_bytes())?;
    }
    Ok(())
}
