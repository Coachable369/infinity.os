//! Compare relations over triples, prototype sets and anonymous membership regions.
use crate::meaning::Meaning;

// ------------------------=
// FUNC: members
// DESC: Parse one finite set of single ASCII symbols. Repetitions have no effect.
// ------------------=
fn members(s: &str) -> Option<u64> {
    let mut bits = 0;
    for term in s
        .trim()
        .strip_prefix('{')?
        .strip_suffix('}')?
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
    {
        let [letter] = *term.as_bytes() else {
            return None;
        };
        let idx = match letter {
            b'a'..=b'z' => letter - b'a',
            b'0'..=b'9' => letter - b'0' + 26,
            _ => return None,
        };
        bits |= 1 << idx;
    }
    Some(bits)
}

// ------------------------=
// FUNC: regions
// DESC: Encode observations independently of symbol names and ordering. Decline unidentified regions.
// ------------------=
fn regions(clause: &str, out: &mut [f32]) -> Option<()> {
    let (inputs, result) = clause
        .split_once(" give ")
        .or_else(|| clause.split_once(" yield "))?;
    let (a, b) = inputs.split_once(" and ")?;
    let (a, b, c) = (members(a)?, members(b)?, members(result)?);
    if c & !(a | b) != 0 {
        return None;
    }
    for (i, part) in [a & !b, a & b, b & !a].into_iter().enumerate() {
        if part == 0 || (part & c != 0 && part & c != part) {
            return None;
        }
        out[2 * i] = part.count_ones() as f32 / (a | b).count_ones() as f32;
        out[2 * i + 1] = f32::from(part & c != 0);
    }
    Some(())
}

// ------------------------=
// FUNC: representations
// DESC: Preserve the training layout of pairwise products, missing-vector indicators and pooled similarities.
// ------------------=
fn representations(text: &Meaning, terms: &[&str], x: &mut [f32; 128]) -> Option<()> {
    let mut rows = [&[][..]; 4];
    for (row, t) in rows.iter_mut().zip(terms) {
        *row = text.embedding(t)?.1.get(..296)?;
    }
    let rows = &rows[..terms.len()];
    let mut at = 1;
    for range in [0..96, 96..296] {
        let start = at;
        for (i, a) in rows.iter().enumerate() {
            for b in &rows[i + 1..] {
                let sum: i32 = a[range.clone()]
                    .iter()
                    .zip(&b[range.clone()])
                    .map(|(&a, &b)| a as i8 as i32 * b as i8 as i32)
                    .sum();
                x[at] = 4. * sum as f32 / (127. * 127.);
                at += 1;
            }
        }
        for row in rows {
            let energy: i32 = row[range.clone()]
                .iter()
                .map(|&b| (b as i8 as i32).pow(2))
                .sum();
            x[at] = libm::sqrtf(energy as f32) / 127.;
            at += 1;
        }
        if terms.len() == 4 {
            x.copy_within(start..start + 3, at);
            x[at..at + 3].sort_unstable_by(f32::total_cmp);
            at += 3;
        }
    }
    Some(())
}

// ------------------------=
// FUNC: classify
// DESC: Extract arguments and defer the decision to the selected learned expert.
// ------------------=
pub(crate) fn classify(
    body: &str,
    text: &Meaning,
    score: impl Fn(usize, &[f32; 128]) -> f32,
) -> Option<f32> {
    let mut x = [0.; 128];
    x[0] = 1.;
    if body.starts_with('{') {
        let mut parts = body.split('.').map(str::trim);
        regions(parts.next()?, &mut x[1..7])?;
        regions(parts.next()?, &mut x[7..13])?;
        if !matches!(
            parts.next()?,
            "is the same set rule used" | "do both use the same rule" | "is the rule the same"
        ) || parts.next().is_some()
        {
            return None;
        }
        return Some(score(0, &x));
    }
    let mut w = [""; 14];
    let mut n = 0;
    for word in body.split_ascii_whitespace() {
        *w.get_mut(n)? = word.trim_matches([',', '\'', '"']);
        n += 1;
    }
    match &w[..n] {
        ["is", a, "closer", "in", "meaning", "to", b, "than", "to", c]
        | ["is", a, "more", "similar", "to", b, "than", "to", c]
        | ["is", a, "closer", "to", b, "than", "to", c, "in", "meaning"] => {
            if b == c {
                return None;
            }
            representations(text, &[a, b, c], &mut x)?;
            let positive = score(1, &x);
            for offset in [1, 7] {
                x.swap(offset, offset + 1);
                x.swap(offset + 4, offset + 5);
            }
            Some((positive - score(1, &x)) * 0.5)
        }
        ["does", a, "fit", "the", "category", "of", b, c, "and", d]
        | ["does", a, "belong", "with", b, c, "and", d]
        | ["does", a, "go", "with", b, c, "and", d] => {
            let mut examples = [*b, *c, *d];
            examples.sort_unstable();
            let [u, v, w] = examples;
            if u == v || v == w {
                return None;
            }
            representations(text, &[a, u, v, w], &mut x)?;
            Some(score(2, &x))
        }
        _ => None,
    }
}
