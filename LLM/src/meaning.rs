//! Quantized, normalized word embeddings. Inference needs only the candidate's resident weights.
use crate::induction::{Heads, BYTES};
use crate::ariaes::Error;
const ROW: usize = 120;
pub(crate) struct Meaning<'a> {
    data: &'a [u8],
    stride: usize,
    context: Option<[f32; 3]>,
    pub heads: Option<Heads<'a>>,
    senses: &'a [u8],
    reciprocal: &'a [u8],
    effects: [f32; 2],
}

impl<'a> Meaning<'a> {
    // ------------------------=
    // FUNC: load
    // DESC: Validate row boundaries and strict token order for bounded resident lookup.
    // ------------------=
    pub fn load(raw: &'a [u8]) -> Result<Self, Error> {
        let mut effects = [0.; 2];
        let mut senses = &[][..];
        let extended = if let Some(b) = raw.strip_prefix(b"ORBL04\0\0") {
            let header = b.get(..12).ok_or(Error::Model)?;
            let entries = u32::from_le_bytes(header[..4].try_into().unwrap()) as usize;
            for (value, bytes) in effects.iter_mut().zip(header[4..].chunks_exact(4)) {
                *value = f32::from_le_bytes(bytes.try_into().unwrap());
            }
            if entries == 0
                || !(-16.0..0.0).contains(&effects[0])
                || !(0. < effects[1] && effects[1] < 16.)
            {
                return Err(Error::Model);
            }
            let len = entries.checked_mul(8).ok_or(Error::Model)?;
            senses = b[12..].get(..len).ok_or(Error::Model)?;
            Some(&b[12 + len..])
        } else {
            raw.strip_prefix(b"ORBL03\0\0")
        };
        let (data, stride, context) =
            if let Some(body) = raw.strip_prefix(b"ORBL02\0\0").or(extended) {
                let mut values = [0.; 3];
                for (dst, chunk) in values
                    .iter_mut()
                    .zip(body.get(4..16).ok_or(Error::Model)?.chunks_exact(4))
                {
                    *dst = f32::from_le_bytes(chunk.try_into().unwrap());
                }
                let [cut, weight, bias] = values;
                if !values.iter().all(|v| v.is_finite())
                    || !(0.0..1.0).contains(&cut)
                    || bias <= 0.
                    || weight + bias >= 0.
                {
                    return Err(Error::Model);
                }
                (
                    body,
                    ROW + if extended.is_some() { 200 } else { 50 },
                    Some(values),
                )
            } else {
                (
                    raw.strip_prefix(b"ORBL01\0\0").ok_or(Error::Model)?,
                    ROW,
                    None,
                )
            };
        let heads = if let Some(body) = extended {
            Some(Heads::load(body.get(16..16 + BYTES).ok_or(Error::Model)?).ok_or(Error::Model)?)
        } else {
            None
        };
        let rows = data
            .get(if heads.is_some() {
                16 + BYTES..
            } else if context.is_some() {
                16..
            } else {
                4..
            })
            .ok_or(Error::Model)?;
        let count = u32::from_le_bytes(data[..4].try_into().unwrap()) as usize;
        if count == 0 || rows.len() != count.checked_mul(stride).ok_or(Error::Model)? {
            return Err(Error::Model);
        }
        let mut previous = 0;
        for bytes in senses.chunks_exact(8) {
            let key = u64::from_le_bytes(bytes.try_into().unwrap()) >> 1;
            if key <= previous || key >> 32 >= key as u32 as u64 || key as u32 as usize >= count {
                return Err(Error::Model);
            }
            previous = key;
        }
        let mut prev = &[][..];
        for row in rows.chunks_exact(stride) {
            if row[0] == 0 || &row[..24] <= prev || row[24..].iter().all(|v| *v == 0) {
                return Err(Error::Model);
            }
            prev = &row[..24];
        }
        Ok(Self {
            data: rows,
            stride,
            context,
            heads,
            senses,
            reciprocal: &[],
            effects,
        })
    }
    // ------------------------=
    // FUNC: embedding
    // DESC: Resolve one ordinary alphabetic token without retaining user strings.
    // ------------------=
    pub(crate) fn embedding(&self, token: &str) -> Option<(usize, &[u8])> {
        if token.len() > 24 || !token.bytes().all(|b| b.is_ascii_alphabetic()) {
            return None;
        }
        let mut key = [0u8; 24];
        for (v, b) in key.iter_mut().zip(token.bytes()) {
            *v = b.to_ascii_lowercase();
        }
        let (mut lo, mut hi) = (0, self.data.len() / self.stride);
        while lo < hi {
            let mid = (lo + hi) / 2;
            let row = &self.data[mid * self.stride..(mid + 1) * self.stride];
            match row[..24].cmp(&key) {
                core::cmp::Ordering::Equal => return Some((mid, &row[24..])),
                core::cmp::Ordering::Less => lo = mid + 1,
                core::cmp::Ordering::Greater => hi = mid,
            }
        }
        None
    }
    // ------------------------=
    // FUNC: evidence
    // DESC: Look up a symmetric lexical relation without materializing an adjacency matrix.
    // ------------------=
    pub(crate) fn evidence(&self, a: usize, b: usize) -> f32 {
        let target = ((a.min(b) as u64) << 32) | a.max(b) as u64;
        let (mut lo, mut hi) = (0, self.senses.len() / 8);
        while lo < hi {
            let mid = (lo + hi) / 2;
            let value = u64::from_le_bytes(self.senses[mid * 8..mid * 8 + 8].try_into().unwrap());
            match (value >> 1).cmp(&target) {
                core::cmp::Ordering::Equal => return self.effects[(value & 1) as usize],
                core::cmp::Ordering::Less => lo = mid + 1,
                core::cmp::Ordering::Greater => hi = mid,
            }
        }
        0.
    }
    // ------------------------=
    // FUNC: attach
    // DESC: Check strict ordering and dictionary bounds before using reciprocal relations.
    // ------------------=
    pub(crate) fn attach(&mut self, raw: &'a [u8]) -> Result<(), Error> {
        if raw.is_empty() || raw.len() % 8 != 0 {
            return Err(Error::Model);
        }
        let mut previous = 0;
        for row in raw.chunks_exact(8) {
            let key = u64::from_le_bytes(row.try_into().unwrap());
            if key <= previous
                || key >> 32 >= key as u32 as u64
                || key as u32 as usize >= self.data.len() / self.stride
            {
                return Err(Error::Model);
            }
            previous = key;
        }
        self.reciprocal = raw;
        Ok(())
    }
    // ------------------------=
    // FUNC: corroborates
    // DESC: Resolve two-way lexical support without overriding a known antonym.
    // ------------------=
    fn corroborates(&self, a: usize, b: usize) -> bool {
        let key = ((a.min(b) as u64) << 32) | a.max(b) as u64;
        let mut lo = 0;
        let mut hi = self.reciprocal.len() / 8;
        while lo < hi {
            let mid = (lo + hi) / 2;
            let item =
                u64::from_le_bytes(self.reciprocal[mid * 8..mid * 8 + 8].try_into().unwrap());
            match item.cmp(&key) {
                core::cmp::Ordering::Less => lo = mid + 1,
                core::cmp::Ordering::Greater => hi = mid,
                core::cmp::Ordering::Equal => return self.evidence(a, b) >= 0.,
            }
        }
        false
    }
    // ------------------------=
    // FUNC: compare
    // DESC: Extract two terms from a positive similarity question and return a signed choice margin.
    // ------------------=
    pub fn compare(&self, raw: &[u8], text: &crate::ariaes::Model) -> Option<f32> {
        if raw.len() >= 220 && raw.contains(&b'/') {
            if let Some(score) = self.heads.as_ref().and_then(|h| h.picture(raw)) {
                return Some(score);
            }
        }
        if let Some([_, weight, bias]) = self.context {
            if raw.contains(&b';') {
                return crate::solid::compare(raw, weight, bias);
            }
        }
        if raw.len() > 256 {
            return None;
        }
        let prompt = core::str::from_utf8(raw).ok()?;
        let (body, choices) = prompt.split_once('?')?;
        if choices.trim().is_empty() && !self.reciprocal.is_empty() {
            return self.lexical(body, text);
        }
        let options = choices.trim_start().as_bytes().get(..12)?;
        let sign = if options.eq_ignore_ascii_case(b"A) Yes B) No") {
            1.
        } else if options.eq_ignore_ascii_case(b"A) No B) Yes") {
            -1.
        } else {
            return None;
        };
        if let Some(heads) = &self.heads {
            if !self.senses.is_empty()
                && body
                    .as_bytes()
                    .get(..3)
                    .is_some_and(|s| s.eq_ignore_ascii_case(b"if "))
            {
                if let Some(v) = heads.analogy(body) {
                    return Some(v * sign);
                }
            }
            if let Some(v) = heads.pattern(body) {
                return Some(v * sign);
            }
        }
        self.lexical(body, text).map(|v| v * sign)
    }
    // ------------------------=
    // FUNC: lexical
    // DESC: Share semantic evidence and confidence between conversational and forced-choice prompts.
    // ------------------=
    fn lexical(&self, body: &str, text: &crate::ariaes::Model) -> Option<f32> {
        let terms = Self::terms(body, false).or_else(|| {
            if self.senses.is_empty() {
                None
            } else {
                Self::terms(body, true)
            }
        })?;
        let margin = self.similarity(terms, text);
        if !self.reciprocal.is_empty()
            && body
                .split_ascii_whitespace()
                .any(|w| w.eq_ignore_ascii_case("same"))
            && margin.unwrap_or(0.) <= 0.
        {
            let (a, _) = self.embedding(terms[0])?;
            let (b, _) = self.embedding(terms[1])?;
            if self.corroborates(a, b) {
                return Some(1.5);
            }
        }
        margin
    }
    // ------------------------=
    // FUNC: terms
    // DESC: Prefer literal words, allowing quoted terms and conversational framing as a fallback.
    // ------------------=
    fn terms(body: &str, flexible: bool) -> Option<[&str; 2]> {
        let mut terms = [""; 2];
        let mut found = 0;
        let mut relation = false;
        for w in body.split_ascii_whitespace() {
            let mut w = w;
            if flexible {
                w = w.trim_matches(['"', '\'', ',']);
                if [
                    "near-synonyms",
                    "synonymous",
                    "interchangeable",
                    "equivalents",
                ]
                .iter()
                .any(|s| w.eq_ignore_ascii_case(s))
                {
                    relation = true;
                    continue;
                }
                if [
                    "would",
                    "you",
                    "call",
                    "ordinary",
                    "usage",
                    "express",
                    "ideas",
                    "essentially",
                    "nearly",
                    "basically",
                    "terms",
                    "generally",
                    "convey",
                ]
                .iter()
                .any(|s| w.eq_ignore_ascii_case(s))
                {
                    continue;
                }
            }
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
        Some(terms)
    }
    // ------------------------=
    // FUNC: similarity
    // DESC: Combine learned word representations with direct evidence when both terms resolve.
    // ------------------=
    fn similarity(&self, terms: [&str; 2], text: &crate::ariaes::Model) -> Option<f32> {
        let (ia, a) = self.embedding(terms[0])?;
        let (ib, b) = self.embedding(terms[1])?;
        let dot: i32 = a[..96]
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
        let mut margin = (similarity - 0.32) * 12.;
        if let Some([threshold, _, _]) = self.context {
            let dot: i32 = a[96..]
                .iter()
                .zip(&b[96..])
                .map(|(&x, &y)| x as i8 as i32 * y as i8 as i32)
                .sum();
            let distributional = dot as f32 / (127. * 127.);
            if !familiar && similarity > -0.15 {
                margin = margin.max((distributional - threshold) * 8.);
            }
        }
        if familiar && similarity < 0.4 {
            return None;
        }
        Some(margin + self.evidence(ia, ib))
    }
}
