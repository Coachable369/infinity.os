//! The same decoder is used in the kernel and by the validation binary.
pub const SIDE: usize = 48;
pub const RGB: usize = SIDE * SIDE * 3;
pub const MODEL: &[u8] = include_bytes!("../artifacts/ariaes.bin");
pub(crate) const CAPACITY: usize = 2304;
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
    fixed: bool,
}
#[derive(Clone, Copy)]
struct Block<'a> {
    qkv: Matrix<'a>,
    out: Matrix<'a>,
    up: Matrix<'a>,
    down: Matrix<'a>,
}
pub struct Model<'a> {
    pub(crate) vocab: [u32; CAPACITY],
    dictionary: &'a [u8],
    pub(crate) count: usize,
    token: Matrix<'a>,
    position: Matrix<'a>,
    blocks: [Block<'a>; LAYERS],
    start_cache: Option<[[f32; 2 * W]; LAYERS]>,
    kv_prefill: bool,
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
            fixed: false,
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
        if self.fixed {
            match self.cols {
                W => return self.rows::<W>(&q, peak, out),
                256 => return self.rows::<256>(&q, peak, out),
                _ => {}
            }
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
    // ------------------------=
    // FUNC: rows
    // DESC: Use fixed inner dimensions so CPU vectorization can omit per-row length checks.
    // ------------------=
    fn rows<const C: usize>(self, q: &[i8; 2 * W], peak: f32, out: &mut [f32]) {
        for ((v, row), scale) in out
            .iter_mut()
            .zip(self.weights.chunks_exact(C))
            .zip(self.scales.chunks_exact(4))
        {
            let mut dot = 0i32;
            for j in 0..C {
                dot += row[j] as i8 as i32 * q[j] as i32;
            }
            *v = dot as f32 * f32::from_le_bytes(scale.try_into().unwrap()) * (peak / 127.);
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
            start_cache: None,
            kv_prefill: false,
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
    pub(crate) fn word(&self, offset: u32) -> &'a [u8] {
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
        self.encode_tokens(s, input, draw, allow_repeat)
    }

    // ------------------------=
    // FUNC: encode_tokens
    // DESC: Tokenize a fresh span independently of any retained attention prefix.
    // ------------------=
    fn encode_tokens(
        &self,
        s: &mut State,
        input: &[u8],
        draw: bool,
        allow_repeat: bool,
    ) -> Result<(), Error> {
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
            // Keep the original token IDs on frozen checkpoints. Prefer the
            // native token when a newly trained vocabulary already has it.
            let vocab = &self.vocab[FIRST..self.count];
            let lookup = |token: &[u8]| vocab.binary_search_by(|&offset| self.word(offset).cmp(token));
            let id = lookup(word).or_else(|miss| {
                if word == b"ariaes" { lookup(b"orbit") } else { Err(miss) }
            });
            s.tokens[len] = match id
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
    // FUNC: probe
    // DESC: Erase study tokens and KV after a distractor, leaving only indirect traces for recall.
    // ------------------=
    pub(crate) fn probe(
        &self,
        s: &mut State,
        parts: &[&str],
        labels: &[u8],
        output: &mut [f32],
        refine: impl FnOnce(&[f32; W], &mut [f32]),
    ) -> Result<(), Error> {
        if !matches!(parts.len(), 1 | 3) || output.len() != labels.len() {
            return Err(Error::Model);
        }
        let mut seq = [0usize; N];
        let mut len = 0;
        let mut study = 0;
        let mut query = 0;
        for (i, part) in parts.iter().enumerate() {
            self.encode(s, part.as_bytes(), false, true)?;
            let range = usize::from(i != 0)..s.prefix - usize::from(i + 1 != parts.len());
            if len + range.len() >= N {
                return Err(Error::TooLong);
            }
            if i == 1 {
                study = len;
            }
            if i == 2 {
                query = len;
            }
            seq[len..len + range.len()].copy_from_slice(&s.tokens[range.clone()]);
            len += range.len();
        }
        s.tokens = seq;
        s.prefix = len;
        while s.at + 1 < s.prefix {
            if study > 0 && s.at == query {
                s.tokens[1..study].fill(0);
                for layer in &mut s.cache {
                    layer[..study].fill([0.; 2 * W]);
                }
                s.first_key = study;
            }
            self.step(s)?;
        }
        let mut valid = false;
        let _ = self.step_with(s, |x, scores| {
            refine(x, scores);
            for (v, label) in output.iter_mut().zip(labels) {
                let Ok(idx) = self.vocab[FIRST..self.count]
                    .binary_search_by(|&offset| self.word(offset).cmp(&[*label]))
                else {
                    return;
                };
                *v = scores[idx + FIRST];
            }
            valid = output.iter().all(|v| v.is_finite());
        });
        if valid {
            Ok(())
        } else {
            Err(Error::Model)
        }
    }
    // ------------------------=
    // FUNC: project_text
    // DESC: Reuse the runtime output path for calibrated specialist logits.
    // ------------------=
    pub(crate) fn project_text(&self, x: &[f32; W], scores: &mut [f32]) {
        self.text.apply(x, scores);
    }
    // ------------------------=
    // FUNC: prepare_start
    // DESC: Cache only the fixed public start symbol. Single-position attention has unit weight.
    // ------------------=
    pub(crate) fn prepare_start(&mut self) {
        let mut cache = [[0.; 2 * W]; LAYERS];
        let mut x = self.embedding(START, 0);
        for (b, row) in self.blocks.iter().zip(&mut cache) {
            let mut qkv = [0.; 3 * W];
            b.qkv.apply(&norm(&x), &mut qkv);
            row.copy_from_slice(&qkv[W..]);
            Self::residual(b, &mut x, &qkv[2 * W..]);
        }
        self.start_cache = Some(cache);
    }
    // ------------------------=
    // FUNC: embedding
    // DESC: Compose token and position vectors with their original independent scales.
    // ------------------=
    fn embedding(&self, token: usize, pos: usize) -> [f32; W] {
        core::array::from_fn(|j| {
            self.token.weights[token * W + j] as i8 as f32 * self.token.scale(token)
                + self.position.weights[pos * W + j] as i8 as f32 * self.position.scale(pos)
        })
    }
    // ------------------------=
    // FUNC: residual
    // DESC: Apply the same attention projection and feed-forward block at every position.
    // ------------------=
    fn residual(b: &Block<'_>, x: &mut [f32; W], a: &[f32]) {
        let mut delta = [0.; W];
        b.out.apply(a, &mut delta);
        for j in 0..W {
            x[j] += delta[j];
        }
        let mut hidden = [0.; 2 * W];
        b.up.apply(&norm(x), &mut hidden);
        for h in &mut hidden {
            *h = h.max(0.);
        }
        b.down.apply(&hidden, &mut delta);
        for j in 0..W {
            x[j] += delta[j];
        }
    }
    // ------------------------=
    // FUNC: enable_kv_prefill
    // DESC: Skip final block queries and residuals at input positions whose outputs are discarded.
    // ------------------=
    pub(crate) fn enable_kv_prefill(&mut self) {
        self.kv_prefill = true;
    }
    // ------------------------=
    // FUNC: enable_fixed_dots
    // DESC: Specialize the signed byte projections without changing quantization or accumulation.
    // ------------------=
    pub(crate) fn enable_fixed_dots(&mut self) {
        for block in &mut self.blocks {
            block.qkv.fixed = true;
            block.out.fixed = true;
            block.up.fixed = true;
            block.down.fixed = true;
        }
        self.text.fixed = true;
    }
    // ------------------------=
    // FUNC: token_features
    // DESC: Advance one position without vocabulary projection or decoder side effects.
    // ------------------=
    fn token_features(&self, s: &mut State) -> Result<[f32; W], Error> {
        if s.prefix == 0 || s.at >= N || s.tokens[s.at] >= self.count {
            return Err(Error::Incomplete);
        }
        self.advance(s, false)
    }
    // ------------------------=
    // FUNC: advance
    // DESC: Retain the complete final hidden vector for scoring and only KV for discarded prefix states.
    // ------------------=
    fn advance(&self, s: &mut State, kv_only: bool) -> Result<[f32; W], Error> {
        let pos = s.at;
        let token = s.tokens[pos];
        let mut x = self.embedding(token, pos);
        for (i, b) in self.blocks.iter().enumerate() {
            if kv_only && i + 1 == LAYERS {
                Matrix {
                    scales: &b.qkv.scales[W * 4..],
                    weights: &b.qkv.weights[W * W..],
                    cols: W,
                    fixed: b.qkv.fixed,
                }
                .apply(&norm(&x), &mut s.cache[i][pos]);
                s.at += 1;
                return Ok(x);
            }
            let mut qkv = [0.0; 3 * W];
            b.qkv.apply(&norm(&x), &mut qkv);
            s.cache[i][pos].copy_from_slice(&qkv[W..]);
            let mut a = [0.; W];
            for head in 0..HEADS {
                let from = head * 32;
                let mut scores = [0.; N];
                let mut max = f32::NEG_INFINITY;
                for (k, row) in s.cache[i][s.first_key..=pos].iter().enumerate() {
                    let dot: f32 = (from..from + 32).map(|j| qkv[j] * row[j]).sum();
                    scores[k] = dot * 0.1767767;
                    max = max.max(scores[k]);
                }
                let mut denom = 0.;
                for (score, row) in scores[..=pos - s.first_key]
                    .iter()
                    .zip(&s.cache[i][s.first_key..])
                {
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
            Self::residual(b, &mut x, &a);
        }
        s.at += 1;
        Ok(x)
    }

    // ------------------------=
    // FUNC: rank_group
    // DESC: Score one isolated candidate group, retaining only identical leading token positions.
    // ------------------=
    pub fn rank_group(
        &self,
        s: &mut State,
        candidates: &[&[u8]],
        reuse: bool,
        margins: &mut [f32],
    ) -> Result<usize, Error> {
        self.rank_until(s, candidates, reuse, margins, |_, _| false)
    }

    // ------------------------=
    // FUNC: rank_until
    // DESC: Let a caller prove a winner without losing the shared query prefix to a batch boundary.
    // ------------------=
    pub fn rank_until(
        &self,
        s: &mut State,
        candidates: &[&[u8]],
        reuse: bool,
        margins: &mut [f32],
        mut stop: impl FnMut(usize, f32) -> bool,
    ) -> Result<usize, Error> {
        s.reset();
        margins.fill(0.);
        let result = (|| {
            if candidates.len() != margins.len() || margins.is_empty() || margins.len() > 256 {
                return Err(Error::Model);
            }
            let mut labels = [0; 2];
            for (i, label) in [b"A", b"B"].iter().enumerate() {
                labels[i] = FIRST
                    + self.vocab[FIRST..self.count]
                        .binary_search_by(|&o| self.word(o).cmp(*label))
                        .map_err(|_| Error::Model)?;
            }
            let mut skipped = 0;
            for (i, (candidate, margin)) in candidates.iter().zip(margins.iter_mut()).enumerate() {
                let prior = s.tokens;
                let length = s.prefix;
                s.tokens.fill(0);
                self.encode_tokens(s, candidate, false, false)?;
                s.at = if reuse {
                    prior[..length]
                        .iter()
                        .zip(&s.tokens[..s.prefix - 1])
                        .take_while(|(a, b)| a == b)
                        .count()
                } else {
                    0
                };
                skipped += s.at;
                while s.at + 1 < s.prefix {
                    self.token_features(s)?;
                }
                let x = norm(&self.token_features(s)?);
                let mut scores = [0.; 2];
                for (v, id) in scores.iter_mut().zip(labels) {
                    Matrix {
                        scales: &self.text.scales[id * 4..id * 4 + 4],
                        weights: &self.text.weights[id * W..id * W + W],
                        fixed: self.text.fixed,
                        cols: W,
                    }
                    .apply(&x, core::slice::from_mut(v));
                }
                *margin = scores[0] - scores[1];
                if !margin.is_finite() {
                    return Err(Error::Model);
                }
                if stop(i, *margin) {
                    break;
                }
            }
            Ok(skipped)
        })();
        s.reset();
        if result.is_err() {
            margins.fill(0.);
        }
        result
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
        if s.at == 0 && s.prefix > 1 && s.tokens[0] == START {
            if let Some(rows) = &self.start_cache {
                for (layer, row) in s.cache.iter_mut().zip(rows) {
                    layer[0] = *row;
                }
                s.at = 1;
                return Ok(Progress::Working);
            }
        }
        if self.kv_prefill && s.at + 1 < s.prefix && s.at < N && s.tokens[s.at] < self.count {
            self.advance(s, true)?;
            return Ok(Progress::Working);
        }
        let x = self.token_features(s)?;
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
        self.emit(s, &scores[..self.count])
    }
    // ------------------------=
    // FUNC: emit
    // DESC: Apply the same confidence and output bounds to both sparse and transformer logits.
    // ------------------=
    pub(crate) fn emit(&self, s: &mut State, scores: &[f32]) -> Result<Progress, Error> {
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
        // Only the proper-name token changes. Preserve astronomical terms,
        // generated IDs, and literal values recalled from a user's memory.
        let piece = if piece == b"Orbit" { b"Ariaes" } else { piece };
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
    pub(crate) tokens: [usize; N],
    pub(crate) branch: u8,
    pub(crate) comparison: f32,
    pub(crate) at: usize,
    first_key: usize,
    pub(crate) prefix: usize,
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
            branch: 0,
            comparison: 0.,
            at: 0,
            first_key: 0,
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
        self.branch = 0;
        self.comparison = 0.;
        self.at = 0;
        self.first_key = 0;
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

#[cfg(test)]
mod assessment_tests {
    use super::*;

    // ------------------------=
    // FUNC: identity_token
    // DESC: Verify that a longer mixed-case name still addresses the frozen identity token.
    // ------------------=
    #[test]
    fn identity_token() {
        let model = Model::load(MODEL).unwrap();
        let mut state = State::new();
        model.start(&mut state, b"orbit hello", false).unwrap();
        let expected = state.tokens[..state.prefix].to_vec();
        assert!(expected[1] >= FIRST);
        model.start(&mut state, b"Ariaes hello", false).unwrap();
        assert_eq!(&state.tokens[..state.prefix], expected.as_slice());
    }

    // ------------------------=
    // FUNC: prefix_matches_full_attention
    // DESC: Check every cached key and value and the full answer state after optimized prefill.
    // ------------------=
    #[test]
    fn prefix_matches_full_attention() {
        let mut model = Model::load(MODEL).unwrap();
        let mut state = State::new();
        let mut expected = None;
        for fast in [false, true] {
            state.reset();
            if fast {
                model.enable_kv_prefill();
                model.enable_fixed_dots();
            }
            state.prefix = 9;
            state.tokens[0] = START;
            for i in 1..8 {
                state.tokens[i] = 5 + i;
            }
            state.tokens[8] = ANSWER;
            for _ in 0..8 {
                model.step(&mut state).unwrap();
            }
            let features = model.token_features(&mut state).unwrap();
            let rows: [[[f32; W * 2]; 9]; LAYERS] =
                core::array::from_fn(|i| core::array::from_fn(|j| state.cache[i][j]));
            if let Some(reference) = expected {
                assert_eq!((features, rows), reference);
            } else {
                expected = Some((features, rows));
            }
        }
    }

    // ------------------------=
    // FUNC: fixed_start_matches_full_attention
    // DESC: Compare all private cache rows after a cold and a precomputed start.
    // ------------------=
    #[test]
    fn fixed_start_matches_full_attention() {
        let mut model = Model::load(MODEL).unwrap();
        let mut state = State::new();
        state.prefix = 2;
        state.tokens[0] = START;
        model.step(&mut state).unwrap();
        let expected: [[f32; 2 * W]; LAYERS] = core::array::from_fn(|i| state.cache[i][0]);
        state.reset();
        model.prepare_start();
        state.prefix = 2;
        state.tokens[0] = START;
        model.step(&mut state).unwrap();
        assert_eq!(state.at, 1);
        for (i, row) in expected.iter().enumerate() {
            assert_eq!(state.cache[i][0], *row);
        }
    }

    // ------------------------=
    // FUNC: rank_isolation
    // DESC: Compare partial projection and prefix reuse to an independent full vocabulary pass.
    // ------------------=
    #[test]
    fn rank_isolation() {
        let model = Model::load(include_bytes!("../artifacts/grounding/ariaes.bin")).unwrap();
        let mut state = State::new();
        let inputs: [&[u8]; 5] = [
            b"question what is blue text blue",
            b"question what is blue text blue",
            b"question what is blue",
            b"question what is blue text red",
            b"what is red",
        ];
        let expected = inputs.map(|row| {
            model
                .label_margin(&mut state, row, [b"A", b"B"], |_, _| {})
                .unwrap()
        });
        for reuse in [true, false] {
            let mut scores = [0.; 5];
            let saved = model
                .rank_group(&mut state, &inputs, reuse, &mut scores)
                .unwrap();
            assert_eq!(saved > 0, reuse);
            assert_eq!(scores, expected);
            assert_eq!(state.at, 0);
            assert!(state.cache.iter().flatten().flatten().all(|&v| v == 0.));
        }
        assert!(model
            .rank_group(&mut state, &inputs, true, &mut [0.; 4])
            .is_err());
        assert!(model
            .rank_group(&mut state, &[inputs[0], b"\x00"], true, &mut [0.; 2])
            .is_err());
        assert!(state.tokens.iter().all(|&id| id == 0));
        assert!(state.cache.iter().flatten().flatten().all(|&v| v == 0.));
    }

    // ------------------------=
    // FUNC: study_erasure
    // DESC: Confirm the native attention window excludes erased study tokens and resets between requests.
    // ------------------=
    #[test]
    fn study_erasure() {
        let model = Model::load(include_bytes!("../artifacts/recall/ariaes.bin")).unwrap();
        let mut state = State::new();
        let mut out = [0.; 10];
        model
            .probe(
                &mut state,
                &[
                    "Remember digits 5 8 2",
                    "Wait. a b c d e",
                    "Now which number at 2?",
                ],
                b"0123456789",
                &mut out,
                // Force an unambiguous final token so the decoder's abstention reset
                // cannot erase the evidence we want to inspect after prefill.
                |_, logits| logits[FIRST] = 1e6,
            )
            .unwrap();
        assert_eq!(state.first_key, 6);
        assert_eq!(&state.tokens[1..6], &[0; 5]);
        for layer in &state.cache {
            assert!(layer[..6].iter().flatten().all(|&v| v == 0.));
            assert!(layer[6].iter().any(|&v| v != 0.));
        }
        assert!(out.iter().all(|v| v.is_finite()));
        state.reset();
        assert_eq!(state.first_key, 0);
        assert!(state.cache.iter().flatten().flatten().all(|&v| v == 0.));
    }
}
