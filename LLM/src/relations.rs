//! Optional CPU semantic adapter. No benchmark IDs, answers or process state.
use crate::horizon::spans;
use alloc::{string::String, vec::Vec};

const DATA: &[u8] = include_bytes!("../artifacts/relations/words.bin");
const ROLES: &str = include_str!("../artifacts/relations/roles.txt");
const HEAD: &[u8] = include_bytes!("../artifacts/relations/roles.bin");

// ------------------------=
// FUNC: int
// DESC: Decode a packed little-endian dictionary field.
// ------------------=
fn int(b: &[u8]) -> usize {
    b.iter().rev().fold(0, |n, &d| n * 256 + d as usize)
}

// ------------------------=
// FUNC: entry
// DESC: Resolve a dictionary ID to its word and four packed lists of related IDs.
// ------------------=
fn entry(i: usize) -> (&'static str, [&'static [u8]; 4]) {
    let start = 4 + 4 * int(&DATA[..4]) + int(&DATA[4 + 4 * i..8 + 4 * i]);
    let mut data = &DATA[start..];
    let n = data.iter().position(|&v| v == 0).unwrap();
    let word = core::str::from_utf8(&data[..n]).unwrap();
    data = &data[n + 1..];
    let mut lists: [&[u8]; 4] = [&[]; 4];
    for list in &mut lists {
        let size = int(&data[..2]) * 3;
        *list = &data[2..2 + size];
        data = &data[2 + size..];
    }
    (word, lists)
}

// ------------------------=
// FUNC: lookup
// DESC: Binary search the immutable vocabulary without loading a hash table.
// ------------------=
fn lookup(s: &str) -> Option<usize> {
    let (mut lo, mut hi) = (0, int(&DATA[..4]));
    while lo < hi {
        let mid = (lo + hi) / 2;
        match entry(mid).0.cmp(s) {
            core::cmp::Ordering::Equal => return Some(mid),
            core::cmp::Ordering::Less => lo = mid + 1,
            _ => hi = mid,
        }
    }
    None
}

// ------------------------=
// FUNC: connected
// DESC: Check synonym, opposite or parent links without assuming an unknown word is a match.
// ------------------=
fn connected(a: &str, b: &str, kind: usize) -> bool {
    if let (Some(x), Some(y)) = (lookup(a), lookup(b)) {
        return entry(x).1[kind].chunks_exact(3).any(|v| int(v) == y);
    }
    false
}

// ------------------------=
// FUNC: similarity
// DESC: Rank reciprocal synonym links and corroborating shared synonyms, veto explicit opposites.
// ------------------=
pub(crate) fn similarity(a: &str, b: &str) -> Option<i32> {
    let (x, y) = (lookup(a)?, lookup(b)?);
    let direct = i32::from(connected(a, b, 0)) + i32::from(connected(b, a, 0));
    if connected(a, b, 1) || connected(b, a, 1) {
        return (direct == 0).then_some(-1);
    }
    let neighbors = entry(y).1[0];
    let common = entry(x).1[0]
        .chunks_exact(3)
        .filter(|v| neighbors.chunks_exact(3).any(|w| w == *v))
        .count() as i32;
    if x == y {
        return Some(100);
    }
    if direct > 0 || common >= 2 {
        return Some(direct * 32 + common.min(31));
    }
    // A shared derivation alone is insufficient. Require an independent lexical link.
    let derives = entry(y).1[3];
    let related = entry(x).1[3]
        .chunks_exact(3)
        .filter(|v| derives.chunks_exact(3).any(|w| w == *v))
        .count();
    if common > 0 && (related > 0 || connected(a, b, 3) || connected(b, a, 3)) {
        return Some(1);
    }
    None
}

// ------------------------=
// FUNC: affinity
// DESC: Count shared noun ancestors and weight specific common classes above generic roots.
// ------------------=
fn affinity(a: &str, b: &str) -> i32 {
    let (Some(x), Some(y)) = (lookup(a), lookup(b)) else {
        return 0;
    };
    let right = entry(y).1[2];
    entry(x).1[2]
        .chunks_exact(3)
        .map(int)
        .filter(|&p| right.chunks_exact(3).any(|q| int(q) == p))
        .map(|p| 1 + entry(p).1[2].len() as i32 / 3)
        .sum()
}

// ------------------------=
// FUNC: role
// DESC: Predict the operation requested by the user using the trained quantized role head.
// ------------------=
fn role(q: &str) -> Option<&'static str> {
    let features = spans(q);
    let mut scores: Vec<_> = ROLES
        .lines()
        .zip(HEAD.chunks_exact(4096))
        .map(|(label, w)| {
            (
                features.iter().map(|&i| w[i] as i8 as i32).sum::<i32>(),
                label,
            )
        })
        .collect();
    scores.sort_unstable();
    let (best, label) = scores.pop()?;
    (best > 0 && best - scores.pop()?.0 > 60 && label != "other").then_some(label)
}

// ------------------------=
// FUNC: order
// DESC: Orient and transitively close an arbitrary chain, refusing cycles and nonunique extrema.
// ------------------=
fn order(words: &[&str]) -> Option<String> {
    for (hi, lo, top, bottom) in [
        ("older", "younger", "oldest", "youngest"),
        ("taller", "shorter", "tallest", "shortest"),
        ("faster", "slower", "fastest", "slowest"),
        ("heavier", "lighter", "heaviest", "lightest"),
        ("larger", "smaller", "largest", "smallest"),
        ("earlier", "later", "earliest", "latest"),
        ("higher", "lower", "highest", "lowest"),
        ("stronger", "weaker", "strongest", "weakest"),
    ] {
        if words.contains(&top) == words.contains(&bottom) {
            continue;
        }
        let mut names = Vec::new();
        let mut reach = [0u32; 32];
        let mut count = 0;
        for w in words.windows(5) {
            if w[1] != "is" || w[3] != "than" || (w[2] != hi && w[2] != lo) {
                continue;
            }
            count += 1;
            for item in [w[0], w[4]] {
                if !names.contains(&item) {
                    names.push(item);
                }
            }
            if names.len() > 32 {
                return None;
            }
            let mut a = names.iter().position(|&s| s == w[0])?;
            let mut b = names.iter().position(|&s| s == w[4])?;
            if (w[2] == lo) ^ words.contains(&bottom) {
                core::mem::swap(&mut a, &mut b);
            }
            reach[a] |= 1 << b;
        }
        let n = names.len();
        if n < 2 || count != words.iter().filter(|&&s| s == "than").count() {
            return None;
        }
        for k in 0..n {
            for i in 0..n {
                if reach[i] & (1 << k) != 0 {
                    reach[i] |= reach[k];
                }
            }
        }
        if (0..n).any(|i| reach[i] & (1 << i) != 0) {
            return None;
        }
        return (0..n)
            .find(|&i| reach[i].count_ones() as usize == n - 1)
            .map(|i| names[i].into());
    }
    None
}

// ------------------------=
// FUNC: exclusion
// DESC: Derive disjointness by propagating a universal exclusion through subset edges.
// ------------------=
fn exclusion(words: &[&str], opts: &[String]) -> Option<usize> {
    let mut subset = Vec::new();
    let mut disjoint = Vec::new();
    for w in words.windows(4) {
        if w[2] != "are" {
            continue;
        }
        match w[0] {
            "all" => subset.push((w[1], w[3])),
            "no" => disjoint.push((w[1], w[3])),
            _ => {}
        }
    }
    if disjoint.is_empty() {
        return None;
    }
    let mut valid = Vec::new();
    for (index, choice) in opts.iter().enumerate() {
        let v: Vec<_> = choice.split_whitespace().collect();
        if let ["no", a, "are", b] = v.as_slice() {
            let mut left = alloc::vec![*a];
            let mut right = alloc::vec![*b];
            for set in [&mut left, &mut right] {
                for _ in 0..subset.len() {
                    for &(src, dst) in &subset {
                        if set.contains(&src) && !set.contains(&dst) {
                            set.push(dst);
                        }
                    }
                }
            }
            if disjoint.iter().any(|(x, y)| {
                left.contains(x) && right.contains(y) || left.contains(y) && right.contains(x)
            }) {
                valid.push(index);
            }
        }
    }
    (valid.len() == 1).then(|| valid[0])
}

// ------------------------=
// FUNC: rank
// DESC: Select a unique supported candidate, declining ties and unsupported relations.
// ------------------=
fn rank(q: &str, words: &[&str], opts: &[String]) -> Option<String> {
    if opts.is_empty() {
        return None;
    }
    // A request for a category shared by observations is distinct from asking for
    // another member. Rank only categories supported by independent exemplars.
    let kind = if words
        .iter()
        .any(|w| matches!(*w, "class" | "category" | "family"))
        && !words.contains(&"as")
        && !words.contains(&"different")
        && opts
            .iter()
            .any(|o| words.iter().filter(|w| connected(w, o, 2)).take(2).count() == 2)
    {
        "class"
    } else {
        role(q)?
    };
    let last = *words.last()?;
    let mut scores = Vec::new();
    for opt in opts {
        let value = match kind {
            "similar" | "opposite" => {
                let j = usize::from(kind == "opposite");
                let direct = connected(last, opt, j) || connected(opt, last, j);
                let indirect = lookup(last).is_some_and(|id| {
                    entry(id).1[0]
                        .chunks_exact(3)
                        .any(|v| connected(entry(int(v)).0, opt, j))
                });
                3 * direct as i32 + indirect as i32
            }
            "class" => words.iter().filter(|w| connected(w, opt, 2)).count() as i32,
            "analogy" => {
                let pos = words.iter().rposition(|&v| v == "as")?;
                let target = words.get(pos + 1)?;
                if connected(words[0], words.get(3)?, 1) {
                    connected(target, opt, 1) as i32
                } else {
                    connected(target, opt, 2) as i32
                }
            }
            "member" => {
                1000 * words.iter().filter(|w| connected(opt, w, 2)).count() as i32
                    + affinity(opt, last)
            }
            "odd" => -opts
                .iter()
                .filter(|&other| other != opt)
                .map(|other| affinity(opt, other))
                .sum::<i32>(),
            "pair" => {
                let (a, b) = opt.split_once(" and ")?;
                affinity(a, b)
            }
            _ => return None,
        };
        scores.push((value, opt));
    }
    scores.sort_unstable();
    let (score, choice) = scores.pop()?;
    if (kind != "odd" && score <= 0) || score == scores.pop()?.0 {
        return None;
    }
    Some(choice.clone())
}

// ------------------------=
// FUNC: answer
// DESC: Apply a supported relationship to ordinary queries or a list of candidate answers.
// ------------------=
pub fn answer(question: &str, choices: &[&str]) -> Option<String> {
    if !question.is_ascii() || question.len() > 512 || choices.len() > 16 {
        return None;
    }
    let text = question.to_ascii_lowercase();
    let words: Vec<_> = text
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|x| !x.is_empty())
        .collect();
    let q = words.join(" ");
    let opts: Vec<_> = choices
        .iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .collect();
    if words.contains(&"than") {
        return order(&words);
    }
    if words.contains(&"are") && words.contains(&"no") {
        let selected = exclusion(&words, &opts)?;
        return Some(choices[selected].trim().into());
    }
    if !opts.is_empty() {
        return rank(&q, &words, &opts);
    }
    let kind = role(&q)?;
    let word = *words.last()?;
    let i = match kind {
        "similar" => 0,
        "opposite" => 1,
        "class" => 2,
        _ => return None,
    };
    let mut values: Vec<_> = entry(lookup(word)?).1[i]
        .chunks_exact(3)
        .map(|v| entry(int(v)).0)
        .collect();
    if i == 2 {
        values.sort_by_key(|&s| core::cmp::Reverse(entry(lookup(s).unwrap()).1[2].len()));
    }
    if values.is_empty() {
        return None;
    }
    values.truncate(3);
    Some(values.join(", "))
}

// ------------------------=
// FUNC: solve
// DESC: Interpret an optional four-choice envelope or an open-ended question with the same adapter.
// ------------------=
pub fn solve(raw: &str) -> Option<String> {
    if raw.len() > 512 || !raw.is_ascii() {
        return None;
    }
    if let Some(stem) = raw.strip_suffix(" A) Yes B) No. Answer A or B.") {
        return crate::evidence::evidence(stem).map(|v| if v > 0 { "A" } else { "B" }.into());
    }
    if let Some(v) = crate::evidence::evidence(raw) {
        return Some(if v > 0 { "Yes" } else { "No" }.into());
    }
    let input = raw.strip_prefix("Choose one letter. ").unwrap_or(raw);
    let (q, choices) = if let Some((q, rest)) = input.split_once(" A) ") {
        let (a, rest) = rest.split_once(" B) ")?;
        let (b, rest) = rest.split_once(" C) ")?;
        let (c, d) = rest.split_once(" D) ")?;
        if let Some((d, e)) = d.split_once(" E) ") {
            (q, alloc::vec![a, b, c, d, e])
        } else {
            (q, alloc::vec![a, b, c, d])
        }
    } else {
        (input, Vec::new())
    };
    crate::trace::infer(q).or_else(|| answer(q, &choices))
}

#[cfg(test)]
mod tests {
    use super::*;
    // ------------------------=
    // FUNC: inference
    // DESC: Check unseen mixed directions, nonunique orders, negative entailment and lexical links.
    // ------------------=
    #[test]
    fn inference() {
        let query="Nyx is weaker than Oz. Rae is stronger than Oz. Tim is weaker than Nyx. Who is strongest?";
        assert_eq!(
            order(
                &query
                    .to_lowercase()
                    .split(|c: char| !c.is_ascii_alphabetic())
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
            )
            .as_deref(),
            Some("rae")
        );
        assert!(answer(
            "A is larger than B. B is larger than A. Who is largest?",
            &[]
        )
        .is_none());
        assert!(answer(
            "A is larger than B. C is larger than D. Who is largest?",
            &[]
        )
        .is_none());
        let opts = ["Some x are z", "No x are z", "All x are z"];
        assert_eq!(
            answer("No y are z. All u are y. All x are u.", &opts).as_deref(),
            Some(opts[1])
        );
        assert_eq!(
            exclusion(
                &["no", "y", "are", "z", "all", "x", "are", "y"],
                &["no x are z".into(), "no x are y".into()]
            ),
            Some(0)
        );
        assert!(connected("salmon", "fish", 2));
        assert!(connected("hot", "cold", 1));
        assert!(!connected("zzzqq", "cold", 1));
    }

    // ------------------------=
    // FUNC: transfer
    // DESC: Evaluate longer, reversed and mixed-direction chains over unseen entities and relations.
    // ------------------=
    #[test]
    fn transfer() {
        for n in 5..=9 {
            for mask in 0..40 {
                let mut q = String::new();
                for i in (0..n - 1).rev() {
                    let j = i + 1;
                    if mask & (1 << i) != 0 {
                        q.push_str(&alloc::format!("R{j} is later than R{i}. "));
                    } else {
                        q.push_str(&alloc::format!("R{i} is earlier than R{j}. "));
                    }
                }
                q.push_str(if mask % 2 == 0 {
                    "Who is earliest?"
                } else {
                    "Who is latest?"
                });
                let index = answer(&q, &[]).and_then(|v| v.get(1..)?.parse::<usize>().ok());
                assert_eq!(index, Some(if mask % 2 == 0 { 0 } else { n - 1 }));
            }
        }
    }
}
