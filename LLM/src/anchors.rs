//! Optional prompt normalization. No answers, generated code, user data or system state are stored here.
include!("term.rs");
include!(concat!(env!("OUT_DIR"), "/anchors.rs"));

// ------------------------=
// FUNC: anchor
// DESC: Require a uniquely similar known request. Never replace numeric, negated or programming inputs.
// ------------------=
pub fn anchor(input: &[u8]) -> Option<&'static [u8]> {
    if input.len() > 512 || !input.is_ascii() {
        return None;
    }
    let mut buf = [0; 512];
    let text = &mut buf[..input.len()];
    text.copy_from_slice(input);
    text.make_ascii_lowercase();
    let mut query = [0u16; 20];
    let mut n = 0;
    let mut total = 0u64;
    let mut unknowns = 0;
    for term in text
        .split(|c| c.is_ascii_whitespace() || matches!(c, b'?' | b'.' | b',' | b'!'))
        .filter(|s| !s.is_empty())
    {
        if !term.iter().all(|c| c.is_ascii_alphabetic() || *c == b'\'')
            || matches!(
                term,
                b"no"
                    | b"not"
                    | b"never"
                    | b"without"
                    | b"don't"
                    | b"dont"
                    | b"can't"
                    | b"cannot"
                    | b"except"
                    | b"unless"
                    | b"instead"
                    | b"or"
                    | b"then"
                    | b"and"
                    | b"c"
                    | b"code"
                    | b"write"
                    | b"program"
            )
            || term.ends_with(b"n't")
            || n == query.len()
        {
            return None;
        }
        let term = normalize(term);
        if let Ok(i) = WORDS.binary_search_by(|(w, _)| w.cmp(&term)) {
            if !query[..n].contains(&(i as u16)) {
                query[n] = i as u16;
                n += 1;
                total += WORDS[i].1 as u64;
            }
        } else {
            unknowns += 1;
            if unknowns > 1 {
                return None;
            }
            total += 60000;
        }
    }
    if n < 2 {
        return None;
    }
    let (mut best, mut second, mut out) = (0u64, 0u64, None);
    for &(canonical, forms) in TOPICS {
        let mut score = 0;
        let mut covered = 0u32;
        for &form in forms {
            let (mut weight, mut shared, mut matches) = (0, 0, 0);
            for &id in form {
                let w = WORDS[id as usize].1 as u64;
                weight += w;
                if let Some(index) = query[..n].iter().position(|&v| v == id) {
                    covered |= 1 << index;
                    shared += w;
                    matches += 1;
                }
            }
            if matches >= 2 {
                score = score.max(2000 * shared / (weight + total));
            }
        }
        let coverage: u64 = query[..n]
            .iter()
            .enumerate()
            .filter(|(i, _)| covered & (1 << i) != 0)
            .map(|(_, &id)| WORDS[id as usize].1 as u64)
            .sum();
        if score > 0 && coverage >= 45000 {
            score = (score * 2 + 1000 * coverage / total) / 3;
        } else {
            continue;
        }
        if score > best {
            second = best;
            best = score;
            out = Some(canonical)
        } else {
            second = second.max(score)
        }
    }
    if best >= 650 && best >= second + 60 {
        out
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // ------------------------=
    // FUNC: preserve_intent
    // DESC: Keep related but opposite intents distinct and abstain on compound, code and numeric inputs.
    // ------------------=
    #[test]
    fn preserve_intent() {
        let cancel = anchor(b"cancel an image").unwrap();
        let create = anchor(b"make an image").unwrap();
        assert_ne!(cancel.as_ptr(), create.as_ptr());
        assert_eq!(
            anchor(b"stop generating images").unwrap().as_ptr(),
            cancel.as_ptr()
        );
        for prompt in [
            b"don't cancel an image".as_slice(),
            b"python print 42",
            b"open a file then cancel an image",
            b"write python code",
            b"what is 3 * 2",
            b"\xff",
            &[b'a'; 513],
        ] {
            assert!(anchor(prompt).is_none());
        }
    }
}
