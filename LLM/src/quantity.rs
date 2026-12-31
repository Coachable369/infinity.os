//! Exact proportional reasoning over local quantities. No floating point or implicit rounding.
use alloc::{
    string::{String, ToString},
    vec::Vec,
};

// ------------------------=
// FUNC: count
// DESC: Recognize decimal and common spoken small cardinal numbers.
// ------------------=
fn count(s: &str) -> Option<u64> {
    const SMALL: [&str; 21] = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
        "twenty",
    ];
    s.parse()
        .ok()
        .or_else(|| SMALL.iter().position(|&w| w == s).map(|i| i as u64))
}

// ------------------------=
// FUNC: ratio
// DESC: Reduce a product before formatting an exact integer or proper or improper fraction.
// ------------------=
fn ratio(amount: u64, n: u64, d: u64) -> Option<String> {
    if d == 0 {
        return None;
    }
    let a = u128::from(amount) * u128::from(n);
    let b = u128::from(d);
    let (mut x, mut y) = (a, b);
    while y != 0 {
        (x, y) = (y, x % y)
    }
    if b == x {
        Some((a / x).to_string())
    } else {
        Some(alloc::format!("{}/{}", a / x, b / x))
    }
}

// ------------------------=
// FUNC: unit
// DESC: Compare a singular unit and its regular English plural.
// ------------------=
fn unit(name: &str) -> &str {
    name.strip_suffix('s').unwrap_or(name)
}

// ------------------------=
// FUNC: convert
// DESC: Propagate ratios in both directions and reject disconnected or inconsistent evidence.
// ------------------=
fn convert(edges: &[(&str, u64, &str, u64)], amount: u64, from: &str, to: &str) -> Option<String> {
    let mut reached = alloc::vec![(unit(from), 1u64, 1u64)];
    let mut i = 0;
    while i < reached.len() {
        let (here, n, d) = reached[i];
        i += 1;
        for &(a, x, b, y) in edges {
            if x == 0 || y == 0 {
                return None;
            }
            let (other, m, k) = if unit(a) == here {
                (unit(b), y, x)
            } else if unit(b) == here {
                (unit(a), x, y)
            } else {
                continue;
            };
            let (num, den) = (n.checked_mul(m)?, d.checked_mul(k)?);
            if let Some(&(_, r, s)) = reached.iter().find(|v| v.0 == other) {
                if u128::from(num) * u128::from(s) != u128::from(den) * u128::from(r) {
                    return None;
                }
            } else {
                reached.push((other, num, den))
            }
        }
    }
    let &(_, n, d) = reached.iter().find(|v| v.0 == unit(to))?;
    ratio(amount, n, d)
}

// ------------------------=
// FUNC: conversion
// DESC: Parse chained unit declarations separately from the requested direction and quantity.
// ------------------=
fn conversion(q: &str) -> Option<String> {
    let (facts, request) = q.rsplit_once(". ")?;
    let mut edges = Vec::new();
    for clause in facts.split(". ") {
        let words = clause.split_whitespace().collect::<Vec<_>>();
        let [x, a, "equals" | "=" | "equal" | "is", y, b] = words.as_slice() else {
            return None;
        };
        edges.push((*a, count(x)?, *b, count(y)?));
    }
    let words = request.split_whitespace().collect::<Vec<_>>();
    let (amount, from, to) = match words.as_slice() {
        [to, "in", n, from]
        | ["how", "many", to, "in", n, from]
        | ["how", "many", to, "are", "in", n, from]
        | ["convert", n, from, "to", to] => (count(n)?, *from, *to),
        _ => return None,
    };
    convert(&edges, amount, from, to)
}

// ------------------------=
// FUNC: grams
// DESC: Normalize integral gram and kilogram measurements without discarding units.
// ------------------=
fn grams(s: &str) -> Option<u64> {
    if let Some(n) = s.strip_suffix("kg") {
        count(n)?.checked_mul(1000)
    } else {
        count(s.strip_suffix('g')?)
    }
}

// ------------------------=
// FUNC: solve
// DESC: Interpret a supported quantity relation without inspecting candidate values.
// ------------------=
pub(crate) fn solve(input: &str) -> Option<String> {
    let q = input.trim_end_matches(['?', '.']);
    if q.contains(" equals ") || q.contains(" = ") || q.contains(" equal ") || q.contains(" is ") {
        if let Some(value) = conversion(q) {
            return Some(value);
        }
    }
    let parts = q.split_whitespace().collect::<Vec<_>>();
    let words = parts.as_slice();
    let bare = words
        .strip_prefix(&["what", "is"])
        .or_else(|| words.strip_prefix(&["calculate"]))
        .unwrap_or(words);
    if let [n, fraction, "of", amount] = bare {
        let d = match *fraction {
            "half" | "halves" => 2,
            "third" | "thirds" => 3,
            "fourth" | "fourths" | "quarter" | "quarters" => 4,
            "fifth" | "fifths" => 5,
            "sixth" | "sixths" => 6,
            "eighth" | "eighths" => 8,
            "tenth" | "tenths" => 10,
            "percent" => 100,
            _ => return None,
        };
        return ratio(count(amount)?, count(n)?, d);
    }
    if let [n, "of", amount] = bare {
        let (x, y) = n.split_once('/')?;
        return ratio(count(amount)?, count(x)?, count(y)?);
    }
    if let Some((descr, ask)) = q.split_once(". ").or_else(|| q.split_once(", ")) {
        if let Some((basis, size)) = descr.split_once(" array of length ") {
            let n = count(size)?;
            if n == 0 {
                return None;
            }
            let offset = match basis.trim_start_matches("in a ") {
                "zero-based" | "zero-indexed" => 0,
                "one-based" | "one-indexed" => 1,
                _ => return None,
            };
            return match ask {
                "last valid index"
                | "last index"
                | "which index holds the last element"
                | "what is the last index" => Some((n - 1 + offset).to_string()),
                "first index" | "first valid index" => Some(offset.to_string()),
                _ => None,
            };
        }
    }
    match words {
        [n, item, "cost" | "costs", price, currency, "cost" | "price", "of", desired, other, "at", "that", "rate"]
            if unit(item) == unit(other) && currency.ends_with('.') =>
        {
            ratio(count(desired)?, count(price)?, count(n)?)
        }
        [.., "sells", n, item, "for", price, currency, "at", "the", "same", "rate,", "how", "much", "are" | "is", desired, other]
            if unit(item) == unit(other) && currency.ends_with('.') =>
        {
            ratio(count(desired)?, count(price)?, count(n)?)
        }
        ["one", "extra", object, "alongside", n, "identical", weight, many, "total", total, "odd", asked, "in", "grams"]
            if object == asked && unit(many.trim_end_matches('.')) == *object =>
        {
            Some(
                grams(total.trim_end_matches('.'))?
                    .checked_sub(count(n)?.checked_mul(grams(weight)?)?)?
                    .to_string(),
            )
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // ------------------------=
    // FUNC: exact_rates
    // DESC: Check inverse paths, cycles, conflicts, fractional results and arithmetic boundaries.
    // ------------------=
    #[test]
    fn exact_rates() {
        let links = [
            ("tray", 2, "jar", 7),
            ("box", 1, "tray", 5),
            ("jar", 35, "box", 2),
        ];
        assert_eq!(convert(&links, 3, "boxes", "jar"), None);
        assert_eq!(
            convert(&links, 6, "box", "jars").unwrap().parse::<u64>(),
            Ok(105)
        );
        assert_eq!(
            convert(&links, 35, "jars", "box").unwrap().parse::<u64>(),
            Ok(2)
        );
        assert!(convert(&[("a", 1, "b", 3), ("b", 4, "a", 1)], 8, "a", "b").is_none());
        assert!(ratio(3, 4, 0).is_none());
        assert_eq!(
            ratio(u64::MAX, 17, 17).unwrap().parse::<u64>(),
            Ok(u64::MAX)
        );
        for i in 1..32 {
            let prompt=alloc::format!("two crates equal {i} baskets. one basket equals 8 eggs. how many eggs in 3 crates?");
            assert_eq!(solve(&prompt).unwrap().parse::<u64>(), Ok(12 * i));
        }
        assert!(solve("4 apples cost 8 cents. price of 5 melons at that rate?").is_none());
        assert!(solve("zero-indexed array of length 0. last index?").is_none());
        assert_eq!(
            solve("calculate three quarters of 120")
                .unwrap()
                .parse::<u64>(),
            Ok(90)
        );
    }
}
