//! Bounded CPU rank worker. Tab-separated encoded candidates, one private group per line.
use infinity_ariaes::ariaes::{Model, State};
use sha2::{Digest, Sha256};
use std::io::{self, BufRead, Read, Write};
use std::time::Instant;

// ------------------------=
// FUNC: main
// DESC: Validate a quantized backbone and return typed margins, elapsed time and skipped positions.
// ------------------=
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let [path, digest, mode] = args.as_slice() else {
        return Err("expected weights, digest and cache policy".into());
    };
    if !matches!(mode.as_str(), "reuse" | "cold") {
        return Err("invalid cache policy".into());
    }
    let data = std::fs::read(path)?;
    let hash = Sha256::digest(&data);
    if hash.iter().map(|b| format!("{b:02x}")).collect::<String>() != *digest {
        return Err("checkpoint mismatch".into());
    }
    let model = Model::load(&data).map_err(|_| "invalid weights")?;
    let mut state = State::new();
    let mut output = io::stdout().lock();
    let mut reader = io::stdin().lock();
    loop {
        let mut line = Vec::new();
        if reader.by_ref().take(150_000).read_until(b'\n', &mut line)? == 0 {
            break;
        }
        if line.pop() != Some(b'\n') {
            return Err("incomplete group".into());
        }
        let mut inputs = line.split(|&c| c == b'\t').collect::<Vec<_>>();
        let bounds = if inputs[0].starts_with(b"@") {
            let values = std::str::from_utf8(&inputs.remove(0)[1..])?
                .split(',')
                .map(str::parse::<f64>)
                .collect::<Result<Vec<_>, _>>()?;
            if values.len() != inputs.len() + 2
                || values.iter().any(|v| !v.is_finite() || v.abs() > 100.)
                || values[1] < 0.
                || values[2..].windows(2).any(|pair| pair[0] < pair[1])
            {
                return Err("invalid bounds".into());
            }
            Some(values)
        } else {
            None
        };
        let mut scores = vec![0.; inputs.len()];
        let started = Instant::now();
        let mut count = inputs.len();
        let skipped = if let Some(b) = &bounds {
            let mut best = f64::NEG_INFINITY;
            model.rank_until(&mut state, &inputs, mode == "reuse", &mut scores, |i, v| {
                count = i + 1;
                best = best.max(b[i + 2] + b[0] * (f64::from(v) / 2.).tanh());
                // Leave rounding headroom across CPU math libraries, especially for ties.
                count < inputs.len() && b[i + 3] + b[0].abs() + b[1] + 1e-10 < best
            })
        } else {
            model.rank_group(&mut state, &inputs, mode == "reuse", &mut scores)
        }
        .map_err(|_| "invalid candidate")?;
        output.write_all(&(started.elapsed().as_nanos() as u64).to_le_bytes())?;
        output.write_all(&(skipped as u64).to_le_bytes())?;
        if bounds.is_some() {
            output.write_all(&(count as u64).to_le_bytes())?;
        }
        for v in &scores[..count] {
            output.write_all(&v.to_le_bytes())?;
        }
        output.flush()?;
    }
    Ok(())
}
