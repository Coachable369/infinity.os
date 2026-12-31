//! Bounded raster and visible-symbol encoders. Neither head retains information across queries.
use crate::orbit::Error;

pub(crate) struct Perception<'a>(&'a [u8]);

// ------------------------=
// FUNC: raster
// DESC: Decode square binary or shaded rows without tokenizing individual pixels.
// ------------------=
fn raster<const N: usize>(raw: &[u8], palette: &[u8]) -> Option<[[u8; N]; N]> {
    let mut pixels = [[0; N]; N];
    let mut rows = raw.split(|b| *b == b'/');
    for row in &mut pixels {
        let width = rows.next()?;
        if width.len() != N {
            return None;
        }
        for (pixel, b) in row.iter_mut().zip(width) {
            *pixel = palette.iter().position(|v| v == b)? as u8;
        }
    }
    rows.next().is_none().then_some(pixels)
}

// ------------------------=
// FUNC: describe
// DESC: Compute normalized boundary, directional overlap and sorted shade counts as in training.
// ------------------=
fn describe(p: [[u8; 12]; 12]) -> [f32; 13] {
    let mut x = [0.; 13];
    for i in 0..12 {
        for j in 0..12 {
            if p[i][j] == 0 {
                continue;
            }
            x[0] += 1.;
            x[9 + p[i][j] as usize] += 1.;
            x[1] += ((i == 0 || p[i - 1][j] == 0) as u8
                + (i == 11 || p[i + 1][j] == 0) as u8
                + (j == 0 || p[i][j - 1] == 0) as u8
                + (j == 11 || p[i][j + 1] == 0) as u8) as f32;
            for (k, d) in [1, 2, 3, 4, 5, 6, 8, 10].into_iter().enumerate() {
                x[k + 2] += ((i + d < 12 && p[i + d][j] != 0) as u8
                    + (j + d < 12 && p[i][j + d] != 0) as u8) as f32;
            }
        }
    }
    x[0] /= 144.;
    x[1] /= 100.;
    for v in &mut x[2..10] {
        *v /= 288.;
    }
    x[10..].sort_unstable_by(f32::total_cmp);
    for v in &mut x[10..] {
        *v /= 144.;
    }
    x
}

// ------------------------=
// FUNC: symbol
// DESC: Map one alphanumeric symbol to the shared embedding vocabulary.
// ------------------=
fn symbol(word: &[u8]) -> Option<usize> {
    let [ch] = word else { return None };
    b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ"
        .iter()
        .position(|v| *v == ch.to_ascii_uppercase())
}

impl<'a> Perception<'a> {
    // ------------------------=
    // FUNC: load
    // DESC: Reject incompatible, truncated or nonfinite checkpoints before serving requests.
    // ------------------=
    pub fn load(raw: &'a [u8]) -> Result<Self, Error> {
        let weights = raw.strip_prefix(b"ORBV01\0\0").ok_or(Error::Model)?;
        if weights.len() != 4 * (37 + 24 * 14 + 25 + 36 * 36)
            || weights
                .chunks_exact(4)
                .any(|v| !f32::from_le_bytes(v.try_into().unwrap()).is_finite())
        {
            return Err(Error::Model);
        }
        Ok(Self(weights))
    }
    // ------------------------=
    // FUNC: weight
    // DESC: Read one aligned or unaligned coefficient from the validated packed model.
    // ------------------=
    fn weight(&self, i: usize) -> f32 {
        f32::from_le_bytes(self.0[i * 4..i * 4 + 4].try_into().unwrap())
    }
    // ------------------------=
    // FUNC: spatial
    // DESC: Pool quarter-turn comparisons or pass projected-view differences through the learned MLP.
    // ------------------=
    fn spatial(&self, a: &[u8], b: &[u8]) -> Option<f32> {
        if a.len() == 41 {
            let mut left = raster::<6>(a, b"01")?;
            let right = raster::<6>(b, b"01")?;
            let mut best = f32::NEG_INFINITY;
            for _ in 0..4 {
                let mut z = self.weight(36);
                let prev = left;
                for i in 0..6 {
                    for j in 0..6 {
                        z += self.weight(i * 6 + j) * (prev[i][j] ^ right[i][j]) as f32;
                        left[i][j] = prev[j][5 - i];
                    }
                }
                best = best.max(z);
            }
            return Some(best);
        }
        let left = describe(raster::<12>(a, b".xyz")?);
        let right = describe(raster::<12>(b, b".xyz")?);
        if left[0] == 0. || right[0] == 0. {
            return None;
        }
        let mut z = self.weight(397);
        for i in 0..24 {
            let mut h = self.weight(349 + i);
            for j in 0..13 {
                h += self.weight(37 + 13 * i + j) * (left[j] - right[j]).abs();
            }
            z += self.weight(373 + i) * h.max(0.);
        }
        Some(z)
    }
    // ------------------------=
    // FUNC: compare
    // DESC: Accept explicit binary comparisons and defer unrelated language to the text decoder.
    // ------------------=
    pub fn compare(&self, input: &[u8]) -> Option<f32> {
        if input.len() > 512 {
            return None;
        }
        let end = input
            .windows(3)
            .position(|w| w.eq_ignore_ascii_case(b"A) "))?;
        let options = input.get(end..end + 12)?;
        let sign = if options.eq_ignore_ascii_case(b"A) yes B) no") {
            1.
        } else if options.eq_ignore_ascii_case(b"A) no B) yes") {
            -1.
        } else {
            return None;
        };
        let body = core::str::from_utf8(&input[..end])
            .ok()?
            .trim()
            .trim_end_matches('?');
        if body
            .as_bytes()
            .windows(5)
            .any(|w| w.eq_ignore_ascii_case(b"rotat"))
        {
            let mut views = body
                .split_ascii_whitespace()
                .filter(|w| w.matches('/').count() >= 2);
            let score = self.spatial(views.next()?.as_bytes(), views.next()?.as_bytes())?;
            return views.next().is_none().then_some(sign * score);
        }
        let mut words = body.split_ascii_whitespace();
        let verb = words.next()?;
        if verb.eq_ignore_ascii_case("can") {
            if words.next()? != "you" || words.next()? != "find" {
                return None;
            }
        } else if !verb.eq_ignore_ascii_case("was") && !verb.eq_ignore_ascii_case("is") {
            return None;
        }
        let query = symbol(words.next()?.as_bytes())?;
        match words.next()? {
            "in" => {
                if words.clone().next() == Some("the") {
                    words.next();
                    if !matches!(words.next()?, "sequence" | "list") {
                        return None;
                    }
                }
            }
            "one" => {
                if words.next()? != "of" || words.next()? != "these" || words.next()? != "items" {
                    return None;
                }
            }
            "among" => (),
            _ => return None,
        }
        let mut score = f32::NEG_INFINITY;
        let mut n = 0;
        for word in words {
            score = score.max(self.weight(398 + 36 * query + symbol(word.as_bytes())?));
            n += 1;
        }
        (n >= 3).then_some(sign * score)
    }
}
