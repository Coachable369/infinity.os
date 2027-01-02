//! Resident binary research adapter. No text execution, writes to model files, or retained user state.
use infinity_ariaes::{ariaes::State, specialist::Core};
use std::io::{self, Read, Write};

// ------------------------=
// FUNC: main
// DESC: Verify the paired bank once and serve length-bounded state and residual requests.
// ------------------=
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [model, file, digest] = args.as_slice() else {
        return Err("invalid arguments".into());
    };
    let base = std::fs::read(model)?;
    let weights = std::fs::read(file)?;
    let mut hash = [0u8; 32];
    if digest.len() != 64 || !digest.is_ascii() {
        return Err("invalid hash".into());
    }
    for (i, v) in hash.iter_mut().enumerate() {
        *v = u8::from_str_radix(&digest[i * 2..i * 2 + 2], 16)?;
    }
    let core = Core::paired(&base, &weights, &hash).map_err(|_| "invalid bank")?;
    let mut s = State::new();
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    output.write_all(&[1])?;
    output.flush()?;
    let mut tag = [0; 2];
    while input.read_exact(&mut tag).is_ok() {
        let code = u16::from_le_bytes(tag);
        let mut bytes = [0u8; 512];
        let proposal = if code & 0x8000 != 0 {
            let n = usize::from(code & 0x7fff);
            if n > bytes.len() {
                return Err("input quota".into());
            }
            input.read_exact(&mut bytes[..n])?;
            core.fabric_state(&mut s, &bytes[..n])
        } else {
            input.read_exact(&mut bytes)?;
            let mut x = core::array::from_fn(|i| {
                f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap())
            });
            core.fabric_apply(usize::from(code), &mut x).ok().map(|_| x)
        };
        if let Some(x) = proposal {
            for (slot, v) in bytes.chunks_exact_mut(4).zip(x) {
                slot.copy_from_slice(&v.to_le_bytes());
            }
            output.write_all(&[1])?;
            output.write_all(&bytes)?;
        } else {
            output.write_all(&[0])?;
        }
        output.flush()?;
    }
    Ok(())
}
