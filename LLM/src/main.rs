//! Development driver for the exact allocation-free decoder embedded by InfinityOS.
use infinity_ariaes::ariaes::{Model, Progress, State, MODEL, SIDE};
use std::io::{self, BufRead, Write};

#[path = "../../kernel/runtime/ai/image_service.rs"]
#[allow(dead_code)]
mod service;

// ------------------------=
// FUNC: generate
// DESC: Execute the same bounded service slices as the OS and return only a complete result.
// ------------------=
fn generate(model: &Model, state: &mut State, draw: bool, input: &[u8]) -> Result<Vec<u8>, String> {
    model
        .start(state, input, draw)
        .map_err(|e| format!("{e:?}"))?;
    loop {
        match model.step(state).map_err(|e| format!("{e:?}"))? {
            Progress::Working => {}
            Progress::Text => return Ok(state.text().to_vec()),
            Progress::Image => {
                let mut png = vec![0; 63 + SIDE * (SIDE * 3 + 6)];
                let image = service::Image {
                    width: SIDE as u32,
                    height: SIDE as u32,
                    bytes: state.pixels(),
                };
                let size = service::Format::Png
                    .encode(image, &mut png)
                    .map_err(|e| format!("{e:?}"))?;
                png.truncate(size);
                return Ok(png);
            }
        }
    }
}

// ------------------------=
// FUNC: run_core
// DESC: Load one resident Core bank for independent, opt-in command-line requests.
// ------------------=
fn run_core(args: &[String]) -> Result<(), String> {
    use infinity_ariaes::specialist::{Core, SIZE};
    let path = std::env::var_os("ARIAES_CORE").ok_or("set ARIAES_CORE to core.bin")?;
    let hash = std::env::var("ARIAES_SHA256")
        .map_err(|_| "set ARIAES_SHA256 to the trusted training digest")?;
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    if file.metadata().map_err(|e| e.to_string())?.len() != SIZE as u64 {
        return Err("wrong Core bank size".into());
    }
    let mut weights = vec![0; SIZE];
    std::io::Read::read_exact(&mut &file, &mut weights).map_err(|e| e.to_string())?;
    let core = Core::from_hex(&weights, &hash).map_err(|_| "incompatible or damaged Core bank")?;
    let mut state = State::new();
    let mut answer = |input: &str| -> Result<(), String> {
        core.start_guided(&mut state, input.as_bytes())
            .map_err(|e| format!("{e:?}"))?;
        loop {
            match core
                .adaptive_step(&mut state)
                .map_err(|e| format!("{e:?}"))?
                .0
            {
                Progress::Working => continue,
                Progress::Text => {
                    let mut out = io::stdout().lock();
                    return out
                        .write_all(state.text())
                        .and_then(|_| out.write_all(b"\n"))
                        .map_err(|e| e.to_string());
                }
                Progress::Image => return Err("unexpected image".into()),
            }
        }
    };
    if !args.is_empty() {
        return answer(&args.join(" "));
    }
    for line in io::stdin().lock().lines() {
        let input = line.map_err(|e| e.to_string())?;
        if let Err(e) = answer(&input) {
            eprintln!("Ariaes Core declined this request ({e}).");
        }
    }
    Ok(())
}

// ------------------------=
// FUNC: main
// DESC: Provide interactive single requests or a binary, length-framed validation stream.
// ------------------=
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|s| s == "--core") {
        return run_core(&args[1..]);
    }
    let model = Model::load(MODEL).map_err(|e| format!("{e:?}"))?;
    let mut state = State::new();
    if args.first().is_some_and(|s| s == "--batch") {
        let mut stream = io::stdout().lock();
        stream
            .write_all(&(std::mem::size_of::<State>() as u64).to_le_bytes())
            .unwrap();
        stream
            .write_all(&(std::mem::size_of::<Model>() as u64).to_le_bytes())
            .unwrap();
        stream.write_all(MODEL).unwrap();
        for line in io::stdin().lock().lines() {
            let line = line.map_err(|e| e.to_string())?;
            let (mode, text) = line.split_once('\t').ok_or("missing mode")?;
            let begin = std::time::Instant::now();
            let result = generate(&model, &mut state, mode == "image", text.as_bytes());
            let nanos = begin.elapsed().as_nanos() as u64;
            let bytes = result.unwrap_or_default();
            stream
                .write_all(&(bytes.len() as u32).to_le_bytes())
                .unwrap();
            stream.write_all(&nanos.to_le_bytes()).unwrap();
            stream.write_all(&bytes).unwrap();
        }
        return Ok(());
    }
    let draw = args.first().is_some_and(|s| s == "--draw");
    if args.len() <= if draw { 2 } else { 0 } {
        return Err("usage: infinity-ariaes [--draw NEW.png] PROMPT".into());
    }
    let prompt = args[if draw { 2 } else { 0 }..].join(" ");
    let bytes = generate(&model, &mut state, draw, prompt.as_bytes())?;
    if draw {
        let mut out = std::fs::File::create_new(&args[1]).map_err(|e| e.to_string())?;
        out.write_all(&bytes).map_err(|e| e.to_string())?;
    } else {
        println!("{}", std::str::from_utf8(&bytes).unwrap());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use infinity_ariaes::ariaes::Error;
    #[test]
    // ------------------------=
    // FUNC: malformed
    // DESC: Reject damaged geometry, scale values, trailing payloads and incomplete exports.
    // ------------------=
    fn malformed() {
        for n in [0, 8, 32, 10000, MODEL.len() - 1] {
            assert!(Model::load(&MODEL[..n]).is_err());
        }
        let mut bytes = MODEL.to_vec();
        bytes.push(5);
        assert!(Model::load(&bytes).is_err());
        bytes.pop();
        bytes[12] = 0;
        assert!(Model::load(&bytes).is_err());
        bytes[12] = MODEL[12];
        let mut at = 32;
        for _ in 0..u32::from_le_bytes(bytes[8..12].try_into().unwrap()) {
            at += 1 + bytes[at] as usize;
        }
        bytes[at..at + 4].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(Model::load(&bytes).is_err());
    }
    #[test]
    // ------------------------=
    // FUNC: session_isolation
    // DESC: Ensure cancellation wipes state and neither a previous request nor invalid input can resume.
    // ------------------=
    fn session_isolation() {
        let model = Model::load(MODEL).unwrap();
        let mut state = State::new();
        let a = generate(&model, &mut state, false, b"hello").unwrap();
        assert!(!a.is_empty());
        assert_eq!(model.step(&mut state), Err(Error::Incomplete));
        let image = generate(&model, &mut state, true, b"a blue circle").unwrap();
        assert!(image.len() > SIDE * SIDE * 3);
        state.reset();
        assert!(state.text().is_empty() && state.pixels().iter().all(|b| *b == 0));
        assert_eq!(model.start(&mut state, b"", false), Err(Error::Empty));
        assert_eq!(
            model.start(&mut state, b"\xff", false),
            Err(Error::Unsupported)
        );
        assert_eq!(
            model.start(&mut state, &[b'1'; 513], false),
            Err(Error::TooLong)
        );
        assert_eq!(
            model.start(&mut state, &[b'1'; 120], false),
            Err(Error::TooLong)
        );
        assert_eq!(a, generate(&model, &mut state, false, b"HELLO!").unwrap());
        assert!(std::mem::size_of::<State>() < 360 * 1024);
    }
}
