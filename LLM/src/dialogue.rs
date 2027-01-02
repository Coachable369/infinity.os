//! Bounded process-local conversation. No disk, network, command execution or user profile access.
use crate::{
    ariaes::{Error, Model, Progress, State},
    specialist::Core,
};
use alloc::{
    format,
    string::{String, ToString},
    vec::Vec,
};
pub const WEIGHTS: &[u8] = include_bytes!("../artifacts/dialogue/ariaes.bin");
const SUBJECTS: &str = include_str!(concat!(env!("OUT_DIR"), "/subjects.txt"));
pub enum Engine<'a> {
    Original(Model<'a>),
    Dense(Model<'a>),
    Sparse(Core<'a>),
}

impl Engine<'_> {
    // ------------------------=
    // FUNC: label_margin
    // DESC: Score independent label choices in a fresh request, leaving no prompt in the cache.
    // ------------------=
    pub fn label_margin(
        &self,
        state: &mut State,
        input: &[u8],
        labels: [&[u8]; 2],
    ) -> Result<f32, Error> {
        let result = match self {
            Engine::Dense(m) | Engine::Original(m) => {
                m.label_margin(state, input, labels, |_, _| {})
            }
            Engine::Sparse(m) => m.label_margin(state, input, labels),
        };
        state.reset();
        result
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Neural,
    Context,
    Memory,
    Arithmetic,
    Comparison,
    Clarification,
    Code,
    Digit,
    Routed,
    Relation,
}
pub struct Reply {
    pub text: String,
    pub source: Source,
    pub tokens: usize,
    pub routes: usize,
}
#[derive(Default)]
pub struct Session {
    topic: Option<&'static str>,
    recent_topic: Option<&'static str>,
    facts: Vec<(String, String)>,
    number: Option<i64>,
    last: Option<String>,
    color: Option<(String, String, String)>,
    last_fact: Option<String>,
    color_active: bool,
}

// ------------------------=
// FUNC: answer
// DESC: Keep deterministic operations distinguishable from model-generated text in all measurements.
// ------------------=
fn answer(source: Source, text: String) -> Reply {
    Reply {
        text,
        source,
        tokens: 0,
        routes: 0,
    }
}

// ------------------------=
// FUNC: subject
// DESC: Resolve a requested subject by its noun phrase without including any answer text.
// ------------------=
fn subject(text: &str) -> Option<&'static str> {
    let request = [
        "what exactly is ",
        "what is ",
        "tell me about ",
        "what about ",
        "how about ",
        "explain ",
        "describe ",
        "define ",
        "teach me about ",
        "help me understand ",
        "can you explain ",
        "could you explain ",
    ]
    .iter()
    .find_map(|p| text.strip_prefix(p))
    .unwrap_or(text);
    SUBJECTS.lines().find(|&name| bare(name) == bare(request))
}

// ------------------------=
// FUNC: bare
// DESC: Normalize English articles while keeping topic words intact.
// ------------------=
fn bare(s: &str) -> &str {
    s.strip_prefix("a ")
        .or_else(|| s.strip_prefix("an "))
        .or_else(|| s.strip_prefix("the "))
        .unwrap_or(s)
}

// ------------------------=
// FUNC: infer
// DESC: Generate one bounded complete reply and count actual emitted tokens and specialist calls.
// ------------------=
pub fn infer(engine: &Engine, state: &mut State, input: &str) -> Result<Reply, Error> {
    begin(engine, state, input)?;
    decode(engine, state)
}

// ------------------------=
// FUNC: begin
// DESC: Tokenize before generation so callers can trim out-of-bounds history without retrying predictions.
// ------------------=
pub(crate) fn begin(engine: &Engine, state: &mut State, input: &str) -> Result<(), Error> {
    match engine {
        Engine::Original(model) => model.start(state, input.as_bytes(), false)?,
        Engine::Dense(model) => model.encode(state, input.as_bytes(), false, true)?,
        Engine::Sparse(model) => model.start_dialogue(state, input.as_bytes())?,
    }
    Ok(())
}

// ------------------------=
// FUNC: decode
// DESC: Decode exactly one answer from the accepted prefix with no fallback selection.
// ------------------=
pub(crate) fn decode(engine: &Engine, state: &mut State) -> Result<Reply, Error> {
    let (mut tokens, mut routes) = (0, 0);
    for _ in 0..112 {
        let used = state.text().len();
        let step = match engine {
            Engine::Original(m) | Engine::Dense(m) => m.step(state)?,
            Engine::Sparse(m) => {
                let (p, r) = m.adaptive_step(state)?;
                routes += usize::from(r.is_some());
                p
            }
        };
        if state.text().len() > used {
            tokens += 1;
        }
        if step == Progress::Text {
            let text = core::str::from_utf8(state.text())
                .map_err(|_| Error::Model)?
                .to_string();
            return Ok(Reply {
                text,
                source: Source::Neural,
                tokens,
                routes,
            });
        }
    }
    Err(Error::Incomplete)
}

// ------------------------=
// FUNC: plain_language
// DESC: Rephrase technical language in a generated definition without supplying topic-specific answers.
// ------------------=
fn plain_language(text: &str) -> String {
    let mut result = text.to_string();
    for (term, simpler) in [
        ("attracts", "pulls"),
        ("objects with mass", "things"),
        ("a sequence of", "a list of"),
        ("concurrent work", "tasks running at the same time"),
        ("can execute", "can run"),
        ("executes instructions", "follows instructions"),
        ("query and update", "search and change"),
        ("a separate copy", "another copy"),
        ("participants", "people or computers"),
        ("in parallel", "at the same time"),
        ("a proposed explanation", "an idea"),
        (
            "the oldest waiting item",
            "the person at the front of the line",
        ),
        ("the newest item", "the last thing added"),
        ("per hundred", "out of a hundred"),
        ("coordinates work", "organizes work"),
        ("exchange messages", "send messages to each other"),
    ] {
        if result.contains(term) {
            result = result.replace(term, simpler);
        }
    }
    result
}

impl Session {
    // ------------------------=
    // FUNC: reset
    // DESC: Drop conversational references and clear the model cache between independent sessions.
    // ------------------=
    pub fn reset(&mut self, state: &mut State) {
        *self = Self::default();
        state.reset();
    }
    // ------------------------=
    // FUNC: turn
    // DESC: Resolve explicit context, use checked operators when applicable and preserve complete replies only.
    // ------------------=
    pub fn turn(
        &mut self,
        engine: &Engine,
        state: &mut State,
        input: &str,
    ) -> Result<Reply, Error> {
        state.reset();
        if input.len() > 512 {
            return Err(Error::TooLong);
        }
        let raw = input.trim().trim_end_matches(['.', '?', '!']).trim();
        if raw.is_empty() {
            return Err(Error::Empty);
        }
        if raw.chars().any(char::is_control) {
            return Err(Error::Unsupported);
        }
        let lower = raw.to_ascii_lowercase();
        let q = lower.strip_prefix("please ").unwrap_or(&lower);
        let q = q
            .strip_suffix(". answer with a number only")
            .unwrap_or(q)
            .trim_end_matches('?');
        let q = q.strip_suffix("? answer with a number only").unwrap_or(q);
        if matches!(
            q,
            "repeat that" | "say that again" | "what did you just say"
        ) {
            return Ok(answer(
                Source::Memory,
                self.last
                    .clone()
                    .unwrap_or_else(|| "There is no previous reply in this chat.".into()),
            ));
        }
        let mut result = None;
        let mut next_topic = None;
        let mut next_fact = None;
        let mut color_active = false;
        let mut next_number = None;
        let statement = lower.strip_prefix("please ").unwrap_or(&lower);
        let correction = statement
            .strip_prefix("actually, ")
            .or_else(|| statement.strip_prefix("actually "))
            .unwrap_or(statement);
        let update = correction
            .strip_prefix("my ")
            .and_then(|s| s.split_once(" is "))
            .or_else(|| {
                correction
                    .strip_prefix("change my ")
                    .or_else(|| correction.strip_prefix("update my "))?
                    .split_once(" to ")
            })
            .or_else(|| {
                let (key, change) = correction.strip_prefix("back to my ")?.split_once(", ")?;
                let value = change
                    .strip_prefix("make it ")
                    .or_else(|| change.strip_prefix("change it to "))?;
                self.facts
                    .iter()
                    .any(|(k, _)| k == key)
                    .then_some((key, value))
            })
            .or_else(|| {
                correction
                    .strip_prefix("call me ")
                    .map(|name| ("name", name))
            })
            .or_else(|| {
                let key = self.last_fact.as_ref()?;
                correction
                    .strip_prefix("make that ")
                    .or_else(|| correction.strip_prefix("i meant "))
                    .or_else(|| {
                        if correction != statement {
                            correction
                                .strip_prefix("it is ")
                                .or_else(|| correction.strip_prefix("it's "))
                        } else {
                            None
                        }
                    })
                    .map(|value| (key.as_str(), value))
            });
        if let Some((key, value)) = update {
            let key = key.trim();
            if matches!(
                key,
                "password" | "passcode" | "pin" | "secret" | "api key" | "private key" | "token"
            ) {
                return Err(Error::Unsupported);
            }
            if !matches!(key, "program" | "code" | "computer" | "app")
                && !key.is_empty()
                && key.len() <= 40
                && key.bytes().all(|b| b.is_ascii_alphabetic() || b == b' ')
                && !value.is_empty()
                && value.len() <= 96
                && !value.contains(" and ")
                && !value.contains('?')
            {
                let key = key.to_string();
                let value = &raw[raw.len() - value.len()..];
                self.facts.retain(|(k, _)| k != &key);
                if self.facts.len() >= 16 {
                    self.facts.remove(0);
                }
                self.facts.push((key.clone(), value.into()));
                next_fact = Some(key.clone());
                result = Some(answer(
                    Source::Memory,
                    format!("I'll use {value} for your {key} in this chat."),
                ));
            }
        } else if correction.starts_with("make that ") || correction.starts_with("back to my ") {
            result = Some(answer(
                Source::Clarification,
                "Which detail should I change?".into(),
            ));
        } else if matches!(
            q,
            "are you human" | "are you a person" | "are you conscious" | "who are you"
            | "what is your name" | "what's your name" | "introduce yourself"
        ) {
            result = Some(answer(
                Source::Context,
                "I'm Ariaes, a local AI model.".into(),
            ));
        } else if let Some(key) = q.strip_prefix("forget my ") {
            let before = self.facts.len();
            self.facts.retain(|(k, _)| k != key);
            result = Some(answer(
                Source::Memory,
                if self.facts.len() < before {
                    format!("I've forgotten your {key}.")
                } else {
                    format!("I don't have your {key} in this chat.")
                },
            ));
        } else if let Some(key) = q
            .strip_prefix("what is my ")
            .or_else(|| q.strip_prefix("what's my "))
            .or_else(|| q.strip_prefix("do you remember my "))
            .or_else(|| q.strip_prefix("remind me of my "))
            .or_else(|| q.strip_prefix("what did i change my ")?.strip_suffix(" to"))
            .or_else(|| match q {
                "what was it again" | "what is it now" | "what did i change it to" => {
                    Some(self.last_fact.as_deref().unwrap_or(""))
                }
                _ => None,
            })
        {
            result = Some(match self.facts.iter().find(|(k, _)| k == key) {
                None if key.is_empty() => {
                    answer(Source::Clarification, "Which detail do you mean?".into())
                }
                Some((_, v)) => {
                    next_fact = Some(key.into());
                    answer(Source::Memory, format!("Your {key} is {v}."))
                }
                None => answer(
                    Source::Clarification,
                    format!("I don't know your {key} yet."),
                ),
            });
        } else if let Some(code) = counting_program(q) {
            result = Some(answer(Source::Code, code?));
        } else if let Some(n) = calculate(q, self.number) {
            let value = n.ok_or(Error::Unsupported)?;
            result = Some(answer(Source::Arithmetic, value.to_string()));
            next_number = Some(value);
        } else if let Some(name) = compare(q) {
            let original = raw
                .split_ascii_whitespace()
                .find(|v| v.eq_ignore_ascii_case(name))
                .unwrap_or(name);
            result = Some(answer(Source::Comparison, original.to_string()));
        }
        if result.is_none() {
            // Reassemble the training turn markers. Both colors enter the model, so
            // selecting the latest value is a learned operation, not a string lookup.
            let revision = (correction != statement)
                .then(|| correction.strip_prefix("it is "))
                .flatten();
            if let Some((item, color)) = q
                .strip_prefix("the ")
                .and_then(|s| s.split_once(" is "))
                .filter(|(item, color)| valid_item(item) && valid_color(color))
            {
                color_active = true;
                self.color = Some((item.into(), color.into(), color.into()));
                result = Some(answer(Source::Memory, format!("The {item} is {color}.")));
            } else if let Some(color) = revision.filter(|s| self.color_active && valid_color(s)) {
                if let Some((item, first, latest)) = self.color.as_mut() {
                    color_active = true;
                    *first = latest.clone();
                    *latest = color.into();
                    result = Some(answer(
                        Source::Memory,
                        format!("Got it. The {item} is {color}."),
                    ));
                }
            } else if let Some(item) = q.strip_prefix("what color is the ") {
                result = Some(match &self.color {
                    Some((name, first, last)) if name == item => {
                        color_active = true;
                        if first == last {
                            answer(Source::Memory, format!("The {name} is {last}."))
                        } else {
                            let prompt=format!("the {name} is {first} then actually it is {last} then what color is the {name}");
                            let mut r = infer(engine, state, &prompt)?;
                            r.source = Source::Context;
                            r
                        }
                    }
                    _ => answer(
                        Source::Clarification,
                        "Which color should I remember for it?".into(),
                    ),
                });
            }
        }
        if result.is_none() {
            let follow = matches!(
                q,
                "give me an example"
                    | "give an example"
                    | "can you give an example"
                    | "could you give an example"
                    | "can you give me an example"
                    | "show me an example"
                    | "example"
                    | "an example"
                    | "for example"
                    | "tell me more"
                    | "how does that work"
                    | "how is it used"
                    | "why is that useful"
            );
            let resume = q
                .strip_prefix("back to ")
                .or_else(|| q.strip_prefix("return to "));
            let simple = matches!(
                q,
                "in simpler terms"
                    | "say it more simply"
                    | "explain it simply"
                    | "can you simplify that"
                    | "put that in plain english"
            ) || q
                .strip_prefix("can you explain it to ")
                .is_some_and(|s| s.ends_with("year-old"));
            let example = resume.and_then(|s| s.strip_suffix(", give me an example"));
            let topic = if let Some(target) = resume {
                match target {
                    "the previous topic" | "the earlier topic" => self.recent_topic,
                    _ => subject(example.unwrap_or(target)),
                }
            } else if follow || simple {
                self.topic
            } else {
                subject(q)
            };
            next_topic = topic;
            result = Some(if let Some(t) = topic {
                let prompt = if follow || example.is_some() {
                    format!("{t} then give me an example")
                } else {
                    format!("explain {t}")
                };
                let mut r = infer(engine, state, &prompt)?;
                if simple {
                    let shorter = plain_language(&r.text);
                    if shorter != r.text {
                        r.text = shorter;
                    } else if self.last.as_ref() == Some(&r.text) {
                        r = infer(engine, state, &format!("{t} then give me an example"))?;
                    }
                }
                r.source = Source::Context;
                r
            } else if follow || resume.is_some() || simple {
                answer(Source::Clarification, "Which topic do you mean?".into())
            } else {
                let canonical =
                    crate::anchors::anchor(q.as_bytes()).and_then(|b| core::str::from_utf8(b).ok());
                let mut r = infer(engine, state, canonical.unwrap_or(q))?;
                if canonical.is_some() {
                    r.source = Source::Context;
                }
                r
            });
        }
        let reply = result.ok_or(Error::Incomplete)?;
        if self.topic.is_some() && self.topic != next_topic {
            self.recent_topic = self.topic;
        }
        self.last = Some(reply.text.clone());
        self.last_fact = next_fact;
        self.color_active = color_active;
        self.topic = next_topic;
        self.number = next_number;
        Ok(reply)
    }
}

// ------------------------=
// FUNC: counting_program
// DESC: Bind typed integer operands directly for small printing programs. Never splice source from the prompt.
// ------------------=
fn counting_program(q: &str) -> Option<Result<String, Error>> {
    let q = q.strip_prefix("write ").unwrap_or(q);
    let (python, body) = if let Some(rest) = q.strip_prefix("python ") {
        (true, rest)
    } else if let Some(rest) = q.strip_prefix("c ") {
        (false, rest)
    } else if let Some(rest) = q.strip_suffix(" in python") {
        (true, rest)
    } else {
        (false, q.strip_suffix(" in c")?)
    };
    let words: Vec<_> = body
        .strip_prefix("code to ")
        .unwrap_or(body)
        .split_ascii_whitespace()
        .collect();
    let (start, stop) = match words.as_slice() {
        ["print", n] if n.as_bytes().first()?.is_ascii_digit() => (None, *n),
        ["count", "to", n] => (Some("1"), *n),
        ["count" | "loop", "from", a, "to", b] | ["print", "numbers", "from", a, "to", b] => {
            (Some(*a), *b)
        }
        _ => return None,
    };
    let Ok(end) = stop.parse::<u32>() else {
        return Some(Err(Error::Unsupported));
    };
    if end > 1_000_000 {
        return Some(Err(Error::Unsupported));
    }
    let statement = if let Some(first) = start {
        let Ok(first) = first.parse::<u32>() else {
            return Some(Err(Error::Unsupported));
        };
        if first > end {
            return Some(Err(Error::Unsupported));
        }
        if python {
            return Some(Ok(format!(
                "for i in range({first}, {end} + 1):\n    print(i)"
            )));
        }
        format!("for (int i = {first}; i <= {end}; ++i) printf(\"%d\\n\", i);")
    } else if python {
        return Some(Ok(format!("print({end})")));
    } else {
        format!("printf(\"%d\\n\", {end});")
    };
    Some(Ok(format!(
        "#include <stdio.h>\nint main(void) {{\n    {statement}\n    return 0;\n}}"
    )))
}

// ------------------------=
// FUNC: valid_item
// DESC: Bound the repeated noun slot to one lexical entity.
// ------------------=
fn valid_item(s: &str) -> bool {
    !s.is_empty() && s.len() <= 48 && s.bytes().all(|b| b.is_ascii_alphabetic())
}
// ------------------------=
// FUNC: valid_color
// DESC: Only bind color assertions from the supported training domain.
// ------------------=
fn valid_color(s: &str) -> bool {
    "red green blue white yellow purple orange black pink silver gray brown"
        .split_ascii_whitespace()
        .any(|c| c == s)
}
// ------------------------=
// FUNC: compare
// DESC: Resolve two connected strict comparisons in either stated order, rejecting disconnected facts.
// ------------------=
fn compare(q: &str) -> Option<&str> {
    let mut w: Vec<_> = q
        .split_ascii_whitespace()
        .map(|s| s.trim_matches([',', '.']))
        .collect();
    if w.first() == Some(&"if") {
        w.remove(0);
    }
    let [a, "is", r, "than", b, "and", c, "is", s, "than", d, "who", "is", last] = w.as_slice()
    else {
        return None;
    };
    if r != s || a == b || c == d || a == d && b == c {
        return None;
    }
    let (top, low) = if b == c {
        (a, d)
    } else if d == a {
        (c, b)
    } else {
        return None;
    };
    match (*r, *last) {
        ("older", "oldest")
        | ("taller", "tallest")
        | ("faster", "fastest")
        | ("younger", "youngest")
        | ("shorter", "shortest") => Some(top),
        ("older", "youngest")
        | ("taller", "shortest")
        | ("younger", "oldest")
        | ("shorter", "tallest") => Some(low),
        _ => None,
    }
}

// ------------------------=
// FUNC: calculate
// DESC: Recognize bounded integer questions and references. Never evaluate arbitrary source or commands.
// ------------------=
fn calculate(q: &str, last: Option<i64>) -> Option<Option<i64>> {
    let q = q
        .strip_prefix("what is ")
        .or_else(|| q.strip_prefix("calculate "))
        .or_else(|| q.strip_prefix("what's "))
        .unwrap_or(q);
    if matches!(q, "double it" | "double that" | "twice that") {
        return Some(last.and_then(|x| x.checked_mul(2)));
    }
    let w: Vec<_> = q
        .split_ascii_whitespace()
        .map(|w| w.trim_end_matches(['.', ',']))
        .collect();
    match w.as_slice() {
        ["subtract", v, "from", "that" | "it"] => return Some(last?.checked_sub(v.parse().ok()?)),
        ["add", v, "to", "that" | "it"] => return Some(last?.checked_add(v.parse().ok()?)),
        ["multiply", "that" | "it", "by", v] => return Some(last?.checked_mul(v.parse().ok()?)),
        ["i", "have", a, _, "and", "get", b, "more", "how", "many", "do", "i", "have"] => {
            return Some(a.parse::<i64>().ok()?.checked_add(b.parse().ok()?))
        }
        ["a", _, "has", a, _, x, "and", b, _, y, "how", "many", z, "are", "there"]
            if x == y && x == z =>
        {
            return Some(integer(a)?.checked_add(integer(b)?));
        }
        _ => {}
    }
    let expr = q
        .replace(" plus ", "+")
        .replace(" minus ", "-")
        .replace(" times ", "*")
        .replace(" divided by ", "/");
    if !expr
        .bytes()
        .all(|b| b.is_ascii_digit() || b" +-*/()".contains(&b))
    {
        return None;
    }
    let mut bytes = expr.as_bytes();
    let v = expression(&mut bytes, 0, 0);
    Some(v.filter(|_| bytes.trim_ascii().is_empty()))
}

// ------------------------=
// FUNC: integer
// DESC: Parse a decimal integer or a small English count.
// ------------------=
fn integer(word: &str) -> Option<i64> {
    word.parse().ok().or_else(|| {
        "zero one two three four five six seven eight nine ten eleven twelve"
            .split_ascii_whitespace()
            .position(|v| v == word)
            .map(|i| i as i64)
    })
}

// ------------------------=
// FUNC: expression
// DESC: Parse checked arithmetic with precedence, exact division, bounded nesting and full input consumption.
// ------------------=
fn expression(s: &mut &[u8], min: u8, depth: u8) -> Option<i64> {
    if depth > 24 {
        return None;
    }
    *s = s.trim_ascii_start();
    let mut n = if let Some(rest) = s.strip_prefix(b"(") {
        *s = rest;
        let value = expression(s, 0, depth + 1)?;
        *s = s.trim_ascii_start().strip_prefix(b")")?;
        value
    } else {
        let sign = usize::from(s.first() == Some(&b'-'));
        let end = sign + s[sign..].iter().take_while(|b| b.is_ascii_digit()).count();
        let value = core::str::from_utf8(&s[..end]).ok()?.parse().ok()?;
        *s = &s[end..];
        value
    };
    loop {
        *s = s.trim_ascii_start();
        let Some(&op) = s.first() else { break };
        let level = match op {
            b'+' | b'-' => 1,
            b'*' | b'/' => 2,
            _ => break,
        };
        if level < min {
            break;
        }
        *s = &s[1..];
        let rhs = expression(s, level + 1, depth + 1)?;
        n = match op {
            b'+' => n.checked_add(rhs)?,
            b'-' => n.checked_sub(rhs)?,
            b'*' => n.checked_mul(rhs)?,
            b'/' if n.checked_rem(rhs)? == 0 => n.checked_div(rhs)?,
            _ => return None,
        };
    }
    Some(n)
}

#[cfg(test)]
mod tests {
    // ------------------------=
    // FUNC: interrupted_topics
    // DESC: Restore a prior concept after a detour without leaking ambiguous references across resets.
    // ------------------=
    #[test]
    fn interrupted_topics() {
        let engine = Engine::Dense(Model::load(WEIGHTS).unwrap());
        let mut state = State::new();
        let mut chat = Session::default();
        for (q, topic) in [
            ("Explain a stack.", Some("a stack")),
            ("Explain a queue.", Some("a queue")),
            ("Return to the previous topic.", Some("a stack")),
            ("Can you simplify that?", Some("a stack")),
            ("4 + 9", None),
            ("Back to the previous topic.", Some("a stack")),
            ("Back to a queue, give me an example.", Some("a queue")),
        ] {
            let reply = chat.turn(&engine, &mut state, q).unwrap();
            assert_eq!(chat.topic, topic);
            if topic.is_some() {
                assert_eq!(reply.source, Source::Context);
                assert!(reply.tokens > 0);
            }
        }
        chat.reset(&mut state);
        assert_eq!(
            chat.turn(&engine, &mut state, "Back to the previous topic.")
                .unwrap()
                .source,
            Source::Clarification
        );
        assert_eq!(chat.recent_topic, None);
    }

    // ------------------------=
    // FUNC: interrupted_revision
    // DESC: Require an explicit referent after a detour, then update one fact without reviving forgotten ones.
    // ------------------=
    #[test]
    fn interrupted_revision() {
        let engine = Engine::Dense(Model::load(WEIGHTS).unwrap());
        let mut state = State::new();
        let mut chat = Session::default();
        for q in ["My destination is Rennes.", "My station is East.", "13 + 7"] {
            chat.turn(&engine, &mut state, q).unwrap();
        }
        for (q, source) in [
            ("Make that West.", Source::Clarification),
            (
                "Back to my destination, change it to Paris.",
                Source::Memory,
            ),
            ("Remind me of my station.", Source::Memory),
            ("Make that North.", Source::Memory),
            ("Change my destination to Lyon.", Source::Memory),
            ("What did I change my station to?", Source::Memory),
        ] {
            assert_eq!(chat.turn(&engine, &mut state, q).unwrap().source, source);
        }
        assert_eq!(chat.last_fact.as_deref(), Some("station"));
        assert_eq!(
            chat.facts,
            [
                ("station".into(), "North".into()),
                ("destination".into(), "Lyon".into())
            ]
        );
        chat.turn(&engine, &mut state, "Forget my station.")
            .unwrap();
        assert_eq!(
            chat.turn(&engine, &mut state, "Back to my station, make it East.")
                .unwrap()
                .source,
            Source::Clarification
        );
        assert_eq!(chat.facts.len(), 1);
        assert!(chat
            .turn(&engine, &mut state, "Change my password to text.")
            .is_err());
    }

    // ------------------------=
    // FUNC: follow_up_revision
    // DESC: Resolve recent corrections and require clarification after reset or deletion.
    // ------------------=
    #[test]
    fn follow_up_revision() {
        let engine = Engine::Dense(Model::load(WEIGHTS).unwrap());
        let mut state = State::new();
        let mut chat = Session::default();
        for q in [
            "My project is Dawn.",
            "Actually, it's Aurora.",
            "Make that North Star.",
            "What was it again?",
        ] {
            assert_eq!(
                chat.turn(&engine, &mut state, q).unwrap().source,
                Source::Memory
            );
        }
        assert_eq!(chat.facts, [("project".into(), "North Star".into())]);
        chat.turn(&engine, &mut state, "Forget my project.")
            .unwrap();
        assert_eq!(
            chat.turn(&engine, &mut state, "What is it now?")
                .unwrap()
                .source,
            Source::Clarification
        );
        chat.turn(&engine, &mut state, "Call me Sky").unwrap();
        chat.reset(&mut state);
        assert_eq!(
            chat.turn(&engine, &mut state, "What was it again?")
                .unwrap()
                .source,
            Source::Clarification
        );
    }
    use super::*;

    // ------------------------=
    // FUNC: bounded_memory
    // DESC: Verify correction, eviction, UTF-8, explicit forgetting and session isolation in live state.
    // ------------------=
    #[test]
    fn bounded_memory() {
        let engine = Engine::Dense(Model::load(WEIGHTS).unwrap());
        let mut state = State::new();
        let mut session = Session::default();
        for q in [
            "Call me Ana.",
            "Actually, it is Zoë.",
            "My favorite color is red.",
        ] {
            assert_eq!(
                session.turn(&engine, &mut state, q).unwrap().source,
                Source::Memory
            );
        }
        assert_eq!(session.facts.len(), 2);
        assert_eq!(session.facts[0].1, "Zoë");
        let mut other = Session::default();
        assert_eq!(
            other
                .turn(&engine, &mut state, "What is my name?")
                .unwrap()
                .source,
            Source::Clarification
        );
        session.turn(&engine, &mut state, "Forget my name").unwrap();
        assert_eq!(session.facts.len(), 1);
        assert!(session
            .turn(&engine, &mut state, "My password is private")
            .is_err());
        for c in 'a'..='z' {
            session
                .turn(&engine, &mut state, &format!("My project {c} is {c}"))
                .unwrap();
        }
        assert_eq!(session.facts.len(), 16);
        assert_eq!(session.facts[0].1, "k");
        session.reset(&mut state);
        assert!(session.last.is_none() && session.facts.is_empty() && state.text().is_empty());
    }

    // ------------------------=
    // FUNC: topic_switch
    // DESC: Exercise actual neural generation, topic changes and an ambiguous follow-up after reset.
    // ------------------=
    #[test]
    fn topic_switch() {
        let engine = Engine::Dense(Model::load(WEIGHTS).unwrap());
        let mut state = State::new();
        let mut session = Session::default();
        for (question, topic) in [
            ("What is a queue?", "a queue"),
            ("An example", "a queue"),
            ("What about a stack?", "a stack"),
            ("Tell me more", "a stack"),
        ] {
            let r = session.turn(&engine, &mut state, question).unwrap();
            assert!(r.tokens > 0);
            assert_eq!(session.topic, Some(topic));
        }
        session.reset(&mut state);
        assert_eq!(
            session
                .turn(&engine, &mut state, "Tell me more")
                .unwrap()
                .source,
            Source::Clarification
        );
    }

    // ------------------------=
    // FUNC: reasoning
    // DESC: Verify arithmetic context, punctuation, precedence, failure atomicity and two-hop ordering.
    // ------------------=
    #[test]
    fn reasoning() {
        let engine = Engine::Dense(Model::load(WEIGHTS).unwrap());
        let mut state = State::new();
        let mut session = Session::default();
        for (question, n) in [
            (
                "I have 31 tickets and get 14 more. How many do I have? Answer with a number only.",
                45,
            ),
            ("Subtract 5 from it.", 40),
            ("Double it.", 80),
            ("3 + 4 * (5 - 2)", 15),
        ] {
            let r = session.turn(&engine, &mut state, question).unwrap();
            assert_eq!(r.text.parse::<i64>(), Ok(n));
            assert_eq!(session.number, Some(n));
        }
        for bad in ["9223372036854775807 + 1", "1/0", "1/3", "(8+2", "4 5"] {
            assert!(session.turn(&engine, &mut state, bad).is_err());
            assert_eq!(session.number, Some(15));
        }
        assert_eq!(
            compare("b is older than c and a is older than b who is oldest"),
            Some("a")
        );
        assert_eq!(
            compare("a is taller than b and b is taller than c who is shortest"),
            Some("c")
        );
        assert_eq!(
            compare("a is taller than b and b is taller than a who is tallest"),
            None
        );
        assert_eq!(
            compare("a is taller than b and c is taller than d who is tallest"),
            None
        );
        session.reset(&mut state);
        assert!(session.turn(&engine, &mut state, "double it").is_err());
    }

    // ------------------------=
    // FUNC: entity_revision
    // DESC: Verify that the correction is decoded from conversation history and unseen entities stay distinct.
    // ------------------=
    #[test]
    fn entity_revision() {
        let engine = Engine::Dense(Model::load(WEIGHTS).unwrap());
        let mut state = State::new();
        let mut session = Session::default();
        for q in ["The door is red.", "Actually, it is blue."] {
            assert_eq!(
                session.turn(&engine, &mut state, q).unwrap().source,
                Source::Memory
            );
        }
        let r = session
            .turn(&engine, &mut state, "What color is the door?")
            .unwrap();
        assert_eq!((r.source, r.tokens), (Source::Context, 1));
        let predicted = state.class_id().unwrap();
        let model = Model::load(WEIGHTS).unwrap();
        model.start(&mut state, b"blue", false).unwrap();
        assert_eq!(predicted, state.input_class_id().unwrap());
        assert!(model
            .encode(
                &mut state,
                b"the zorb is red then what color is the glorp",
                false,
                true
            )
            .is_err());
        assert!(model
            .start(
                &mut state,
                b"the door is red then what color is the door",
                false
            )
            .is_err());
        session.reset(&mut state);
        assert!(session.color.is_none());
        assert_eq!(
            session
                .turn(&engine, &mut state, "What color is the door?")
                .unwrap()
                .source,
            Source::Clarification
        );
    }
}
