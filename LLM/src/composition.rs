//! Bind entities and compose learned state transitions without retaining a conversation.
use crate::meaning::Meaning;
pub(crate) type Tables = [[[u8; 3]; 3]; 2];

// ------------------------=
// FUNC: feature
// DESC: Encode a pair of normalized vectors using symmetric products, distances and presence.
// ------------------=
pub(crate) fn feature(a: &[u8], b: &[u8]) -> [f32; 128] {
    let mut x = [0.; 128];
    x[0] = 1.;
    for (i, (&left, &right)) in a.iter().zip(b).enumerate() {
        let u = left as i8 as f32 / 127.;
        let v = right as i8 as f32 / 127.;
        let k = 1 + usize::from(i >= 96);
        x[k] += u * v;
        x[k + 2] += (u - v).abs() / 16.;
        if i >= 96 {
            x[8 + (i - 96) / 2] += u * v * 4.;
        }
    }
    for (i, range) in [0..96, 96..296].into_iter().enumerate() {
        let sum = |t: &[u8]| {
            t[range.clone()]
                .iter()
                .map(|&v| (v as i8 as i32) * (v as i8 as i32))
                .sum::<i32>()
        };
        x[5 + i] = libm::sqrtf(sum(a) as f32 * sum(b) as f32) / (127. * 127.);
    }
    x
}

// ------------------------=
// FUNC: pair
// DESC: Extract the requested relation independently of the lexical pair and its answer order.
// ------------------=
fn pair(body: &str) -> Option<(usize, &str, &str)> {
    let mut w = body.split_ascii_whitespace();
    let mut a = [""; 12];
    let mut n = 0;
    for word in w.by_ref() {
        *a.get_mut(n)? = word.trim_matches([',', '\'', '"']);
        n += 1;
    }
    match &a[..n] {
        ["are", x, "and", y, "related", "concepts" | "words"]
        | ["are", x, "and", y, "related"]
        | ["would" | "do", "you", "associate", x, "with", y]
        | ["is", x, "associated" | "related", "with" | "to", y]
        | ["do", x, "and", y, "go", "together"] => Some((2, x, y)),
        ["in", "one", "sense", "can", x, "mean", y]
        | ["can", x, "also", "mean", y]
        | ["is", x, "a", "synonym", "for" | "of", y]
        | ["can", x, "stand", "for", y]
        | ["could", x, "be", "used", "to", "mean", y] => Some((3, x, y)),
        _ => None,
    }
}

// ------------------------=
// FUNC: bind
// DESC: Allocate a request-local node for an opaque, bounded identifier.
// ------------------=
fn bind<'a>(names: &mut [&'a str; 32], word: &'a str) -> Option<usize> {
    if word.is_empty() || !word.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return None;
    }
    let j = names.iter().position(|v| *v == word || v.is_empty())?;
    names[j] = word;
    Some(j)
}

// ------------------------=
// FUNC: propagate
// DESC: Run learned incoming messages on a bounded graph and decline contradictory or ambiguous relations.
// ------------------=
fn propagate(body: &str, tables: &Tables) -> Option<(usize, f32)> {
    let mut clauses = body.split('.').map(str::trim).filter(|v| !v.is_empty());
    let q = clauses.next_back()?;
    let mut names = [""; 32];
    let mut words = [""; 8];
    let mut n = 0;
    for v in q.split_ascii_whitespace() {
        *words.get_mut(n)? = v;
        n += 1;
    }
    let (kind, x, y, request) = match &words[..n] {
        ["does", x, "agree", "with", y] => (0, *x, *y, 1),
        ["does", x, "differ", "from", y] => (0, *x, *y, 2),
        ["must", "every" | "each", x, "be", "a" | "an", y]
        | ["does", x, "imply", y]
        | ["are", "all", x, y] => (1, *x, *y, 1),
        _ => return None,
    };
    let a = bind(&mut names, x)?;
    let b = bind(&mut names, y)?;
    let mut edges = [[0u8; 32]; 32];
    for statement in clauses {
        n = 0;
        for v in statement.split_ascii_whitespace() {
            *words.get_mut(n)? = v;
            n += 1;
        }
        let (x, y, link) = match (kind, &words[..n]) {
            (0, [x, "agrees", "with", y]) => (*x, *y, 1),
            (0, [x, "differs", "from", y]) => (*x, *y, 2),
            (1, ["every" | "each", x, "is", "a" | "an", y])
            | (1, ["all", x, "are", y])
            | (1, [x, "implies", y]) => (*x, *y, 1),
            _ => return None,
        };
        let u = bind(&mut names, x)?;
        let v = bind(&mut names, y)?;
        if edges[u][v] != 0 && edges[u][v] != link {
            return None;
        }
        edges[u][v] = link;
        if kind == 0 {
            edges[v][u] = link;
        }
    }
    let mut state = [0usize; 32];
    let mut active = 1u32 << a;
    state[a] = 1;
    while active != 0 {
        let i = active.trailing_zeros() as usize;
        active &= active - 1;
        for (j, &link) in edges[i].iter().enumerate() {
            if link == 0 {
                continue;
            }
            let message = tables[kind][state[i]][link as usize] as usize;
            if message == 0 {
                continue;
            }
            if state[j] != 0 && state[j] != message {
                return None;
            }
            if state[j] == 0 {
                state[j] = message;
                active |= 1 << j;
            }
        }
    }
    if state[b] == 0 && kind == 0 {
        return None;
    }
    Some((kind, if state[b] == request { 6. } else { -6. }))
}

// ------------------------=
// FUNC: infer
// DESC: Select learned relations for explicit yes/no requests, leaving unrelated inputs untouched.
// ------------------=
pub(crate) fn infer(
    input: &[u8],
    text: &Meaning,
    tables: &Tables,
    concepts: Option<impl Fn(usize, &[f32; 128]) -> f32>,
    fluid: Option<impl Fn(usize, &[f32; 128]) -> f32>,
    score: impl FnOnce(usize, &[f32; 128]) -> f32,
) -> Option<(bool, f32)> {
    if input.len() > 512 || !input.is_ascii() {
        return None;
    }
    let (body, suffix) = core::str::from_utf8(input).ok()?.split_once('?')?;
    let plain = suffix.trim().is_empty();
    let choices = suffix.trim_start().as_bytes().get(..12).unwrap_or_default();
    let sign = if plain || choices.eq_ignore_ascii_case(b"A) Yes B) No") {
        1.
    } else if choices.eq_ignore_ascii_case(b"A) No B) Yes") {
        -1.
    } else {
        return None;
    };
    let mut buf = [0u8; 512];
    let bytes = &mut buf[..body.len()];
    bytes.copy_from_slice(body.as_bytes());
    bytes.make_ascii_lowercase();
    let body = core::str::from_utf8(bytes).ok()?;
    if let Some(f) = fluid {
        if let Some(v) = crate::fluid::infer(body, text, f) {
            return Some((plain, sign * v));
        }
    }
    if let Some(f) = concepts {
        if body.starts_with('{')
            || body.contains(" than to ")
            || body.contains(" category of ")
            || body.contains("belong with ")
            || body.contains("go with ")
        {
            if let Some(v) = crate::concepts::classify(body, text, f) {
                return Some((plain, sign * v));
            }
        }
    }
    if body.contains('.') {
        let (_, v) = propagate(body, tables)?;
        return Some((plain, sign * v));
    }
    let (kind, x, y) = pair(body)?;
    let a = text.embedding(x)?.1.get(..296)?;
    let b = text.embedding(y)?.1.get(..296)?;
    Some((plain, sign * score(kind, &feature(a, b))))
}
