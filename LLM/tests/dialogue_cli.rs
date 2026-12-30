//! Verify the actual local process using the same typed protocol as the comparison runner.
use std::io::Write;
use std::process::{Command, Stdio};

// ------------------------=
// FUNC: framed_session
// DESC: Exercise numeric results, generated tokens, per-turn routing and reset across one process.
// ------------------=
#[test]
fn framed_session() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_orbit"))
        .args(["--frames", "dense"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(
        b"Explain a stack\nGive me an example\n10 + 6\nDouble it\nCall me Sam\n/reset\nWhat is my name?\n",
    ).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let mut data = &output.stdout[..];
    for (source, expected) in [
        (1, None),
        (1, None),
        (3, Some(16)),
        (3, Some(32)),
        (2, None),
        (6, None),
        (5, None),
    ] {
        let (header, payload) = data.split_at(64);
        let fields: Vec<_> = header
            .chunks_exact(8)
            .map(|v| u64::from_le_bytes(v.try_into().unwrap()))
            .collect();
        let (reply, rest) = payload.split_at(fields[4] as usize);
        data = rest;
        assert_eq!(fields[3], 1);
        assert_eq!(fields[5], source);
        assert_eq!(fields[2] > 0, source == 1);
        assert_eq!(fields[7], 0);
        assert_eq!(reply.is_empty(), source == 6);
        if let Some(n) = expected {
            assert_eq!(std::str::from_utf8(reply).unwrap().parse::<i64>(), Ok(n));
        }
    }
    assert!(data.is_empty());
}

// ------------------------=
// FUNC: refuse_invalid_bank
// DESC: Explicit selection of a non-bank must fail before generating an answer or falling back.
// ------------------=
#[test]
fn refuse_invalid_bank() {
    let output = Command::new(env!("CARGO_BIN_EXE_orbit"))
        .env("ORBIT_BANK", env!("CARGO_BIN_EXE_orbit"))
        .args(["--core", "hello"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
}

// ------------------------=
// FUNC: independent_neural_histories
// DESC: Require different model IDs from identical final inputs and no memory or tool dispatch.
// ------------------=
#[test]
fn independent_neural_histories() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_orbit"))
        .args(["--frames", "general"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    for color in ["green", "blue"] {
        writeln!(
            input,
            "/reset\nThe door is red.\nActually it is {color}.\nWhat color is the door?"
        )
        .unwrap();
    }
    drop(input);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let mut data = &output.stdout[..];
    let mut classes = Vec::new();
    for turn in 0..8 {
        let (header, payload) = data.split_at(64);
        let fields: Vec<_> = header
            .chunks_exact(8)
            .map(|v| u64::from_le_bytes(v.try_into().unwrap()))
            .collect();
        data = &payload[fields[4] as usize..];
        assert!(matches!(fields[5], 0 | 6));
        if turn % 4 == 3 {
            assert_eq!(fields[3], 1);
            assert_eq!(fields[5], 0);
            assert!(fields[6] > 0);
            classes.push(fields[6]);
        }
    }
    assert_ne!(classes[0], classes[1]);
    assert!(data.is_empty());
}

// ------------------------=
// FUNC: incompatible_general_bank
// DESC: Require a failed process and no frames when an invalid general bank is supplied.
// ------------------=
#[test]
fn incompatible_general_bank() {
    let output = Command::new(env!("CARGO_BIN_EXE_orbit"))
        .env("ORBIT_GENERAL_BANK", env!("CARGO_BIN_EXE_orbit"))
        .args(["--general-core", "hello"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
}
