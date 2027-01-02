//! Run explicitly with ARIAES_CORE and ARIAES_SHA256 set to a trusted CPU training run.
use infinity_ariaes::{
    ariaes::{Error, Progress, State},
    specialist::{Core, EXPERTS},
};
use sha2::{Digest, Sha256};

// ------------------------=
// FUNC: infer
// DESC: Check prefill, expert dispatch and decoder completion as separate state transitions.
// ------------------=
fn infer(model: &Core, state: &mut State, input: &[u8]) -> Vec<usize> {
    model.start(state, input).unwrap();
    let mut routes = Vec::new();
    for _ in 0..112 {
        let (p, r) = model.step(state).unwrap();
        if let Some(id) = r {
            assert!(id < EXPERTS);
            routes.push(id);
        } else {
            assert!(routes.is_empty());
        }
        if p == Progress::Text {
            assert!(!state.text().is_empty());
            assert!(routes.len() > 1);
            assert_eq!(model.step(state), Err(Error::Incomplete));
            return routes;
        }
    }
    panic!("generation exceeded context")
}

// ------------------------=
// FUNC: trained_bank
// DESC: Check actual trained routing, cancellation, input rejection, isolation and payload damage.
// ------------------=
#[test]
#[ignore = "requires a trained Core bank"]
fn trained_bank() {
    let mut b = std::fs::read(std::env::var("ARIAES_CORE").unwrap()).unwrap();
    let hash: [u8; 32] = Sha256::digest(&b).into();
    assert_eq!(
        hash.iter().map(|v| format!("{v:02x}")).collect::<String>(),
        std::env::var("ARIAES_SHA256").unwrap()
    );
    let model = Core::load(&b, &hash).unwrap();
    let mut state = State::new();
    let a = infer(&model, &mut state, b"7 * 8");
    assert_eq!(
        std::str::from_utf8(state.text())
            .unwrap()
            .parse::<i32>()
            .unwrap(),
        56
    );
    assert!(a.windows(2).any(|v| v[0] != v[1]));
    assert_eq!(model.start(&mut state, &[b'a'; 513]), Err(Error::TooLong));
    assert!(state.text().is_empty());
    model.start(&mut state, b"hello").unwrap();
    model.step(&mut state).unwrap();
    state.reset();
    assert_eq!(model.step(&mut state), Err(Error::Incomplete));
    assert_eq!(a, infer(&model, &mut state, b"7 * 8"));
    model.start(&mut state, b"7 * 8").unwrap();
    let mut calls = 0;
    for _ in 0..112 {
        let (stage, route) = model.adaptive_step(&mut state).unwrap();
        calls += usize::from(route.is_some());
        if stage == Progress::Text {
            break;
        }
    }
    assert!(calls < a.len());
    assert_eq!(
        std::str::from_utf8(state.text())
            .unwrap()
            .parse::<i32>()
            .unwrap(),
        56
    );
    assert!(Core::load(&b[..b.len() - 1], &hash).is_err());
    b[500000] ^= 1;
    assert!(Core::load(&b, &hash).is_err());
}
