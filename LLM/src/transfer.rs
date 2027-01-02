//! Bounded, session-local sequence operations, directed paths and rigid geometry.
use alloc::{string::String, vec::Vec};

#[derive(Default)]
pub(crate) struct Working {
    items: Vec<String>,
}

impl Working {
    // ------------------------=
    // FUNC: apply
    // DESC: Retain one explicit list in RAM, rejecting partial updates and invalid indices.
    // ------------------=
    pub(crate) fn apply(&mut self, input: &str) -> Option<String> {
        if input.len() > 512 || !input.is_ascii() || input.chars().any(char::is_control) {
            return None;
        }
        let stem = input
            .split_once(" A) ")
            .map_or(input, |v| v.0)
            .trim()
            .trim_end_matches(['.', '?']);
        let lower = stem.to_ascii_lowercase();
        for prefix in [
            "remember this list:",
            "remember the sequence:",
            "remember these items:",
        ] {
            if lower.starts_with(prefix) {
                let list: Vec<_> = stem[prefix.len()..]
                    .split([',', ' '])
                    .filter(|s| !s.is_empty())
                    .collect();
                if list.is_empty()
                    || list.len() > 64
                    || list.iter().any(|v| {
                        v.len() > 32 || !v.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
                    })
                {
                    return Some("Please give me 1 to 64 short items.".into());
                }
                self.items = list.into_iter().map(String::from).collect();
                return Some("OK".into());
            }
        }
        if self.items.is_empty() {
            return None;
        }
        let words = lower.split_ascii_whitespace().collect::<Vec<_>>();
        let index = |s: &str| {
            s.parse::<usize>()
                .ok()?
                .checked_sub(1)
                .filter(|&n| n < self.items.len())
        };
        match words.as_slice() {
            ["reverse", "the" | "that", "list" | "sequence"] => self.items.reverse(),
            ["forget" | "clear", "the" | "that", "list" | "sequence"] => self.items.clear(),
            ["swap", "items" | "positions", a, "and", b] => {
                let (i, j) = (index(a)?, index(b)?);
                self.items.swap(i, j);
            }
            ["what", "is", "item", n]
            | ["what", "is", "item", n, "in", "the", "list" | "sequence"] => {
                return self.items.get(index(n)?).cloned()
            }
            ["was" | "is", item, "in", "the", "earlier" | "previous" | "saved", "list" | "sequence"]
            | ["was" | "is", item, "in", "the", "list" | "sequence"] => {
                let found = self.items.iter().any(|s| s.eq_ignore_ascii_case(item));
                return Some(
                    match (input.ends_with(" A) Yes B) No. Answer A or B."), found) {
                        (true, true) => "A",
                        (true, false) => "B",
                        (false, true) => "Yes",
                        (false, false) => "No",
                    }
                    .into(),
                );
            }
            _ => return None,
        }
        Some("OK".into())
    }
}

// ------------------------=
// FUNC: reachable
// DESC: Follow directed edges to a fixed point, allowing cycles and disconnected components.
// ------------------=
fn reachable(q: &str) -> Option<bool> {
    let (network, ask) = q.split_once(". can ")?;
    let edges = network.split_once(':').map_or(network, |v| v.1);
    let (from, to) = ask.trim_end_matches('?').split_once(" reach ")?;
    let valid =
        |x: &str| !x.is_empty() && x.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_');
    let mut pairs = Vec::new();
    for edge in edges.split([',', ';']) {
        let (a, b) = edge.split_once("->")?;
        let (a, b) = (a.trim(), b.trim());
        if !valid(a) || !valid(b) || pairs.len() >= 48 {
            return None;
        }
        pairs.push((a, b));
    }
    if ![from, to]
        .iter()
        .all(|x| pairs.iter().any(|(a, b)| x == a || x == b))
    {
        return None;
    }
    let mut visited = alloc::vec![from];
    let mut pos = 0;
    while let Some(&v) = visited.get(pos) {
        if v == to {
            return Some(true);
        }
        for &(a, b) in &pairs {
            if v == a && !visited.contains(&b) {
                visited.push(b)
            }
        }
        pos += 1;
    }
    Some(false)
}

type Point = [i64; 3];

// ------------------------=
// FUNC: points
// DESC: Bound coordinates so signed distances and scalar triple products remain exact.
// ------------------=
fn points(s: &str) -> Option<Vec<Point>> {
    let mut out = Vec::new();
    for v in s.split_ascii_whitespace() {
        let mut coords = v.trim_matches(['(', ')']).split(',');
        let mut p = [0; 3];
        for c in &mut p {
            *c = coords
                .next()?
                .parse::<i64>()
                .ok()
                .filter(|x| (-100000..=100000).contains(x))?;
        }
        if coords.next().is_some() || out.contains(&p) || out.len() >= 20 {
            return None;
        }
        out.push(p);
    }
    (!out.is_empty()).then_some(out)
}

// ------------------------=
// FUNC: diff
// DESC: Translate a point to a chosen origin.
// ------------------=
fn diff(a: Point, b: Point) -> Point {
    core::array::from_fn(|i| a[i] - b[i])
}

// ------------------------=
// FUNC: dot
// DESC: Evaluate a bounded integer projection.
// ------------------=
fn dot(a: Point, b: Point) -> i64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

// ------------------------=
// FUNC: cross
// DESC: Orient a third basis vector to distinguish rotations from improper reflections.
// ------------------=
fn cross(a: Point, b: Point) -> Point {
    core::array::from_fn(|i| a[(i + 1) % 3] * b[(i + 2) % 3] - a[(i + 2) % 3] * b[(i + 1) % 3])
}

// ------------------------=
// FUNC: signature
// DESC: Project an unordered cloud into an oriented local frame, including collinear clouds.
// ------------------=
fn signature(set: &[Point], origin: Point, u: Point, v: Point) -> Vec<Point> {
    let normal = cross(u, v);
    let mut result: Vec<_> = set
        .iter()
        .map(|&x| {
            let p = diff(x, origin);
            [dot(p, u), dot(p, v), dot(p, normal)]
        })
        .collect();
    result.sort_unstable();
    result
}

// ------------------------=
// FUNC: congruent
// DESC: Compare Gram matrices of candidate frames before testing exact proper rigid motion.
// ------------------=
fn congruent(a: &[Point], b: &[Point]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    if a.len() < 2 {
        return true;
    }
    let u = diff(a[1], a[0]);
    let v = a
        .iter()
        .map(|&p| diff(p, a[0]))
        .find(|&p| cross(u, p) != [0; 3])
        .unwrap_or([0; 3]);
    let target = signature(a, a[0], u, v);
    for &origin in b {
        for &p in b {
            let x = diff(p, origin);
            if dot(x, x) != dot(u, u) {
                continue;
            }
            for &q in b {
                let y = diff(q, origin);
                if dot(y, y) != dot(v, v) || dot(x, y) != dot(u, v) {
                    continue;
                }
                if v == [0; 3] && b.iter().any(|&t| cross(x, diff(t, origin)) != [0; 3]) {
                    continue;
                }
                if signature(b, origin, x, y) == target {
                    return true;
                }
            }
        }
    }
    false
}

// ------------------------=
// FUNC: judge
// DESC: Accept explicit coordinate clouds or directed edges, declining incomplete questions.
// ------------------=
pub(crate) fn judge(q: &str) -> Option<bool> {
    if q.contains("->") {
        return reachable(q);
    }
    if !q.contains("rotation") && !q.contains("rotate") {
        return None;
    }
    let (_, shapes) = q.split_once(['?', ':'])?;
    let (a, b) = shapes.trim_end_matches('?').split_once(" vs ")?;
    Some(congruent(&points(a)?, &points(b)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    // ------------------------=
    // FUNC: reset_session
    // DESC: Exercise the same reset as the CLI before attempting delayed recall.
    // ------------------=
    #[test]
    fn reset_session() {
        use crate::{
            dialogue::Engine,
            general::WEIGHTS,
            horizon::Horizon,
            ariaes::{Model, State},
        };
        let engine = Engine::Dense(Model::load(WEIGHTS).unwrap());
        let mut h = Horizon::default();
        let mut state = State::new();
        h.reason(&engine, &mut state, "Remember this list: juno atlas")
            .unwrap();
        let ask = "What is item 2 in the list?";
        assert_eq!(
            h.reason(&engine, &mut state, ask).unwrap().source,
            crate::dialogue::Source::Relation
        );
        h.reset(&mut state);
        assert!(!h
            .reason(&engine, &mut state, ask)
            .is_ok_and(|r| r.source == crate::dialogue::Source::Relation));
    }

    // ------------------------=
    // FUNC: rigid_motion
    // DESC: Verify non-axis rotation, permutation, chirality, degeneracy and rejected coordinates.
    // ------------------=
    #[test]
    fn rigid_motion() {
        let a = points("0,0,0 5,0,0 0,10,0 0,0,2").unwrap();
        assert!(congruent(&a, &points("3,4,0 -8,6,0 0,0,0 0,0,2").unwrap()));
        assert!(!congruent(
            &a,
            &points("3,4,0 -8,6,0 0,0,0 0,0,-2").unwrap()
        ));
        assert!(congruent(
            &points("0,0,0 2,0,0 3,0,0").unwrap(),
            &points("0,3,0 0,0,0 0,2,0").unwrap()
        ));
        assert!(points("999999,0,0").is_none());
        assert!(points("1,2,3 1,2,3").is_none());
    }
    // ------------------------=
    // FUNC: session
    // DESC: Verify atomic mutation, deletion and isolation independently of generated prose.
    // ------------------=
    #[test]
    fn session() {
        let mut m = Working::default();
        m.apply("Remember this list: D C F");
        m.apply("Swap items 1 and 3");
        m.apply("Swap items 2 and 0");
        assert_eq!(m.items, ["F", "C", "D"]);
        m.apply("Reverse the list.");
        assert_eq!(m.items, ["D", "C", "F"]);
        assert!(Working::default().items.is_empty());
        m.apply("Forget that list");
        assert!(m.items.is_empty());
        assert_eq!(reachable("a->b,b->a,b->c. can a reach c?"), Some(true));
        assert_eq!(reachable("a->b,b->a,b->c. can c reach b?"), Some(false));
        assert_eq!(reachable("a->b. can a reach d?"), None);
    }
}
