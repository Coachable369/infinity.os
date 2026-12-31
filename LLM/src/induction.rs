//! Resident equality-relation classifier and 14x14 grayscale digit network.
const SECOND: usize = 4 + 128 * 197;
const THIRD: usize = SECOND + 64 * 129;
pub const BYTES: usize = 4 * (THIRD + 10 * 65);
pub struct Heads<'a>(&'a [u8]);

impl<'a> Heads<'a> {
    // ------------------------=
    // FUNC: load
    // DESC: Bind finite row-major weights without heap allocation or alignment assumptions.
    // ------------------=
    pub fn load(raw: &'a [u8]) -> Option<Self> {
        (raw.len() == BYTES
            && raw
                .chunks_exact(4)
                .all(|v| f32::from_le_bytes(v.try_into().unwrap()).is_finite()))
        .then_some(Self(raw))
    }
    // ------------------------=
    // FUNC: value
    // DESC: Read a parameter in the validated network.
    // ------------------=
    fn value(&self, i: usize) -> f32 {
        f32::from_le_bytes(self.0[4 * i..4 * i + 4].try_into().unwrap())
    }
    // ------------------------=
    // FUNC: layer
    // DESC: Apply an affine transform and optionally rectify hidden activations.
    // ------------------=
    fn layer<const N: usize, const M: usize>(
        &self,
        start: usize,
        input: &[f32; N],
        relu: bool,
    ) -> [f32; M] {
        core::array::from_fn(|i| {
            let mut s = self.value(start + M * N + i);
            for (j, x) in input.iter().enumerate() {
                s += self.value(start + i * N + j) * x;
            }
            if relu {
                s.max(0.)
            } else {
                s
            }
        })
    }
    // ------------------------=
    // FUNC: classify
    // DESC: Predict all ten digit logits directly from grayscale samples without text or choices.
    // ------------------=
    pub fn classify(&self, pixels: &[u8; 196]) -> Option<[f32; 10]> {
        if pixels.iter().any(|&x| x > 15) {
            return None;
        }
        let x = pixels.map(|x| x as f32 / 15.);
        let h = self.layer::<196, 128>(4, &x, true);
        let z = self.layer::<128, 64>(SECOND, &h, true);
        Some(self.layer(THIRD, &z, false))
    }
    // ------------------------=
    // FUNC: picture
    // DESC: Decode a hex raster and compare two requested classes with the same native classifier.
    // ------------------=
    pub fn picture(&self, raw: &[u8]) -> Option<f32> {
        let (body, choices) = core::str::from_utf8(raw).ok()?.split_once('?')?;
        let (title, grid) = body.rsplit_once(':')?;
        if !title
            .split_ascii_whitespace()
            .any(|s| s.trim_end_matches(',').eq_ignore_ascii_case("digit"))
        {
            return None;
        }
        let mut pixels = [0; 196];
        let mut rows = grid.trim().split('/');
        for row in pixels.chunks_exact_mut(14) {
            let digits = rows.next()?;
            if digits.len() != 14 || !digits.is_ascii() {
                return None;
            }
            for (x, c) in row.iter_mut().zip(digits.chars()) {
                *x = c.to_digit(16)? as u8
            }
        }
        if rows.next().is_some() {
            return None;
        }
        let options = choices.trim_start().as_bytes();
        let [b'A', b')', b' ', a @ b'0'..=b'9', b' ', b'B', b')', b' ', b @ b'0'..=b'9', ..] =
            options
        else {
            return None;
        };
        if options.get(9).is_some_and(u8::is_ascii_digit) || a == b {
            return None;
        }
        let y = self.classify(&pixels)?;
        Some(y[(a - b'0') as usize] - y[(b - b'0') as usize])
    }
    // ------------------------=
    // FUNC: relations
    // DESC: Pool learned correspondence logits over all pairs of positions regardless of symbol names.
    // ------------------=
    pub fn relations(&self, a: &[u8], b: &[u8]) -> Option<f32> {
        if a.len() != b.len() || !(2..=128).contains(&a.len()) {
            return None;
        }
        let table: [f32; 4] = core::array::from_fn(|i| self.value(i));
        let mut min = table[3];
        for i in 1..a.len() {
            for j in 0..i {
                min = min.min(table[2 * usize::from(a[i] == a[j]) + usize::from(b[i] == b[j])]);
            }
        }
        Some(min)
    }
    // ------------------------=
    // FUNC: pattern
    // DESC: Extract two contiguous symbol lists when the question explicitly asks about renaming.
    // ------------------=
    pub fn pattern(&self, body: &str) -> Option<f32> {
        let mut symbols = [[0; 128]; 2];
        let mut lengths = [0; 2];
        let mut group = 0;
        let mut requested = false;
        for w in body.split_ascii_whitespace() {
            if ["pattern", "bijection", "renaming", "isomorphic"]
                .iter()
                .any(|s| w.eq_ignore_ascii_case(s))
            {
                requested = true
            }
            if group >= 2 {
                continue;
            }
            if w.len() == 1 && w.as_bytes()[0].is_ascii_alphanumeric() {
                *symbols[group].get_mut(lengths[group])? = w.as_bytes()[0];
                lengths[group] += 1;
            } else if lengths[group] >= 2 {
                group += 1
            } else {
                lengths[group] = 0
            }
        }
        if !requested {
            return None;
        }
        self.relations(&symbols[0][..lengths[0]], &symbols[1][..lengths[1]])
    }
    // ------------------------=
    // FUNC: analogy
    // DESC: Compare two explicit permutations through the trained equality head without a dense Q4 projection.
    // ------------------=
    pub fn analogy(&self, body: &str) -> Option<f32> {
        let mut words = body.split_ascii_whitespace();
        if !words.next()?.eq_ignore_ascii_case("if") {
            return None;
        }
        let mut parts = [[0u8; 32]; 4];
        let mut sizes = [0usize; 4];
        let mut index = 0;
        while let Some(w) = words.next() {
            if w.len() == 1 && w.as_bytes()[0].is_ascii_alphanumeric() {
                *parts[index].get_mut(sizes[index])? = w.as_bytes()[0];
                sizes[index] += 1;
                continue;
            }
            if index == 3 {
                return None;
            }
            if index == 1 {
                if !w.eq_ignore_ascii_case("and") && !w.eq_ignore_ascii_case("then") {
                    return None;
                }
            } else if w.eq_ignore_ascii_case("maps") {
                if !words.next()?.eq_ignore_ascii_case("to") {
                    return None;
                }
            } else if !w.eq_ignore_ascii_case("becomes") && !w.eq_ignore_ascii_case("to") {
                return None;
            }
            index += 1;
        }
        let n = sizes[0];
        if n < 2 || sizes != [n; 4] {
            return None;
        }
        let mut lists = [[0u8; 64]; 2];
        for (dst, pair) in lists.iter_mut().zip(parts.chunks_exact(2)) {
            for (i, &x) in pair[0][..n].iter().enumerate() {
                if pair[0][..i].contains(&x) || !pair[1][..n].contains(&x) {
                    return None;
                }
            }
            dst[..n].copy_from_slice(&pair[0][..n]);
            dst[n..2 * n].copy_from_slice(&pair[1][..n]);
        }
        self.relations(&lists[0][..2 * n], &lists[1][..2 * n])
    }
}
