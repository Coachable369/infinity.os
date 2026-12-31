//! Decimal recurrent inference. The same trained cell predicts every digit and signed carry.
use alloc::{string::String, vec::Vec};
const NET: &[u8; (26 * 96 + 96 + 96 * 30 + 30) * 4] =
    include_bytes!("../artifacts/horizon/cell.bin");

// ------------------------=
// FUNC: weight
// DESC: Read a little-endian parameter without alignment assumptions.
// ------------------=
fn weight(i: usize) -> f32 {
    f32::from_le_bytes(NET[4 * i..4 * i + 4].try_into().unwrap())
}

// ------------------------=
// FUNC: column
// DESC: Infer one of thirty digit and carry pairs with a confidence margin.
// ------------------=
fn column(mode: usize, a: u8, b: u8, carry: i8) -> Option<(u8, i8)> {
    let indices = [
        a as usize,
        10 + b as usize,
        (21 + carry) as usize,
        23 + mode,
    ];
    let mut h = [0f32; 96];
    for (i, v) in h.iter_mut().enumerate() {
        let mut sum = weight(26 * 96 + i);
        for j in indices {
            sum += weight(26 * i + j);
        }
        *v = sum.max(0.);
    }
    let (mut best, mut second, mut id) = (f32::NEG_INFINITY, f32::NEG_INFINITY, 0);
    for i in 0..30 {
        let mut score = weight(27 * 96 + 96 * 30 + i);
        for (j, v) in h.iter().enumerate() {
            score += weight(27 * 96 + 96 * i + j) * v;
        }
        if score > best {
            second = best;
            best = score;
            id = i;
        } else {
            second = second.max(score);
        }
    }
    (best - second > 2.).then_some(((id % 10) as u8, (id / 10) as i8 - 1))
}

// ------------------------=
// FUNC: predict
// DESC: Apply the shared network from units upward, retaining the sign with decimal complement.
// ------------------=
pub(crate) fn predict(mode: usize, a: &str, b: &str) -> Option<String> {
    if mode > 2
        || [a, b]
            .iter()
            .any(|s| s.is_empty() || s.len() > 64 || !s.bytes().all(|x| x.is_ascii_digit()))
    {
        return None;
    }
    let mut x = a.bytes().rev().chain(core::iter::repeat(b'0'));
    let mut y = b.bytes().rev().chain(core::iter::repeat(b'0'));
    let mut digits = Vec::new();
    let mut carry = 0;
    for _ in 0..a.len().max(b.len()) + 1 {
        let (digit, next) = column(mode, x.next()? - b'0', y.next()? - b'0', carry)?;
        digits.push(digit);
        carry = next;
    }
    if carry < 0 {
        let mut borrow = 0;
        for d in &mut digits {
            (*d, borrow) = column(1, 0, *d, borrow)?;
        }
    }
    while digits.len() > 1 && digits.last() == Some(&0) {
        digits.pop();
    }
    let mut text = String::new();
    if carry < 0 {
        text.push('-');
    }
    text.extend(digits.iter().rev().map(|n| (b'0' + n) as char));
    Some(text)
}

// ------------------------=
// FUNC: sequence
// DESC: Check one shared learned progression against each observed term before extending the series.
// ------------------=
pub(crate) fn sequence(terms: &[&str]) -> Option<String> {
    if !(3..=16).contains(&terms.len()) {
        return None;
    }
    // Three points suffice for a constant step. Require a second observation
    // of a nonlinear rule and decline if fitting rules disagree on the future.
    let mut candidate = None;
    for rule in 0..if terms.len() == 3 { 1 } else { 3 } {
        let advance = |a: &str, b: &str| match rule {
            0 => predict(2, a, b),
            1 => predict(0, b, b),
            _ => predict(0, a, b),
        };
        if terms
            .windows(3)
            .all(|w| advance(w[0], w[1]).as_deref() == Some(w[2]))
            && (rule != 1 || predict(0, terms[0], terms[0]).as_deref() == Some(terms[1]))
        {
            let next = advance(terms[terms.len() - 2], terms[terms.len() - 1])?;
            if candidate.as_ref().is_some_and(|prior| prior != &next) {
                return None;
            }
            candidate = Some(next);
        }
    }
    // Periodic increments. Require a repeated observation and reject competing continuations.
    if terms.len() >= 4 {
        let deltas: Vec<_> = terms
            .windows(2)
            .map(|w| predict(1, w[1], w[0]))
            .collect::<Option<_>>()?;
        for period in 2..=deltas.len() / 2 + 1 {
            if deltas.len() < period * 2 - 1
                || !deltas
                    .iter()
                    .skip(period)
                    .eq(deltas.iter().take(deltas.len() - period))
            {
                continue;
            }
            let inc = &deltas[deltas.len() % period];
            let last = terms.last()?;
            let next = match inc.strip_prefix('-') {
                Some(n) => predict(1, last, n)?,
                None => predict(0, last, inc)?,
            };
            if candidate.as_ref().is_some_and(|v| v != &next) {
                return None;
            }
            candidate = Some(next);
        }
    }
    candidate
}

#[cfg(test)]
mod tests {
    use super::*;
    // ------------------------=
    // FUNC: transitions
    // DESC: Check all exported transitions against independent integer labels and wide signed rollouts.
    // ------------------=
    #[test]
    fn transitions() {
        for a in 0..10u8 {
            for b in 0..10u8 {
                for c in -1..=1i8 {
                    for (m, v) in [a as i8 + b as i8, a as i8 - b as i8, 2 * b as i8 - a as i8]
                        .iter()
                        .enumerate()
                    {
                        let (digit, next) = column(m, a, b, c).unwrap();
                        assert_eq!(digit as i8 + 10 * next, v + c);
                    }
                }
            }
        }
        for a in [0, 1, 9, 11, 70, 1337, 99999999, 1000000000000000i64] {
            for b in [0, 9, 99, 1001, 1000000001i64] {
                for (m, v) in [a + b, a - b, 2 * b - a].iter().enumerate() {
                    let r = predict(m, &alloc::format!("{a}"), &alloc::format!("{b}")).unwrap();
                    assert_eq!(r.parse::<i64>(), Ok(*v));
                }
            }
        }
        assert!(sequence(&["2", "4", "8"]).is_none());
        assert_eq!(
            sequence(&["9", "7", "12", "10", "15"])
                .unwrap()
                .parse::<i32>(),
            Ok(13)
        );
        assert_eq!(
            sequence(&["2", "4", "7", "12", "14", "17"])
                .unwrap()
                .parse::<i32>(),
            Ok(22)
        );
        for (input, output) in [
            (["13", "26", "52", "104"], 208),
            (["5", "9", "14", "23"], 37),
        ] {
            assert_eq!(sequence(&input).unwrap().parse::<u32>(), Ok(output));
        }
        assert!(sequence(&["8", "26", "52", "104"]).is_none());
        assert!(predict(3, "4", "1").is_none());
        assert!(predict(0, &"8".repeat(65), "3").is_none());
    }
}
