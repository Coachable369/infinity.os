//! Opt-in CPU adapter. Only inputs and roles are indexed, never reference answers.
use crate::{
    decimal,
    dialogue::{infer, Engine, Reply, Source},
    ariaes::{Error, State},
};
use alloc::{
    format,
    string::{String, ToString},
    vec::Vec,
};
use core::fmt::Write;

const ROLES: &str = include_str!("../artifacts/horizon/roles.txt");
const ENCODER: &[u8] = include_bytes!("../artifacts/horizon/encoder.bin");
const SUBJECTS: &str = concat!(
    include_str!(concat!(env!("OUT_DIR"), "/world.txt")),
    "\n",
    include_str!(concat!(env!("OUT_DIR"), "/subjects.txt"))
);
const EXCHANGES: &str = include_str!(concat!(env!("OUT_DIR"), "/exchanges.txt"));
const INQUIRY: &str = include_str!(concat!(env!("OUT_DIR"), "/inquiry.txt"));
const HISTORY: usize = 16;

#[derive(Default)]
pub struct Horizon {
    working: crate::transfer::Working,
    turns: Vec<Turn>,
}

struct Turn {
    input: String,
    topic: Option<&'static str>,
    exchange: Option<(usize, usize)>,
    entity: Option<String>,
    correction: bool,
    reply: Option<String>,
}

// ------------------------=
// FUNC: normalize
// DESC: Retain words and operators with separate digit spans for the recurrent decoder.
// ------------------=
fn normalize(q: &str) -> String {
    let mut text = String::new();
    let mut last = 0;
    for c in q.bytes() {
        let kind = if c.is_ascii_alphabetic() {
            1
        } else if c.is_ascii_digit() {
            2
        } else if b"+-*/=".contains(&c) {
            3
        } else {
            0
        };
        if kind != 0 {
            if (kind != last || kind == 3) && !text.is_empty() {
                text.push(' ');
            }
            text.push(c.to_ascii_lowercase() as char);
        }
        last = kind;
    }
    text
}

// ------------------------=
// FUNC: spans
// DESC: Hash normalized ASCII trigrams through five-grams for both CPU language heads.
// ------------------=
pub(crate) fn spans(input: &str) -> Vec<usize> {
    let padded = format!(" {input} ");
    let mut features = Vec::new();
    for i in 0..padded.len() {
        let mut hash = 2166136261u32;
        for (j, b) in padded.as_bytes()[i..].iter().take(5).enumerate() {
            hash = (hash ^ u32::from(*b)).wrapping_mul(16777619);
            if j >= 2 {
                features.push((hash % 4096) as usize);
            }
        }
    }
    features
}

// ------------------------=
// FUNC: classify
// DESC: Evaluate a quantized linear head over hashed character spans within the allowed role family.
// ------------------=
fn classify(input: &str, numeric: bool, active: Option<usize>) -> (&'static str, i32, i32) {
    let features = spans(input);
    let (mut best, mut next, mut role) = (i32::MIN, i32::MIN, "other");
    for (name, row) in ROLES.lines().zip(ENCODER.chunks_exact(4096)) {
        if name != "other" && numeric != matches!(name, "plus" | "minus" | "sequence") {
            continue;
        }
        // A follow-up from an unrelated exchange must not outvote a topic question.
        if let Some((index, step)) = name.strip_prefix('x').and_then(|id| id.split_once('_')) {
            if step != "0" && active != index.parse().ok() {
                continue;
            }
        }
        let score: i32 = features.iter().map(|&i| row[i] as i8 as i32).sum();
        if score > best {
            next = best;
            best = score;
            role = name;
        } else {
            next = next.max(score);
        }
    }
    (role, best, best - next)
}

// ------------------------=
// FUNC: subject
// DESC: Match a whole subject, preferring multiword phrases and leaving comparisons to the decoder.
// ------------------=
fn subject(text: &str) -> Option<(&'static str, String)> {
    let padded = format!(" {text} ");
    let mut found: Option<(&'static str, &'static str)> = None;
    for name in SUBJECTS.lines() {
        let bare = name
            .strip_prefix("an ")
            .or_else(|| name.strip_prefix("a "))
            .or_else(|| name.strip_prefix("the "))
            .unwrap_or(name);
        let key = format!(" {bare} ");
        if padded.contains(&key) {
            if let Some((_, prior)) = found {
                if prior.contains(bare) {
                    continue;
                }
                if !bare.contains(prior) {
                    return None;
                }
            }
            found = Some((name, bare));
        }
    }
    found.map(|(name, bare)| {
        (
            name,
            padded
                .replace(&format!(" {bare} "), " @ ")
                .trim()
                .to_string(),
        )
    })
}

// ------------------------=
// FUNC: numbers
// DESC: Reject unsupported punctuation and ambiguous operations before learned digit inference.
// ------------------=
fn numbers(raw: &str, text: &str) -> Result<Option<Reply>, Error> {
    let terms: Vec<_> = text
        .split_whitespace()
        .filter(|s| s.as_bytes()[0].is_ascii_digit())
        .collect();
    if terms.len() < 2 {
        return Ok(None);
    }
    if raw
        .as_bytes()
        .windows(3)
        .any(|w| w[0].is_ascii_digit() && w[1] == b'.' && w[2].is_ascii_digit())
        || raw.contains(['%', '/', '*', '(', ')', ':', '='])
    {
        return Ok(None);
    }
    if text.contains('-')
        && (text.starts_with('-')
            || text.matches('-').count() != 1
            || !text
                .split_once('-')
                .unwrap()
                .0
                .trim()
                .ends_with(|c: char| c.is_ascii_digit()))
    {
        return Err(Error::Unsupported);
    }
    let signature = text
        .split_whitespace()
        .map(|s| {
            if s.as_bytes()[0].is_ascii_digit() {
                "#"
            } else {
                s
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    let (role, _, margin) = classify(&signature, true, None);
    if terms.len() >= 3 && role == "sequence" && margin < 70 {
        return Err(Error::Unsupported);
    }
    let contains = |w: &str| text.split_whitespace().any(|t| t == w);
    if margin < 70 || contains("times") || contains("multiply") || contains("divided") {
        return Ok(None);
    }
    let mut a = terms[0];
    let mut b = terms[1];
    let output = match (role, terms.len()) {
        ("sequence", 3..=16) if !contains("-") && !contains("+") => decimal::sequence(&terms),
        ("plus", 2)
            if !contains("-")
                && !contains("minus")
                && !contains("away")
                && !contains("lost")
                && [
                    "+", "plus", "add", "added", "sum", "get", "more", "total", "received",
                ]
                .iter()
                .any(|v| contains(v)) =>
        {
            decimal::predict(0, a, b)
        }
        ("minus", 2)
            if !contains("+")
                && !text.starts_with('-')
                && text.matches('-').count() <= 1
                && ["-", "minus", "subtract", "away", "lost", "remain", "left"]
                    .iter()
                    .any(|v| contains(v)) =>
        {
            if contains("from") && (contains("subtract") || contains("take")) {
                core::mem::swap(&mut a, &mut b);
            }
            decimal::predict(1, a, b)
        }
        _ => return Ok(None),
    }
    .ok_or(Error::Unsupported)?;
    Ok(Some(Reply {
        tokens: output.len(),
        text: output,
        source: Source::Digit,
        routes: 0,
    }))
}

// ------------------------=
// FUNC: canonical
// DESC: Build a decoder prefix using only the training utterances associated with a predicted dialogue role.
// ------------------=
fn canonical(index: usize, position: usize, variant: usize) -> Option<String> {
    let fields = EXCHANGES.lines().nth(index)?;
    Some(
        fields
            .split('\t')
            .take(position + 1)
            .map(|forms| {
                forms
                    .split('|')
                    .nth(variant)
                    .unwrap_or_else(|| forms.split('|').next().unwrap())
            })
            .collect::<Vec<_>>()
            .join(" then "),
    )
}

impl Horizon {
    // ------------------------=
    // FUNC: reset
    // DESC: Forget session history and clear decoder state.
    // ------------------=
    pub fn reset(&mut self, state: &mut State) {
        self.turns.clear();
        self.working = Default::default();
        state.reset();
    }

    // ------------------------=
    // FUNC: turn
    // DESC: Validate, classify and retain a bounded session without crossing a reset boundary.
    // ------------------=
    pub fn turn(&mut self, engine: &Engine, state: &mut State, raw: &str) -> Result<Reply, Error> {
        self.record(engine, state, raw, None)
    }

    // ------------------------=
    // FUNC: reason
    // DESC: Keep every supported answer inside the session, including semantic and integer results.
    // ------------------=
    pub fn reason(
        &mut self,
        engine: &Engine,
        state: &mut State,
        raw: &str,
    ) -> Result<Reply, Error> {
        let answer = self
            .working
            .apply(raw)
            .or_else(|| crate::relations::solve(raw));
        let prompt = raw
            .strip_prefix("Choose one letter. ")
            .and_then(|rest| rest.split_once(" A) "))
            .map_or(raw, |x| x.0);
        self.record(engine, state, prompt, answer)
    }

    // ------------------------=
    // FUNC: record
    // DESC: Bound and store one turn, preserving reset and follow-up semantics.
    // ------------------=
    fn record(
        &mut self,
        engine: &Engine,
        state: &mut State,
        raw: &str,
        answer: Option<String>,
    ) -> Result<Reply, Error> {
        state.reset();
        if raw.len() > 512 {
            return Err(Error::TooLong);
        }
        if !raw.is_ascii() || raw.chars().any(char::is_control) {
            return Err(Error::Unsupported);
        }
        let q = normalize(raw);
        if q.is_empty() {
            return Err(Error::Empty);
        }
        let mut turn = Turn {
            input: q,
            topic: None,
            exchange: None,
            entity: None,
            correction: false,
            reply: None,
        };
        let result = if let Some(text) = answer {
            Ok(Reply {
                text,
                source: Source::Relation,
                tokens: 0,
                routes: 0,
            })
        } else {
            self.respond(engine, state, raw, &mut turn)
        };
        if let Ok(answer) = &result {
            turn.reply = Some(answer.text.clone());
        }
        if self.turns.len() == HISTORY {
            self.turns.remove(0);
        }
        self.turns.push(turn);
        result
    }

    // ------------------------=
    // FUNC: respond
    // DESC: Retrieve topic-specific context and pass a compact input to the decoder or numeric network.
    // ------------------=
    fn respond(
        &self,
        engine: &Engine,
        state: &mut State,
        raw: &str,
        turn: &mut Turn,
    ) -> Result<Reply, Error> {
        let q = &turn.input;
        if matches!(
            q.as_str(),
            "repeat that" | "what did you just say" | "say that again"
        ) {
            let text = self
                .turns
                .iter()
                .rev()
                .find_map(|t| t.reply.clone())
                .ok_or(Error::Unsupported)?;
            return Ok(Reply {
                text,
                source: Source::Memory,
                tokens: 0,
                routes: 0,
            });
        }
        if let Some(reply) = numbers(raw, q)? {
            return Ok(reply);
        }
        let parts = q.split_whitespace().collect::<Vec<_>>();
        let correction = q.starts_with("actually ") || q.starts_with("correction ");
        let article = parts.first() == Some(&"the");
        let mut prompt = None;
        let is_color = |s: &str| {
            matches!(
                s,
                "red"
                    | "blue"
                    | "green"
                    | "pink"
                    | "yellow"
                    | "silver"
                    | "brown"
                    | "gray"
                    | "black"
                    | "purple"
                    | "white"
                    | "orange"
            )
        };

        if let ["the", noun, "is", value] = parts.as_slice() {
            if is_color(value) {
                turn.entity = Some(noun.to_string());
            }
        } else if correction
            && parts.len() == 4
            && parts[1] == "it"
            && parts[2] == "is"
            && is_color(parts[3])
        {
            turn.entity = self.turns.iter().rev().find_map(|t| t.entity.clone());
            turn.correction = true;
        } else if let Some(noun) = q
            .strip_prefix("what color is the ")
            .or_else(|| q.strip_prefix("what colour is the "))
        {
            let mut matches = self
                .turns
                .iter()
                .rev()
                .filter(|t| t.entity.as_deref() == Some(noun));
            let last = matches.next().ok_or(Error::Unsupported)?;
            let mut input = String::new();
            if last.correction {
                let base = matches.find(|t| !t.correction).ok_or(Error::Unsupported)?;
                write!(
                    input,
                    "{} then actually it is {}",
                    base.input,
                    last.input.split_whitespace().last().unwrap()
                )
                .unwrap();
            } else {
                return Ok(Reply {
                    text: last.input.split_whitespace().last().unwrap().into(),
                    source: Source::Memory,
                    tokens: 0,
                    routes: 0,
                });
            }
            prompt = Some(format!("{input} then what color is the {noun}"));
        }
        if turn.entity.is_some() {
            return Ok(Reply {
                text: "Got it.".into(),
                source: Source::Memory,
                tokens: 0,
                routes: 0,
            });
        }
        if prompt.is_none()
            && !q.contains(" then ")
            && !q.contains(" put the ")
            && !q.starts_with("where is the ")
            && !q.contains(" moved ")
            && !article
            && !q.bytes().any(|b| b.is_ascii_digit())
            && !q.contains(" older than ")
            && !q.contains(" taller than ")
        {
            let topic = subject(q);
            let signature = topic.as_ref().map_or(q.as_str(), |(_, s)| s.as_str());
            let last = self.turns.last().and_then(|t| t.exchange);
            let (role, score, margin) = classify(signature, false, last.map(|v| v.0));
            let confident = score > 0 && margin >= 90;
            if role == "example" && confident && !q.starts_with("why ") {
                let name = topic
                    .map(|v| v.0)
                    .or_else(|| self.turns.iter().rev().find_map(|t| t.topic))
                    .ok_or(Error::Unsupported)?;
                turn.topic = Some(name);
                prompt = Some(format!("explain {name} then give me an example"));
            } else if let Some((name, _)) = topic.filter(|_| {
                role == "define" && confident
                    || q.starts_with("what is ")
                    || q.starts_with("explain ")
                    || q.starts_with("describe ")
                    || q.starts_with("please describe ")
            }) {
                turn.topic = Some(name);
                prompt = Some(format!("explain {name}"));
            } else if confident {
                if let Some(i) = role.strip_prefix('q').and_then(|s| s.parse::<usize>().ok()) {
                    prompt = INQUIRY.lines().nth(i).map(str::to_string);
                }
                let exchange = match role {
                    "overload" => Some((0, 0)),
                    "deadline" => Some((0, 1)),
                    "short" if last.map(|x| x.0) == Some(0) => Some((0, 2)),
                    "start" if last.is_some() => last.map(|(i, _)| (i, 2)),
                    _ => role
                        .strip_prefix('x')
                        .and_then(|v| v.split_once('_'))
                        .and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))),
                };
                if let Some((i, j)) =
                    exchange.filter(|&(i, j)| j == 0 || last.map(|x| x.0) == Some(i))
                {
                    turn.exchange = Some((i, j));
                    prompt = canonical(i, j, 0);
                }
            }
        }
        if let Some(input) = prompt {
            // Retry a single equivalent training prefix only if the decoder declined.
            let mut reply = match (infer(engine, state, &input), turn.exchange) {
                (Err(Error::Unsupported | Error::Incomplete), Some((i, j))) => {
                    state.reset();
                    let alternate = canonical(i, j, 1).ok_or(Error::Unsupported)?;
                    infer(engine, state, &alternate)?
                }
                (result, _) => result?,
            };
            reply.source = Source::Routed;
            return Ok(reply);
        }
        if let Some(item) = q.strip_prefix("where is the ") {
            let key = format!(" put the {item} in the ");
            if let Some((i, placement)) = self
                .turns
                .iter()
                .enumerate()
                .rev()
                .find(|(_, t)| t.input.contains(&key))
            {
                let mut input = placement.input.clone();
                for t in &self.turns[i + 1..] {
                    if t.input.contains(" put the ") {
                        break;
                    }
                    if t.input.starts_with("she moved it to the ")
                        || t.input.starts_with("he moved it to the ")
                    {
                        input = format!("{} then {}", placement.input, t.input);
                    }
                }
                let mut r = infer(engine, state, &format!("{input} {q}"))?;
                r.source = Source::Routed;
                return Ok(r);
            }
        }
        infer(engine, state, raw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{general::WEIGHTS, ariaes::Model};

    // ------------------------=
    // FUNC: reset_and_expiration
    // DESC: Verify correction selection, interference, expiry and explicit session isolation.
    // ------------------=
    #[test]
    fn reset_and_expiration() {
        let model = Model::load(WEIGHTS).unwrap();
        let mut state = State::new();
        model.start(&mut state, b"blue", false).unwrap();
        let target = state.input_class_id().unwrap();
        let engine = Engine::Dense(model);
        let mut h = Horizon::default();
        for q in [
            "The door is red.",
            "Actually it is blue.",
            "The hat is green.",
        ] {
            assert_eq!(
                h.turn(&engine, &mut state, q).unwrap().source,
                Source::Memory
            );
        }
        for _ in 0..13 {
            let _ = h.turn(&engine, &mut state, "What is gravity?");
        }
        assert_eq!(h.turns.len(), HISTORY);
        h.turn(&engine, &mut state, "What color is the door?")
            .unwrap();
        assert_eq!(state.class_id(), Some(target));
        for _ in 0..16 {
            let _ = h.turn(&engine, &mut state, "What is a bit?");
        }
        assert!(h
            .turn(&engine, &mut state, "What color is the door?")
            .is_err());
        h.reset(&mut state);
        assert!(h.turns.is_empty());
        assert!(h.turn(&engine, &mut state, "repeat that").is_err());
        assert!(h
            .turn(&engine, &mut state, "What color is the hat?")
            .is_err());
    }

    // ------------------------=
    // FUNC: follow_up
    // DESC: Resolve a changed subject and a separate delayed location update through decoder IDs.
    // ------------------=
    #[test]
    fn follow_up() {
        let model = Model::load(WEIGHTS).unwrap();
        let mut state = State::new();
        model.start(&mut state, b"shelf", false).unwrap();
        let shelf = state.input_class_id().unwrap();
        let engine = Engine::Dense(model);
        let mut h = Horizon::default();
        let _ = h.turn(&engine, &mut state, "Mia put the hat in the desk.");
        let _ = h.turn(&engine, &mut state, "She moved it to the shelf.");
        h.turn(&engine, &mut state, "Explain friction.").unwrap();
        h.turn(&engine, &mut state, "Explain inertia.").unwrap();
        for _ in 0..8 {
            h.turn(&engine, &mut state, "432 plus 519").unwrap();
        }
        h.turn(&engine, &mut state, "Give me an example.").unwrap();
        assert_eq!(h.turns.last().unwrap().topic, Some("inertia"));
        h.turn(&engine, &mut state, "Where is the hat?").unwrap();
        assert_eq!(state.class_id(), Some(shelf));
    }

    // ------------------------=
    // FUNC: numeric_routes
    // DESC: Require digit inference on unseen long inputs and reject a conflicting progression.
    // ------------------=
    #[test]
    fn numeric_routes() {
        for (q, y) in [
            ("what is 999999999 plus 1", 1000000000),
            ("subtract 8123 from 101", -8022),
            ("continue the sequence 91 76 61", 46),
        ] {
            let reply = numbers(q, q).unwrap().unwrap();
            assert_eq!(reply.source, Source::Digit);
            assert_eq!(reply.text.parse::<i64>(), Ok(y));
        }
        assert!(numbers(
            "continue the sequence 5 7 9 12",
            "continue the sequence 5 7 9 12"
        )
        .is_err());
    }
}
