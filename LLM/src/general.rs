//! Neural conversation with raw user-turn history. No facts, answers, guide or tool dispatch.
use crate::dialogue::{begin, decode, Engine, Reply};
use crate::ariaes::{Error, State};
use alloc::{
    string::{String, ToString},
    vec::Vec,
};

pub const WEIGHTS: &[u8] = include_bytes!("../artifacts/general/ariaes.bin");

#[derive(Default)]
pub struct Conversation {
    previous: Vec<String>,
}

impl Conversation {
    // ------------------------=
    // FUNC: reset
    // DESC: Discard prior utterances and clear model caches at an explicit session boundary.
    // ------------------=
    pub fn reset(&mut self, state: &mut State) {
        self.previous.clear();
        state.reset();
    }

    // ------------------------=
    // FUNC: turn
    // DESC: Replay two bounded prior inputs with the same separator as training. Retry a shorter
    // context only on input rejection, never by selecting between generated answers.
    // ------------------=
    pub fn turn(
        &mut self,
        engine: &Engine,
        state: &mut State,
        prompt: &str,
    ) -> Result<Reply, Error> {
        state.reset();
        if prompt.len() > 512 {
            return Err(Error::TooLong);
        }
        let current = prompt.trim();
        if current.is_empty() || current.bytes().all(|b| b"?!., ".contains(&b)) {
            return Err(Error::Empty);
        }
        if !current.is_ascii() || current.chars().any(char::is_control) {
            return Err(Error::Unsupported);
        }
        let mut inputs: Vec<_> = self.previous.iter().map(String::as_str).collect();
        inputs.push(current);
        let mut start = 0;
        loop {
            let context = inputs[start..].join(" then ");
            match begin(engine, state, &context) {
                Err(Error::TooLong | Error::Unsupported) if start + 1 < inputs.len() => start += 1,
                Ok(()) => break,
                Err(e) => return Err(e),
            }
        }
        // A declined input may still be the premise of the next question.
        self.previous.drain(..start);
        if self.previous.len() == 2 {
            self.previous.remove(0);
        }
        self.previous.push(current.to_string());
        decode(engine, state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ariaes::Model;
    // ------------------------=
    // FUNC: dialogue_boundary
    // DESC: Verify neural correction, class identity, bounded retention and reset without a session helper.
    // ------------------=
    #[test]
    fn dialogue_boundary() {
        let model = Model::load(WEIGHTS).unwrap();
        let mut state = State::new();
        model.start(&mut state, b"blue", false).unwrap();
        let target = state.input_class_id().unwrap();
        let engine = Engine::Dense(model);
        let mut c = Conversation::default();
        let _ = c.turn(&engine, &mut state, "The door is red.");
        let _ = c.turn(&engine, &mut state, "Actually it is blue.");
        let reply = c
            .turn(&engine, &mut state, "What color is the door?")
            .unwrap();
        assert_eq!(reply.tokens, 1);
        assert_eq!(state.class_id(), Some(target));
        assert_eq!(c.previous.len(), 2);
        assert!(matches!(
            c.turn(&engine, &mut state, "???"),
            Err(Error::Empty)
        ));
        assert_eq!(c.previous.len(), 2);
        assert!(matches!(
            c.turn(&engine, &mut state, "qzxvbn hgftrp"),
            Err(Error::Unsupported)
        ));
        assert_eq!(c.previous.len(), 2);
        c.reset(&mut state);
        assert!(state.text().is_empty() && c.previous.is_empty());
    }
}
