//! Apply a learned one-step set intersection repeatedly over a directed graph.

// ------------------------=
// FUNC: symbol
// DESC: Parse a single vertex without accepting prefixes or truncating names.
// ------------------=
fn symbol(s: &str) -> Option<usize> {
    let [c] = *s.trim().as_bytes() else {
        return None;
    };
    c.is_ascii_lowercase().then(|| usize::from(c - b'a'))
}

// ------------------------=
// FUNC: infer
// DESC: Compose neural messages over bounded arbitrary directed walks, retaining cycles and repeated nodes.
// ------------------=
pub(crate) fn infer(body: &str, score: impl Fn(&[f32; 128]) -> f32) -> Option<f32> {
    let (graph, question) = body.split_once(". ")?;
    let links = graph
        .strip_prefix("directed edges: ")
        .or_else(|| graph.strip_prefix("links: "))
        .or_else(|| graph.strip_prefix("edges: "))?;
    let (query, limit) = question.rsplit_once(" in ")?;
    let count = limit
        .strip_suffix(" steps")
        .or_else(|| limit.strip_suffix(" step"))?;
    let bounded = count.starts_with("at most ");
    let n: usize = count
        .strip_prefix("at most ")
        .or_else(|| count.strip_prefix("exactly "))?
        .parse()
        .ok()?;
    if n > 16 {
        return None;
    }
    let (source, target) = if let Some(q) = query.strip_prefix("can i reach ") {
        let (t, s) = q.split_once(" from ")?;
        (symbol(s)?, symbol(t)?)
    } else {
        let (s, t) = query.strip_prefix("can i go from ")?.split_once(" to ")?;
        (symbol(s)?, symbol(t)?)
    };
    let mut incoming = [0u32; 26];
    for link in links.split(',') {
        let (s, t) = link.split_once('>')?;
        incoming[symbol(t)?] |= 1 << symbol(s.trim_end_matches('-'))?;
    }
    let mut active = 1u32 << source;
    let mut result = if source == target { 1. } else { -1. };
    for step in 0..n {
        let mut next = 0u32;
        for (i, &edges) in incoming.iter().enumerate() {
            if step + 1 == n && i != target {
                continue;
            }
            let mut margin = -1e6f32;
            for shift in [0, 12, 24] {
                let a = active >> shift;
                let b = edges >> shift;
                if a & 4095 == 0 || b & 4095 == 0 {
                    continue;
                }
                let mut x = [0.; 128];
                for j in 0..12 {
                    let state = ((a >> j) & 1) | (((b >> j) & 1) << 1);
                    x[j * 4 + state as usize] = 1.;
                }
                margin = margin.max(score(&x));
            }
            if margin > 0. {
                next |= 1 << i
            }
            if i == target {
                result = if bounded {
                    f32::max(result, margin)
                } else {
                    margin
                }
            }
        }
        active = next;
        if (bounded && result > 0.) || active == 0 {
            break;
        }
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    // ------------------------=
    // FUNC: dependency_bounds
    // DESC: Exercise cycles, interventions, cross-block requirements, missing inputs and invalid identifiers.
    // ------------------=
    #[test]
    fn dependency_bounds() {
        let query = |s| {
            dependency(s, |x| {
                if x[..48].chunks_exact(4).any(|r| r[3] > 0.) {
                    1.
                } else {
                    -1.
                }
            })
        };
        assert_eq!(
            query("available: z. rules: b needs a and z; a needs z or y. is b available"),
            Some(1.)
        );
        assert_eq!(query("available: z. rules: b needs a and z; a needs z or y. with a disabled, is b available"),Some(-1.));
        assert_eq!(
            query("available: x. rules: a needs y or b; b needs a and x. is a available"),
            Some(-1.)
        );
        assert_eq!(
            query("available: a. rules: b needs a and c. is b available"),
            Some(-1.)
        );
        assert_eq!(
            query("available: aa. rules: b needs a. is b available"),
            None
        );
    }
    // ------------------------=
    // FUNC: walk_bounds
    // DESC: Check cycles, empty frontiers, cross-block symbols, zero hops and malformed requests.
    // ------------------=
    #[test]
    fn walk_bounds() {
        let score = |x: &[f32; 128]| {
            if x[..48].chunks_exact(4).any(|v| v[3] > 0.) {
                1.
            } else {
                -1.
            }
        };
        let query = |q: &str| infer(q, score).map(|v| v > 0.);
        assert_eq!(
            query("edges: a>z,z>m,m>a. can i reach a from a in exactly 3 steps"),
            Some(true)
        );
        assert_eq!(
            query("edges: a>z,z>m,m>a. can i reach z from a in exactly 3 steps"),
            Some(false)
        );
        assert_eq!(
            query("edges: a>z,z>m,m>a. can i reach z from a in at most 3 steps"),
            Some(true)
        );
        assert_eq!(
            query("edges: a>z. can i reach z from a in exactly 2 steps"),
            Some(false)
        );
        assert_eq!(
            query("edges: a>z. can i reach a from a in exactly 0 steps"),
            Some(true)
        );
        assert_eq!(
            query("edges: a>z. can i reach a from a in exactly 17 steps"),
            None
        );
        assert_eq!(
            query("edges: ab>z. can i reach a from a in exactly 3 steps"),
            None
        );
    }
}

// ------------------------=
// FUNC: dependency
// DESC: Propagate availability to a fixed point. Learn disjunction by intersection and conjunction by its dual.
// ------------------=
pub(crate) fn dependency(body: &str, score: impl Fn(&[f32; 128]) -> f32) -> Option<f32> {
    let spec = body.rsplit_once(". available: ").map_or(body, |(_, s)| s);
    let spec = spec.strip_prefix("available: ").unwrap_or(spec);
    let (given, rest) = spec.split_once(". rules: ")?;
    let (clauses, question) = rest.split_once(". ")?;
    let (disabled, query) = if let Some(q) = question.strip_prefix("with ") {
        let (key, q) = q.split_once(" disabled, ")?;
        (1u32 << symbol(key)?, q)
    } else {
        (0, question)
    };
    let target = symbol(query.strip_prefix("is ")?.strip_suffix(" available")?)?;
    let mut active = 0u32;
    for word in given.split(',') {
        active |= 1 << symbol(word)?;
    }
    active &= !disabled;
    let mut rules = [(0u32, 0u32, false); 32];
    let mut count = 0;
    for clause in clauses.split(';') {
        let (dest, terms) = clause.trim().split_once(" needs ")?;
        let all = terms.contains(" and ");
        let mut required = 0;
        for term in terms.split(if all { " and " } else { " or " }) {
            required |= 1 << symbol(term)?;
        }
        *rules.get_mut(count)? = (1 << symbol(dest)?, required, all);
        count += 1;
    }
    for _ in 0..26 {
        let mut next = active;
        for &(dest, required, all) in &rules[..count] {
            if (active | disabled) & dest != 0 {
                continue;
            }
            let observed = if all { !active } else { active };
            let overlap = (0..26).step_by(12).any(|shift| {
                let left = (observed >> shift) & 4095;
                let right = (required >> shift) & 4095;
                if left == 0 || right == 0 {
                    return false;
                }
                let mut x = [0.; 128];
                for j in 0..12 {
                    let state = ((left >> j) & 1) | (((right >> j) & 1) << 1);
                    x[j * 4 + state as usize] = 1.;
                }
                score(&x) > 0.
            });
            if overlap != all {
                next |= dest;
            }
        }
        if next == active {
            break;
        }
        active = next;
    }
    Some(if active & (1 << target) != 0 { 1. } else { -1. })
}
