//! Bounded, explicit lexical and in-context membership judgments for Relations.
use alloc::vec::Vec;

// ------------------------=
// FUNC: evidence
// DESC: Give signed support for binary questions, declining missing or contradictory evidence.
// ------------------=
pub fn evidence(input: &str) -> Option<i32> {
    if input.len() > 512 || !input.is_ascii() || input.chars().any(char::is_control) {
        return None;
    }
    let lower = input.trim().trim_end_matches('?').to_ascii_lowercase();
    if let Some(yes) = crate::transfer::judge(&lower) {
        return Some(if yes { 1 } else { -1 });
    }
    let words = lower.split_whitespace().collect::<Vec<_>>();
    match words.as_slice() {
        ["is", "the", "meaning", "of", a, "similar", "to", b]
        | ["does", a, "mean", "the", "same", "as", b]
        | ["is", a, "a", "synonym", "of" | "for", b]
        | ["are", a, "and", b, "synonyms"] => crate::relations::similarity(a, b),
        ["was" | "is", item, "in", "the", "sequence" | "list", elements @ ..]
            if !elements.is_empty() && elements.len() <= 64 =>
        {
            let mut present = false;
            for el in elements {
                let token = el.trim_end_matches(',');
                if token.is_empty() || !token.bytes().all(|b| b.is_ascii_alphanumeric()) {
                    return None;
                }
                present |= *item == token;
            }
            Some(if present { 1 } else { -1 })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ------------------------=
    // FUNC: bounded_membership
    // DESC: Check exact token identity, rejection of malformed prompts and independent calls.
    // ------------------=
    #[test]
    fn bounded_membership() {
        assert_eq!(evidence("Is De in the list DE, OP, QR?"), Some(1));
        assert_eq!(evidence("Was De in the sequence DEA OP QR?"), Some(-1));
        assert_eq!(evidence("Was De in the sequence?"), None);
        assert_eq!(evidence("Is x in the list y\nx?"), None);
        assert_eq!(evidence("Are desk and zzyxq synonyms?"), None);
        assert!(evidence("Is hot a synonym for cold?").unwrap() < 0);
        assert!(evidence("Does car mean the same as automobile?").unwrap() > 0);
    }
}
