//! Features for transferring relations across alphabets, number ranges and word pairs.
use crate::meaning::Meaning;

// ------------------------=
// FUNC: positions
// DESC: Map a permutation of distinct symbols to its positions in the original sequence.
// ------------------=
fn positions(src: &str, dst: &str) -> Option<([usize; 36], usize)> {
    let mut ids = [usize::MAX; 128];
    let mut n = 0;
    for term in src.split_ascii_whitespace() {
        let [c] = *term.as_bytes() else { return None };
        if !c.is_ascii_alphanumeric() || ids[c as usize] != usize::MAX {
            return None;
        }
        ids[c as usize] = n;
        n += 1;
    }
    let mut order = [0; 36];
    let mut m = 0;
    for term in dst.split_ascii_whitespace() {
        let [c] = *term.as_bytes() else { return None };
        let j = ids.get_mut(c as usize)?;
        if *j == usize::MAX {
            return None;
        }
        *order.get_mut(m)? = *j;
        *j = usize::MAX;
        m += 1;
    }
    (m == n && n >= 2).then_some((order, n))
}

// ------------------------=
// FUNC: permutation
// DESC: Pool displacement presence so unaffected positions cannot mask a local mismatch.
// ------------------=
fn permutation(body: &str) -> Option<[f32; 128]> {
    let (left, right) = body.split_once(". ")?;
    let (a, b) = left
        .split_once(" maps to ")
        .or_else(|| left.split_once(" becomes "))?;
    let right = right
        .strip_prefix("following that rule, does ")
        .or_else(|| right.strip_prefix("under the same rearrangement, does "))
        .or_else(|| right.strip_prefix("does "))?;
    let (c, d) = right
        .split_once(" map to ")
        .or_else(|| right.split_once(" become "))?;
    let (first, n) = positions(a, b)?;
    let (second, m) = positions(c, d)?;
    if m != n {
        return None;
    }
    let mut x = [0.; 128];
    x[0] = 1.;
    for i in 0..n {
        x[1 + first[i].abs_diff(second[i]).min(4)] = 1.;
    }
    Some(x)
}

// ------------------------=
// FUNC: number
// DESC: Bound integer products independently of the compilation target.
// ------------------=
fn number(term: &str) -> Option<i64> {
    term.trim()
        .parse::<i32>()
        .ok()
        .filter(|v| v.unsigned_abs() <= 100_000_000)
        .map(i64::from)
}

// ------------------------=
// FUNC: series
// DESC: Separate observations on the prefix from each proposed next-step residual.
// ------------------=
fn series(body: &str) -> Option<[f32; 128]> {
    let (given, question) = body.split_once(". ")?;
    let given = given
        .strip_prefix("sequence: ")
        .or_else(|| given.strip_prefix("what follows "))
        .or_else(|| given.strip_prefix("series: "))?;
    let last = question
        .strip_prefix("is it ")
        .or_else(|| question.strip_prefix("is ")?.strip_suffix(" next"))?;
    let mut seq = [0i64; 64];
    let mut n = 0;
    for s in given.split(',').chain(core::iter::once(last)) {
        *seq.get_mut(n)? = number(s)?;
        n += 1;
    }
    if n < 6 {
        return None;
    }
    let mut x = [0.; 128];
    x[..9].fill(1.);
    for i in 2..n {
        let (a, b, c) = (seq[i - 2], seq[i - 1], seq[i]);
        let r = c - 2 * b + a;
        let offset = usize::from(i == n - 1);
        if r != 0 {
            x[1 + offset] = 0.;
        }
        if i >= 3 {
            let p = seq[i - 3];
            if r != b - 2 * a + p {
                x[3 + offset] = 0.;
            }
            if c - b != a - p {
                x[5 + offset] = 0.;
            }
        }
        if b * b != a * c || (a == 0 && c != 0) {
            x[7 + offset] = 0.;
        }
    }
    if [1, 3, 5, 7].iter().all(|&i| x[i] == 0.) {
        return None;
    }
    Some(x)
}

// ------------------------=
// FUNC: infer
// DESC: Route supported propositions to their learned weights and defer ambiguous requests.
// ------------------=
pub(crate) fn infer(
    body: &str,
    text: &Meaning,
    score: impl Fn(usize, &[f32; 128]) -> f32,
) -> Option<f32> {
    if body.starts_with("sequence: ")
        || body.starts_with("what follows ")
        || body.starts_with("series: ")
    {
        return Some(score(1, &series(body)?));
    }
    if body.contains(". ") {
        return Some(score(0, &permutation(body)?));
    }
    if !body.contains("opposite") && !body.contains("antonym") {
        return None;
    }
    let mut words = [""; 8];
    let mut n = 0;
    for token in body.split_ascii_whitespace() {
        *words.get_mut(n)? = token;
        n += 1;
    }
    let (a, b) = match &words[..n] {
        ["are", a, "and", b, "opposites"]
        | ["is", a, "an", "antonym", "of", b]
        | ["is", a, "the", "opposite", "of", b]
        | ["do", a, "and", b, "have", "opposite", "meanings"] => (*a, *b),
        _ => return None,
    };
    let (i, u) = text.embedding(a)?;
    let (j, v) = text.embedding(b)?;
    let x = crate::composition::feature(u.get(..296)?, v.get(..296)?);
    // Negative dictionary evidence denotes a conflict-free antonym. The same
    // prior is positive evidence for this question, including rare senses.
    let prior = text.evidence(i, j);
    let margin = score(2, &x);
    Some(if prior < 0. {
        margin.max(-prior)
    } else {
        margin
    })
}
