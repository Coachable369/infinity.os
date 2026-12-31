//! Quantized, normalized word embeddings. Inference needs only the candidate's resident weights.
use crate::orbit::Error;
const ROW: usize = 120;
pub(crate) struct Meaning<'a>(&'a [u8]);

impl<'a> Meaning<'a> {
    // ------------------------=
    // FUNC: load
    // DESC: Validate row boundaries and strict token order for bounded resident lookup.
    // ------------------=
    pub fn load(raw: &'a [u8]) -> Result<Self, Error> {
        let data = raw.strip_prefix(b"ORBL01\0\0").ok_or(Error::Model)?;
        let rows = data.get(4..).ok_or(Error::Model)?;
        let count = u32::from_le_bytes(data[..4].try_into().unwrap()) as usize;
        if count == 0 || rows.len() != count.checked_mul(ROW).ok_or(Error::Model)? {
            return Err(Error::Model);
        }
        let mut prev = &[][..];
        for row in rows.chunks_exact(ROW) {
            if row[0] == 0 || &row[..24] <= prev || row[24..].iter().all(|v| *v == 0) {
                return Err(Error::Model);
            }
            prev = &row[..24];
        }
        Ok(Self(rows))
    }
    // ------------------------=
    // FUNC: embedding
    // DESC: Resolve one ordinary alphabetic token without retaining user strings.
    // ------------------=
    fn embedding(&self, token: &str) -> Option<&[u8]> {
        if token.len() > 24 || !token.bytes().all(|b| b.is_ascii_alphabetic()) {
            return None;
        }
        let mut key = [0u8; 24];
        for (v, b) in key.iter_mut().zip(token.bytes()) {
            *v = b.to_ascii_lowercase();
        }
        let (mut lo, mut hi) = (0, self.0.len() / ROW);
        while lo < hi {
            let mid = (lo + hi) / 2;
            let row = &self.0[mid * ROW..(mid + 1) * ROW];
            match row[..24].cmp(&key) {
                core::cmp::Ordering::Equal => return Some(&row[24..]),
                core::cmp::Ordering::Less => lo = mid + 1,
                core::cmp::Ordering::Greater => hi = mid,
            }
        }
        None
    }
    // ------------------------=
    // FUNC: compare
    // DESC: Extract two terms from a positive similarity question and return a signed choice margin.
    // ------------------=
    pub fn compare(&self, raw: &[u8], text: &crate::orbit::Model) -> Option<f32> {
        if raw.len() > 256 {
            return None;
        }
        let prompt = core::str::from_utf8(raw).ok()?;
        let (body, choices) = prompt.split_once('?')?;
        let options = choices.trim_start().as_bytes().get(..12)?;
        let sign = if options.eq_ignore_ascii_case(b"A) Yes B) No") {
            1.
        } else if options.eq_ignore_ascii_case(b"A) No B) Yes") {
            -1.
        } else {
            return None;
        };
        let mut terms = [""; 2];
        let mut found = 0;
        let mut relation = false;
        for w in body.split_ascii_whitespace() {
            if [
                "meaning",
                "mean",
                "similar",
                "synonym",
                "synonyms",
                "equivalent",
                "meanings",
                "sense",
                "alike",
            ]
            .iter()
            .any(|x| w.eq_ignore_ascii_case(x))
            {
                relation = true;
            } else if ![
                "a", "an", "the", "is", "are", "do", "does", "and", "to", "of", "in", "be", "have",
                "could", "same", "as", "word", "words", "with", "roughly", "close",
            ]
            .iter()
            .any(|x| w.eq_ignore_ascii_case(x))
            {
                *terms.get_mut(found)? = w;
                found += 1;
            }
        }
        if !relation || found != 2 {
            return None;
        }
        let a = self.embedding(terms[0])?;
        let b = self.embedding(terms[1])?;
        let dot: i32 = a
            .iter()
            .zip(b)
            .map(|(&u, &v)| u as i8 as i32 * v as i8 as i32)
            .sum();
        let similarity = dot as f32 / (127. * 127.);
        // Low cosine similarity can reflect a missing sense. Keep familiar
        // language with the contextual encoder unless there is strong support.
        let familiar = terms.iter().all(|word| {
            let mut key = [0u8; 24];
            key[..word.len()].copy_from_slice(word.as_bytes());
            key.make_ascii_lowercase();
            text.vocab[6..text.count]
                .binary_search_by(|&p| text.word(p).cmp(&key[..word.len()]))
                .is_ok()
        });
        if familiar && similarity < 0.4 {
            return None;
        }
        Some(sign * (similarity - 0.32) * 12.)
    }
}
