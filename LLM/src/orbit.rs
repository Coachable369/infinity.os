//! The same decoder is used in the kernel and by the validation binary.
pub const SIDE: usize = 48;
pub const RGB: usize = SIDE * SIDE * 3;
pub const MODEL: &[u8] = include_bytes!("../artifacts/orbit.bin");
pub(crate) const CAPACITY: usize = 2048;
const W: usize = 128;
const HEADS: usize = 4;
const LAYERS: usize = 3;
const N: usize = 112;
const FIRST: usize = 6;
const START: usize = 2;
const ANSWER: usize = 3;
const END: usize = 4;
const DRAW: usize = 5;

#[derive(Debug, Eq, PartialEq, Copy, Clone)]
pub enum Error {
    Model,
    Empty,
    Unsupported,
    TooLong,
    Incomplete,
}
#[derive(Debug, Eq, PartialEq, Copy, Clone)]
pub enum Progress {
    Working,
    Text,
    Image,
}
#[derive(Clone, Copy)]
struct Matrix<'a> {
    scales: &'a [u8],
    weights: &'a [u8],
    cols: usize,
}
#[derive(Clone, Copy)]
struct Block<'a> {
    qkv: Matrix<'a>,
    out: Matrix<'a>,
    up: Matrix<'a>,
    down: Matrix<'a>,
}
pub struct Model<'a> {
    vocab: [u32; CAPACITY],
    dictionary: &'a [u8],
    count: usize,
    token: Matrix<'a>,
    position: Matrix<'a>,
    blocks: [Block<'a>; LAYERS],
    text: Matrix<'a>,
    image: Matrix<'a>,
}

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    // ------------------------=
    // FUNC: take
    // DESC: Consume an exact range or reject a truncated artifact.
    // ------------------=
    fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        let (v, rest) = self.0.split_at_checked(n).ok_or(Error::Model)?;
        self.0 = rest;
        Ok(v)
    }
    // ------------------------=
    // FUNC: number
    // DESC: Decode a little-endian header word.
    // ------------------=
    fn number(&mut self) -> Result<usize, Error> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()) as usize)
    }
    // ------------------------=
    // FUNC: matrix
    // DESC: Validate one scale per row before exposing quantized matrix bytes.
    // ------------------=
    fn matrix(&mut self, rows: usize, cols: usize) -> Result<Matrix<'a>, Error> {
        let m = Matrix {
            scales: self.take(rows * 4)?,
            weights: self.take(rows * cols)?,
            cols,
        };
        if (0..rows).any(|r| !(m.scale(r) > 0.0 && m.scale(r) < 1.0)) {
            return Err(Error::Model);
        }
        Ok(m)
    }
    // ------------------------=
    // FUNC: block
    // DESC: Read one fixed attention and feed-forward block in export order.
    // ------------------=
    fn block(&mut self) -> Result<Block<'a>, Error> {
        Ok(Block {
            qkv: self.matrix(3 * W, W)?,
            out: self.matrix(W, W)?,
            up: self.matrix(2 * W, W)?,
            down: self.matrix(W, 2 * W)?,
        })
    }
}
impl Matrix<'_> {
    // ------------------------=
    // FUNC: scale
    // DESC: Read one unaligned row scale.
    // ------------------=
    fn scale(self, r: usize) -> f32 {
        f32::from_le_bytes(self.scales[r * 4..r * 4 + 4].try_into().unwrap())
    }
    // ------------------------=
    // FUNC: apply
    // DESC: Compute a signed integer dot product with dynamic activation scaling and safe 32-bit sums.
    // ------------------=
    fn apply(self, x: &[f32], out: &mut [f32]) {
        let peak = x.iter().fold(1e-12f32, |v, a| v.max(a.abs()));
        let mut q = [0i8; 2 * W];
        for (a, b) in x.iter().zip(q.iter_mut()) {
            *b = libm::roundf(a * (127.0 / peak)) as i8;
        }
        for (i, (v, row)) in out
            .iter_mut()
            .zip(self.weights.chunks_exact(self.cols))
            .enumerate()
        {
            let dot: i32 = row
                .iter()
                .zip(&q)
                .map(|(&a, &b)| a as i8 as i32 * b as i32)
                .sum();
            *v = dot as f32 * self.scale(i) * (peak / 127.0);
        }
    }
}
impl<'a> Model<'a> {
    // ------------------------=
    // FUNC: load
    // DESC: Check the complete layout, geometry, vocabulary and end of file before inference.
    // ------------------=
    pub fn load(bytes: &'a [u8]) -> Result<Self, Error> {
        let mut r = Reader(bytes);
        if r.take(8)? != b"ORBIT01\0" {
            return Err(Error::Model);
        }
        let count = r.number()?;
        if !(FIRST + 1..=CAPACITY).contains(&count) {
            return Err(Error::Model);
        }
        for expected in [W, HEADS, LAYERS, N, SIDE] {
            if r.number()? != expected {
                return Err(Error::Model);
            }
        }
        // Compact offsets keep stack use below the original 1,024 fat pointers.
        let dictionary = r.0;
        let mut vocab = [0u32; CAPACITY];
        let mut previous = &[][..];
        for (i, t) in vocab[..count].iter_mut().enumerate() {
            *t = (dictionary.len() - r.0.len()) as u32;
            let len = r.take(1)?[0] as usize;
            let word = r.take(len)?;
            if len == 0
                || len > 64
                || word.iter().any(|&b| b != b'\n' && !(32..127).contains(&b))
                || (i > FIRST && previous >= word)
            {
                return Err(Error::Model);
            }
            previous = word;
        }
        let model = Self {
            vocab,
            dictionary,
            count,
            token: r.matrix(count, W)?,
            position: r.matrix(N, W)?,
            blocks: [r.block()?, r.block()?, r.block()?],
            text: r.matrix(count, W)?,
            image: r.matrix(SIDE * SIDE + 3, W)?,
        };
        if !r.0.is_empty() {
            return Err(Error::Model);
        }
        Ok(model)
    }
    // ------------------------=
    // FUNC: word
    // DESC: Resolve an offset into the length-prefixed vocabulary validated at load time.
    // ------------------=
    fn word(&self, offset: u32) -> &'a [u8] {
        let bytes = &self.dictionary[offset as usize..];
        &bytes[1..1 + bytes[0] as usize]
    }
    // ------------------------=
    // FUNC: start
    // DESC: Encode normalized user words with no reserved-token injection and reset the per-request cache.
    // ------------------=
    pub fn start(&self, s: &mut State, input: &[u8], draw: bool) -> Result<(), Error> {
        self.encode(s, input, draw, false)
    }
    // ------------------------=
    // FUNC: encode
    // DESC: Optionally admit one repeated entity for dialogue while keeping legacy requests strict.
    // ------------------=
    pub(crate) fn encode(
        &self,
        s: &mut State,
        input: &[u8],
        draw: bool,
        allow_repeat: bool,
    ) -> Result<(), Error> {
        s.reset();
        if input.len() > 512 {
            return Err(Error::TooLong);
        }
        s.tokens[0] = if draw { DRAW } else { START };
        let mut len = 1;
        let mut known = 0;
        let mut unknown: Option<&[u8]> = None;
        let mut repeated = false;
        let mut at = 0;
        while at < input.len() {
            let c = input[at];
            if c.is_ascii_whitespace() || b"?!., ".contains(&c) {
                at += 1;
                continue;
            }
            if !c.is_ascii_graphic() {
                return Err(Error::Unsupported);
            }
            let start = at;
            at += 1;
            if c.is_ascii_alphabetic() {
                while at < input.len() && input[at].is_ascii_alphabetic() {
                    at += 1;
                }
            }
            if at - start > 64 || len >= N - 2 {
                return Err(Error::TooLong);
            }
            let mut buf = [0u8; 64];
            let word = &mut buf[..at - start];
            word.copy_from_slice(&input[start..at]);
            word.make_ascii_lowercase();
            s.tokens[len] = match self.vocab[FIRST..self.count]
                .binary_search_by(|&offset| self.word(offset).cmp(word))
            {
                Ok(i) => {
                    known += 1;
                    FIRST + i
                }
                Err(_) => {
                    let piece = &input[start..at];
                    if let Some(first) = unknown {
                        // The dialogue model learns corrections with a repeated unseen entity.
                        // Distinct unknown names must never collapse into one referent.
                        if draw
                            || !allow_repeat
                            || repeated
                            || !first.eq_ignore_ascii_case(piece)
                            || !piece.iter().all(u8::is_ascii_alphabetic)
                        {
                            return Err(Error::Unsupported);
                        }
                        repeated = true;
                    } else {
                        unknown = Some(piece);
                    }
                    1
                }
            };
            len += 1;
        }
        if len == 1 {
            return Err(Error::Empty);
        }
        if known == 0 || known * 2 < len - 1 {
            return Err(Error::Unsupported);
        }
        s.tokens[len] = ANSWER;
        s.prefix = len + 1;
        Ok(())
    }
    // ------------------------=
    // FUNC: step
    // DESC: Advance at most one position and retain private attention history until completion or cancellation.
    // ------------------=
    pub fn step(&self, s: &mut State) -> Result<Progress, Error> {
        self.step_with(s, |_, _| {})
    }
    // ------------------------=
    // FUNC: label_margin
    // DESC: Measure the first prediction for two known labels before greedy abstention.
    // ------------------=
    pub(crate) fn label_margin(
        &self,
        s: &mut State,
        input: &[u8],
        labels: [&[u8]; 2],
        refine: impl FnOnce(&[f32; W], &mut [f32]),
    ) -> Result<f32, Error> {
        self.encode(s, input, false, true)?;
        let mut ids = [0; 2];
        for (id, label) in ids.iter_mut().zip(labels) {
            *id = FIRST
                + self.vocab[FIRST..self.count]
                    .binary_search_by(|&offset| self.word(offset).cmp(label))
                    .map_err(|_| Error::Unsupported)?;
        }
        while s.at + 1 < s.prefix {
            self.step(s)?;
        }
        let mut value = None;
        let result = self.step_with(s, |x, scores| {
            refine(x, scores);
            value = Some(scores[ids[0]] - scores[ids[1]]);
        });
        // A rejected free-form token still has a defined forced-choice logit.
        value
            .filter(|v| v.is_finite())
            .ok_or_else(|| result.err().unwrap_or(Error::Model))
    }
    // ------------------------=
    // FUNC: project_text
    // DESC: Reuse the runtime output path for calibrated specialist logits.
    // ------------------=
    pub(crate) fn project_text(&self, x: &[f32; W], scores: &mut [f32]) {
        self.text.apply(x, scores);
    }
    // ------------------------=
    // FUNC: step_with
    // DESC: Apply an optional local refinement only to normalized answer states, never to images or KV.
    // ------------------=
    pub(crate) fn step_with(
        &self,
        s: &mut State,
        refine: impl FnOnce(&[f32; W], &mut [f32]),
    ) -> Result<Progress, Error> {
        if s.prefix == 0 || s.at >= N || s.tokens[s.at] >= self.count {
            return Err(Error::Incomplete);
        }
        let pos = s.at;
        let token = s.tokens[pos];
        let mut x = [0.0; W];
        for (j, v) in x.iter_mut().enumerate() {
            *v = self.token.weights[token * W + j] as i8 as f32 * self.token.scale(token)
                + self.position.weights[pos * W + j] as i8 as f32 * self.position.scale(pos);
        }
        for (i, b) in self.blocks.iter().enumerate() {
            let mut qkv = [0.0; 3 * W];
            b.qkv.apply(&norm(&x), &mut qkv);
            s.cache[i][pos].copy_from_slice(&qkv[W..]);
            let mut a = [0.; W];
            for head in 0..HEADS {
                let from = head * 32;
                let mut scores = [0.; N];
                let mut max = f32::NEG_INFINITY;
                for (k, row) in s.cache[i][..=pos].iter().enumerate() {
                    let dot: f32 = (from..from + 32).map(|j| qkv[j] * row[j]).sum();
                    scores[k] = dot * 0.1767767;
                    max = max.max(scores[k]);
                }
                let mut denom = 0.;
                for (score, row) in scores[..=pos].iter().zip(&s.cache[i]) {
                    let p = libm::expf(score - max);
                    denom += p;
                    for j in from..from + 32 {
                        a[j] += row[W + j] * p;
                    }
                }
                for j in from..from + 32 {
                    a[j] /= denom;
                }
            }
            let mut delta = [0.; W];
            b.out.apply(&a, &mut delta);
            for j in 0..W {
                x[j] += delta[j];
            }
            let mut hidden = [0.; 2 * W];
            b.up.apply(&norm(&x), &mut hidden);
            for h in &mut hidden {
                *h = h.max(0.);
            }
            b.down.apply(&hidden, &mut delta);
            for j in 0..W {
                x[j] += delta[j];
            }
        }
        s.at += 1;
        if s.at < s.prefix {
            return Ok(Progress::Working);
        }
        let features = norm(&x);
        if s.tokens[0] == DRAW {
            let mut values = [0.; SIDE * SIDE + 3];
            self.image.apply(&features, &mut values);
            let mut fg = [0.; 3];
            for i in 0..3 {
                fg[i] = 255.0 * sigmoid(values[SIDE * SIDE + i]);
            }
            for (i, pixel) in s.rgb.chunks_exact_mut(3).enumerate() {
                let mix = sigmoid(values[i]);
                for j in 0..3 {
                    pixel[j] = libm::roundf(fg[j] * mix + [8., 16., 36.][j] * (1. - mix)) as u8;
                }
            }
            s.prefix = 0;
            return Ok(Progress::Image);
        }
        let mut scores = [0.; CAPACITY];
        self.project_text(&features, &mut scores[..self.count]);
        refine(&features, &mut scores[..self.count]);
        let mut best = END;
        for i in FIRST..self.count {
            if scores[i] > scores[best] {
                best = i;
            }
        }
        // Prefer abstention to a near-tie. Once a dubious token enters the
        // cache, subsequent predictions can be very confident in a wrong turn.
        if (FIRST..self.count)
            .chain(core::iter::once(END))
            .any(|i| i != best && scores[best] - scores[i] < 1.5)
        {
            s.reset();
            return Err(Error::Unsupported);
        }
        if best == END {
            s.prefix = 0;
            return if s.used > 0 {
                Ok(Progress::Text)
            } else {
                Err(Error::Incomplete)
            };
        }
        let piece = self.word(self.vocab[best]);
        if s.at >= N || s.used + piece.len() > s.out.len() {
            return Err(Error::Incomplete);
        }
        s.tokens[s.at] = best;
        s.out[s.used..s.used + piece.len()].copy_from_slice(piece);
        s.used += piece.len();
        Ok(Progress::Working)
    }
}
// ------------------------=
// FUNC: norm
// DESC: Normalize a hidden vector with the training epsilon.
// ------------------=
fn norm(x: &[f32; W]) -> [f32; W] {
    let scale = 1. / libm::sqrtf(x.iter().map(|v| v * v).sum::<f32>() / (W as f32) + 1e-5);
    x.map(|v| v * scale)
}
// ------------------------=
// FUNC: sigmoid
// DESC: Map signed pixel logits to opacity and RGB intensity.
// ------------------=
fn sigmoid(x: f32) -> f32 {
    1. / (1. + libm::expf(-x))
}

pub struct State {
    cache: [[[f32; W * 2]; N]; LAYERS],
    tokens: [usize; N],
    at: usize,
    prefix: usize,
    out: [u8; 1024],
    used: usize,
    rgb: [u8; RGB],
}
impl State {
    // ------------------------=
    // FUNC: new
    // DESC: Provide fixed static workspace storage without a kernel heap.
    // ------------------=
    pub const fn new() -> Self {
        Self {
            cache: [[[0.; W * 2]; N]; LAYERS],
            tokens: [0; N],
            at: 0,
            prefix: 0,
            out: [0; 1024],
            used: 0,
            rgb: [0; RGB],
        }
    }
    // ------------------------=
    // FUNC: reset
    // DESC: Wipe all user-dependent state between requests or after loss of authority.
    // ------------------=
    pub fn reset(&mut self) {
        self.tokens.fill(0);
        self.at = 0;
        self.prefix = 0;
        self.out.fill(0);
        self.used = 0;
        self.rgb.fill(0);
        for layer in &mut self.cache {
            layer.fill([0.; 2 * W]);
        }
    }
    // ------------------------=
    // FUNC: text
    // DESC: Borrow only initialized output.
    // ------------------=
    pub fn text(&self) -> &[u8] {
        &self.out[..self.used]
    }
    // ------------------------=
    // FUNC: input_class_id
    // DESC: Inspect one encoded class for a typed decoder test.
    // ------------------=
    #[cfg(test)]
    pub(crate) fn input_class_id(&self) -> Option<usize> {
        (self.prefix == 3 && self.tokens[1] >= FIRST).then_some(self.tokens[1])
    }
    // ------------------------=
    // FUNC: class_id
    // DESC: Expose a completed single-token class for label evaluation without parsing generated prose.
    // ------------------=
    pub fn class_id(&self) -> Option<usize> {
        if self.used == 0 || self.prefix != 0 || self.at < 2 || self.tokens[self.at - 2] != ANSWER {
            return None;
        }
        Some(self.tokens[self.at - 1])
    }
    // ------------------------=
    // FUNC: pixels
    // DESC: Borrow an RGB888 result with exactly SIDE by SIDE pixels.
    // ------------------=
    pub fn pixels(&self) -> &[u8] {
        &self.rgb
    }
}
