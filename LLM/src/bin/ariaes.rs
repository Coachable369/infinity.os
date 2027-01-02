//! Native development CLI for macOS. Models and session data stay in process RAM.
use infinity_ariaes::{
    dialogue::{infer, Engine, Session, Source, WEIGHTS},
    general::{self, Conversation},
    horizon::Horizon,
    ariaes::{Model, State, MODEL},
    specialist::{Core, SIZE},
};
use std::{
    io::{self, BufRead, IsTerminal, Read, Write},
    path::PathBuf,
    time::Instant,
};

// ------------------------=
// FUNC: bank_path
// DESC: Locate the local versioned specialist bank or a caller-specified replacement.
// ------------------=
fn bank_path(general: bool) -> PathBuf {
    if general {
        return std::env::var_os("ARIAES_GENERAL_BANK")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("runs")
                    .join(include_str!("../../artifacts/general/bank.id").trim())
                    .join("core.bin")
            });
    }
    std::env::var_os("ARIAES_BANK")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("runs/20261230T204034677783Z-68115/core.bin")
        })
}

// ------------------------=
// FUNC: bank
// DESC: Fail closed on a missing, corrupt or mismatched explicit selection.
// ------------------=
fn bank(general: bool, cognitive: bool, recall: bool) -> Result<Vec<u8>, String> {
    let path = if cognitive || recall {
        let (variable, id) = if recall {
            (
                "ARIAES_RECALL_BANK",
                include_str!("../../artifacts/recall/bank.id"),
            )
        } else {
            (
                "ARIAES_COGNITIVE_BANK",
                include_str!("../../artifacts/cognition/bank.id"),
            )
        };
        std::env::var_os(variable)
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("runs")
                    .join(id.trim())
                    .join("core.bin")
            })
    } else {
        bank_path(general)
    };
    let mut file = std::fs::File::open(&path).map_err(|e| {
        format!(
            "{}: {e}. Use {} without a specialist bank.",
            path.display(),
            if recall {
                "--recall-dense"
            } else if cognitive {
                "--cognitive-dense"
            } else if general {
                "--general"
            } else {
                "--dense"
            }
        )
    })?;
    if file.metadata().map_err(|e| e.to_string())?.len() != SIZE as u64 {
        return Err("wrong bank size".into());
    }
    let mut data = vec![0; SIZE];
    file.read_exact(&mut data).map_err(|e| e.to_string())?;
    Ok(data)
}

// ------------------------=
// FUNC: main
// DESC: Serve independent requests or one local session, with a binary protocol for the benchmark.
// ------------------=
fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1).peekable();
    let mut chat = false;
    let (mut mode, mut frames, mut stats) = ("auto".to_string(), false, false);
    while let Some(option) = args.peek() {
        match option.as_str() {
            "--help" | "-h" => {
                println!("ariaes [--recall | --recall-dense | --cognitive | --cognitive-dense | --relations | --relations-core | --horizon | --horizon-core | --general | --general-core | --single | --single-core] [--stats] [QUESTION]\nAdd --conversation to --promoted for bounded in-memory follow-ups.\n--recall uses the latest sequence and vocabulary checkpoint. --cognitive uses the previous 500M model without tools or session memory. --cognitive-dense omits the bank.\n--relations adds local word relations, logic and integer tracing to Horizon. --horizon adds a CPU language router, recurrent digits and 16-turn context. --general keeps two user turns in RAM. --single sends an independent prompt. Add -core to use the new local specialist bank.\nPrevious models: ariaes [--core | --dense | --raw | --raw-core | --original] [--stats] [QUESTION]\nNo question starts a local chat. /reset clears context. /quit exits.\n--dense skips the expert bank. --raw, --raw-core and --original disable conversation tools.\nUse LLM/ariaes bench [--hermes] [--rounds N] to measure performance and quality.");
                return Ok(());
            }
            "--relations" | "--relations-core" | "--horizon" | "--horizon-core" | "--general"
            | "--general-core" | "--single" | "--single-core" | "--dense" | "--core" | "--raw"
            | "--raw-core" | "--original" | "--cognitive" | "--cognitive-dense" | "--recall"
            | "--recall-dense" => mode = option[2..].to_string(),
            "--stats" => stats = true,
            "--conversation" => chat = true,
            "--frames" => {
                frames = true;
                args.next();
                mode = args.next().ok_or("missing engine")?;
                continue;
            }
            "--" => {
                args.next();
                break;
            }
            _ => break,
        }
        args.next();
    }
    let prompt = args.collect::<Vec<_>>().join(" ");
    if frames && mode == "recall-chat" {
        chat = true;
        mode = "recall".into();
    }
    if chat && mode != "recall" {
        return Err("Use --promoted --conversation or --version VERSION --conversation".into());
    }
    if mode == "auto" {
        mode = if std::env::var_os("ARIAES_BANK").is_none() && !bank_path(false).exists() {
            eprintln!("Local Core bank absent. Using the compact dialogue model (--dense).");
            "dense".into()
        } else {
            "core".into()
        };
    }
    if frames && mode == "relation-support" {
        let mut output = io::stdout().lock();
        for line in io::stdin().lock().lines() {
            let line = line.map_err(|e| e.to_string())?;
            let stem = line
                .strip_suffix(" A) Yes B) No. Answer A or B.")
                .unwrap_or(&line);
            let support = infinity_ariaes::evidence::evidence(stem).unwrap_or(0);
            output
                .write_all(&support.to_le_bytes())
                .map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    let binary = frames && mode == "evidence";
    if binary {
        mode = "relations-core".into();
    }
    let ab = frames
        && matches!(
            mode.as_str(),
            "cognitive-ab" | "cognitive-dense-ab" | "recall-ab" | "recall-dense-ab"
        );
    if ab && !prompt.is_empty() {
        return Err("binary trials require stdin".into());
    }
    if ab {
        mode.truncate(mode.len() - 3);
    }
    let cognitive = matches!(mode.as_str(), "cognitive" | "cognitive-dense");
    let recall = matches!(mode.as_str(), "recall" | "recall-dense");
    if cognitive || recall {
        mode = if mode == "cognitive" || mode == "recall" {
            "single-core"
        } else {
            "single"
        }
        .into();
    }
    let general = matches!(
        mode.as_str(),
        "relations"
            | "relations-core"
            | "horizon"
            | "horizon-core"
            | "general"
            | "general-core"
            | "single"
            | "single-core"
    );
    let external;
    let base: &[u8] =
        if recall && mode == "single-core" && std::env::var_os("ARIAES_RECALL_MODEL").is_some() {
            external = std::fs::read(std::env::var_os("ARIAES_RECALL_MODEL").unwrap())
                .map_err(|e| e.to_string())?;
            &external
        } else if recall {
            include_bytes!("../../artifacts/recall/ariaes.bin")
        } else if cognitive {
            include_bytes!("../../artifacts/cognition/ariaes.bin")
        } else if general {
            general::WEIGHTS
        } else {
            WEIGHTS
        };
    let data = if matches!(
        mode.as_str(),
        "core" | "raw-core" | "relations-core" | "horizon-core" | "general-core" | "single-core"
    ) {
        bank(general, cognitive, recall)?
    } else {
        Vec::new()
    };
    let engine = match mode.as_str() {
        "original" => Engine::Original(Model::load(MODEL).map_err(|_| "invalid original model")?),
        "relations" | "horizon" | "general" | "single" | "dense" | "raw" => {
            Engine::Dense(Model::load(base).map_err(|_| "invalid dialogue model")?)
        }
        "relations-core" | "horizon-core" | "general-core" | "single-core" | "core"
        | "raw-core" => {
            let hash = if recall {
                std::env::var("ARIAES_RECALL_SHA256").unwrap_or_else(|_| {
                    include_str!("../../artifacts/recall/core.sha256")
                        .trim()
                        .to_owned()
                })
            } else if cognitive {
                include_str!("../../artifacts/cognition/core.sha256")
                    .trim()
                    .to_owned()
            } else if general {
                std::env::var("ARIAES_GENERAL_SHA256").unwrap_or_else(|_| {
                    include_str!("../../artifacts/general/core.sha256")
                        .trim()
                        .to_owned()
                })
            } else {
                std::env::var("ARIAES_BANK_SHA256").unwrap_or_else(|_| {
                    include_str!("../../artifacts/dialogue/core.sha256")
                        .trim()
                        .to_owned()
                })
            };
            if hash.len() != 64 || !hash.is_ascii() {
                return Err("invalid digest".into());
            }
            let mut digest = [0; 32];
            for (i, v) in digest.iter_mut().enumerate() {
                *v = u8::from_str_radix(&hash[i * 2..i * 2 + 2], 16)
                    .map_err(|_| "invalid digest")?;
            }
            Engine::Sparse(
                Core::paired(base, &data, &digest)
                    .map_err(|_| "damaged or mismatched expert bank")?,
            )
        }
        _ => return Err("unknown engine".into()),
    };
    let mut state = State::new();
    let mut session = Session::default();
    let mut horizon = Horizon::default();
    let mut conversation = Conversation::default();
    let terminal = io::stdin().is_terminal() && prompt.is_empty() && !frames;
    if terminal {
        let name = if chat {
            "conversation"
        } else if recall && mode == "single-core" {
            "recall"
        } else if recall {
            "recall-dense"
        } else if cognitive && mode == "single-core" {
            "cognitive"
        } else if cognitive {
            "cognitive-dense"
        } else {
            &mode
        };
        println!("Ariaes · {name} · CPU only\n/reset clears this conversation   /quit exits");
    }
    let mut input = io::stdin().lock();
    loop {
        let mut line = String::new();
        if prompt.is_empty() {
            if terminal {
                print!("You › ");
                io::stdout().flush().map_err(|e| e.to_string())?;
            }
            if input.read_line(&mut line).map_err(|e| e.to_string())? == 0 {
                break;
            }
        } else {
            line.push_str(&prompt);
        }
        let q = line.trim();
        if q == "/quit" && !frames {
            break;
        }
        let start = Instant::now();
        if ab {
            let value = match engine.label_margin(&mut state, q.as_bytes(), [b"A", b"B"]) {
                Ok(v) => v,
                Err(
                    infinity_ariaes::ariaes::Error::Unsupported
                    | infinity_ariaes::ariaes::Error::TooLong,
                ) => 0.,
                Err(_) => return Err("invalid binary trial".into()),
            };
            io::stdout()
                .write_all(&value.to_le_bytes())
                .map_err(|e| e.to_string())?;
            continue;
        }
        let reset = q == "/reset";
        let reply = if reset {
            session.reset(&mut state);
            horizon.reset(&mut state);
            conversation.reset(&mut state);
            None
        } else if chat {
            session.turn(&engine, &mut state, q).ok()
        } else if matches!(mode.as_str(), "relations" | "relations-core") {
            horizon.reason(&engine, &mut state, q).ok()
        } else if matches!(mode.as_str(), "horizon" | "horizon-core") {
            horizon.turn(&engine, &mut state, q).ok()
        } else if matches!(mode.as_str(), "general" | "general-core") {
            conversation.turn(&engine, &mut state, q).ok()
        } else if matches!(
            mode.as_str(),
            "original" | "raw" | "raw-core" | "single" | "single-core"
        ) {
            infer(&engine, &mut state, q).ok()
        } else {
            session.turn(&engine, &mut state, q).ok()
        };
        if binary {
            // Each decision is a separate trial. No other question or outcome is in context.
            let value = q.strip_suffix(" A) Yes B) No. Answer A or B.").unwrap_or(q);
            let support = match reply.as_ref().map(|r| (r.source, r.text.trim())) {
                Some((Source::Relation, "A" | "B")) => {
                    infinity_ariaes::evidence::evidence(value).unwrap_or(0)
                }
                Some((_, "A" | "Yes" | "yes")) => 1,
                Some((_, "B" | "No" | "no")) => -1,
                _ => 0,
            };
            io::stdout()
                .write_all(&support.to_le_bytes())
                .map_err(|e| e.to_string())?;
            horizon.reset(&mut state);
            continue;
        }
        let ns = start.elapsed().as_nanos() as u64;
        if frames {
            let text = reply.as_ref().map_or("", |r| r.text.as_str());
            let source = reply.as_ref().map_or(6, |r| match r.source {
                Source::Neural => 0,
                Source::Context => 1,
                Source::Memory => 2,
                Source::Arithmetic => 3,
                Source::Comparison => 4,
                Source::Clarification => 5,
                Source::Code => 7,
                Source::Digit => 8,
                Source::Routed => 9,
                Source::Relation => 10,
            });
            let mut out = io::stdout().lock();
            for v in [
                0,
                ns,
                reply.as_ref().map_or(0, |r| r.tokens as u64),
                u64::from(reset || reply.is_some()),
                text.len() as u64,
                source,
                state.class_id().unwrap_or(0) as u64,
                reply.as_ref().map_or(0, |r| r.routes as u64),
            ] {
                out.write_all(&v.to_le_bytes()).map_err(|e| e.to_string())?;
            }
            out.write_all(text.as_bytes())
                .and_then(|_| out.flush())
                .map_err(|e| e.to_string())?;
        } else if reset {
            if terminal {
                println!("Conversation cleared.");
            }
        } else if let Some(r) = reply {
            if terminal {
                print!("Ariaes › ");
            }
            println!("{}", r.text);
            if stats {
                eprintln!(
                    "{:?} · {:.3} ms · {} model tokens · {} expert calls",
                    r.source,
                    ns as f64 / 1e6,
                    r.tokens,
                    r.routes
                );
            }
        } else if !prompt.is_empty() {
            return Err(
                "Ariaes could not answer confidently. Try a shorter or more specific question."
                    .into(),
            );
        } else {
            println!("I couldn't answer that confidently. Could you rephrase it?");
        }
        if !prompt.is_empty() {
            break;
        }
    }
    Ok(())
}
