//! Ariaes Core. Caller-owned resident Q4 weights. No dynamic allocation, thread, file or device I/O.
use crate::continuation::Continuation;
use crate::ariaes::{Error, Model, Progress, State, MODEL};
use sha2::{Digest, Sha256};

const W: usize = 128;
const H: usize = 3808;
pub const EXPERTS: usize = 512;
const UP: usize = H * (4 + W / 2);
const STRIDE: usize = UP + W * (4 + H / 2);
const OFFSET: usize = 52 + EXPERTS * W * 4;
pub const SIZE: usize = OFFSET + EXPERTS * STRIDE + 4;

pub struct Core<'a> {
    model: Model<'a>,
    continued: Option<Continuation<'a>>,
    centers: &'a [u8],
    bank: &'a [u8],
    gain: f32,
    transitions: crate::composition::Tables,
}

// ------------------------=
// FUNC: scalar
// DESC: Decode a checked little-endian weight slice without alignment assumptions.
// ------------------=
fn scalar(b: &[u8]) -> f32 {
    f32::from_le_bytes(b[..4].try_into().unwrap())
}

// ------------------------=
// FUNC: project
// DESC: Quantize activations and accumulate two signed Q4 weights per byte with bounded i32 dots.
// ------------------=
fn project<const C: usize, const R: usize>(block: &[u8], x: &[f32; C], out: &mut [f32; R]) {
    project_rows(block, x, out, R)
}

// ------------------------=
// FUNC: project_rows
// DESC: Read only the required output channels, retaining the full serialized scale stride.
// ------------------=
fn project_rows<const C: usize>(block: &[u8], x: &[f32; C], out: &mut [f32], rows: usize) {
    let (scales, weights) = block.split_at(4 * rows);
    let peak = x.iter().fold(1e-12f32, |v, a| v.max(a.abs()));
    let mut q = [0i8; C];
    for (b, &v) in q.iter_mut().zip(x) {
        *b = libm::roundf(v * (127. / peak)) as i8;
    }
    for ((v, row), scale) in out
        .iter_mut()
        .zip(weights.chunks_exact(C / 2))
        .zip(scales.chunks_exact(4))
    {
        let dot: i32 = row
            .iter()
            .zip(q.chunks_exact(2))
            .map(|(&p, z)| {
                ((p & 15) as i32 - 8) * z[0] as i32 + ((p >> 4) as i32 - 8) * z[1] as i32
            })
            .sum();
        *v = dot as f32 * scalar(scale) * (peak / 127.);
    }
}

// ------------------------=
// FUNC: sparse_up
// DESC: Accumulate only active one-hot features, using the same Q4 weights and Q8 scaling as project.
// ------------------=
fn sparse_up(block: &[u8], x: &[f32; W], out: &mut [f32; H]) {
    let mut columns = [0usize; 16];
    let mut n = 0;
    for (i, &v) in x.iter().enumerate() {
        if v == 0. {
            continue;
        }
        if v != 1. || n == columns.len() {
            return project(block, x, out);
        }
        columns[n] = i;
        n += 1;
    }
    let (scales, w) = block.split_at(4 * H);
    for ((row, scale), v) in w.chunks_exact(W / 2).zip(scales.chunks_exact(4)).zip(out) {
        let dot = columns[..n]
            .iter()
            .map(|&i| ((row[i / 2] >> ((i % 2) * 4)) & 15) as i32 - 8)
            .sum::<i32>();
        *v = (dot * 127) as f32 * scalar(scale) * (1. / 127.);
    }
}

impl<'a> Core<'a> {
    // ------------------------=
    // FUNC: classify_digit
    // DESC: Return all ten native logits for a 14x14 image of four-bit intensities.
    // ------------------=
    pub fn classify_digit(&self, pixels: &[u8; 196]) -> Option<[f32; 10]> {
        self.continued
            .as_ref()?
            .meaning
            .as_ref()?
            .heads
            .as_ref()?
            .classify(pixels)
    }
    // ------------------------=
    // FUNC: compare_patterns
    // DESC: Compare positional repetition structure over arbitrary byte alphabets.
    // ------------------=
    pub fn compare_patterns(&self, a: &[u8], b: &[u8]) -> Option<f32> {
        self.continued
            .as_ref()?
            .meaning
            .as_ref()?
            .heads
            .as_ref()?
            .relations(a, b)
    }
    // ------------------------=
    // FUNC: load
    // DESC: Bind the residual bank to its exact backbone and authenticate bytes against a supplied digest.
    // ------------------=
    pub fn load(b: &'a [u8], expected: &[u8; 32]) -> Result<Self, Error> {
        Self::paired(MODEL, b, expected)
    }
    // ------------------------=
    // FUNC: paired
    // DESC: Verify a new bank against its specific remapped vocabulary and attention weights.
    // ------------------=
    pub fn paired(base: &'a [u8], b: &'a [u8], expected: &[u8; 32]) -> Result<Self, Error> {
        if b.len() != SIZE
            || &b[..8] != b"ORBC01\0\0"
            || b[8..12] != (W as u32).to_le_bytes()
            || b[12..16] != (H as u32).to_le_bytes()
            || b[16..20] != (EXPERTS as u32).to_le_bytes()
            || b[20..52] != Sha256::digest(base)[..]
            || Sha256::digest(b)[..] != expected[..]
        {
            return Err(Error::Model);
        }
        let gain = scalar(&b[SIZE - 4..]);
        let centers = &b[52..OFFSET];
        let bank = &b[OFFSET..SIZE - 4];
        if !(0.0..=1.5).contains(&gain) || centers.chunks_exact(4).any(|s| !(scalar(s).abs() <= 1.))
        {
            return Err(Error::Model);
        }
        for expert in bank.chunks_exact(STRIDE) {
            for scales in [&expert[..H * 4], &expert[UP..UP + W * 4]] {
                if scales
                    .chunks_exact(4)
                    .any(|s| !(scalar(s) > 0. && scalar(s) < 1.))
                {
                    return Err(Error::Model);
                }
            }
        }
        let (model, continued) = Continuation::split(base)?;
        let mut core = Self {
            model,
            continued,
            centers,
            bank,
            gain,
            transitions: [[[0; 3]; 3]; 2],
        };
        if let Some(routes) = core.continued.as_ref().and_then(|c| c.reasoning) {
            for (kind, &route) in routes[..2].iter().enumerate() {
                for i in 0..9 {
                    let mut x = [0.; W];
                    x[i / 3] = 1.;
                    x[3 + i % 3] = 1.;
                    x[6] = 1.;
                    let z = core.message(route, &x);
                    let mut k = 0;
                    for j in 1..3 {
                        if z[j] > z[k] {
                            k = j;
                        }
                    }
                    core.transitions[kind][i / 3][i % 3] = k as u8;
                }
            }
        }
        Ok(core)
    }
    // ------------------------=
    // FUNC: enable_joint_views
    // DESC: Enable experimental symmetric exchange of candidate solids between two independent views.
    // ------------------=
    pub fn enable_joint_views(&mut self) -> Result<(), Error> {
        self.continued.as_mut().and_then(|c| c.structure.as_mut())
            .filter(|s| s.walk.is_some()).ok_or(Error::Model)?.joint = true;
        Ok(())
    }
    // ------------------------=
    // FUNC: enable_dependencies
    // DESC: Opt into experimental rule composition only on a checkpoint with a trained intersection route.
    // ------------------=
    pub fn enable_dependencies(&mut self) -> Result<(), Error> {
        let s = self
            .continued
            .as_mut()
            .and_then(|c| c.structure.as_mut())
            .filter(|s| s.walk.is_some())
            .ok_or(Error::Model)?;
        s.dependencies = true;
        Ok(())
    }
    // ------------------------=
    // FUNC: message
    // DESC: Evaluate a full resident Q4 expert with a three-channel reasoning readout.
    // ------------------=
    fn message(&self, route: usize, x: &[f32; W]) -> [f32; 3] {
        let e = &self.bank[route * STRIDE..(route + 1) * STRIDE];
        let mut h = [0.; H];
        let mut z = [0.; W];
        if self
            .continued
            .as_ref()
            .and_then(|c| c.structure.as_ref())
            .is_some_and(|s| s.walk.is_some())
        {
            sparse_up(&e[..UP], x, &mut h);
        } else {
            project(&e[..UP], x, &mut h);
        }
        for v in &mut h {
            *v = v.max(0.);
        }
        if self
            .continued
            .as_ref()
            .is_some_and(|c| c.structure.is_some())
        {
            project_rows(&e[UP..], &h, &mut z[..3], W);
        } else {
            project(&e[UP..], &h, &mut z);
        }
        [z[0], z[1], z[2]]
    }
    // ------------------------=
    // FUNC: from_hex
    // DESC: Accept a trusted hexadecimal digest from a manifest without allocating a string.
    // ------------------=
    pub fn from_hex(b: &'a [u8], hex: &str) -> Result<Self, Error> {
        if hex.len() != 64 || !hex.is_ascii() {
            return Err(Error::Model);
        }
        let mut digest = [0; 32];
        for (i, d) in digest.iter_mut().enumerate() {
            *d = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).map_err(|_| Error::Model)?;
        }
        Self::load(b, &digest)
    }
    // ------------------------=
    // FUNC: start_guided
    // DESC: Ground likely guide queries in a training paraphrase before running normal neural decoding.
    // ------------------=
    pub fn start_guided(&self, s: &mut State, input: &[u8]) -> Result<(), Error> {
        self.start(s, crate::anchors::anchor(input).unwrap_or(input))
    }
    // ------------------------=
    // FUNC: start
    // DESC: Preserve the original vocabulary, input bounds and per-request cache reset.
    // ------------------=
    pub fn start(&self, s: &mut State, input: &[u8]) -> Result<(), Error> {
        self.begin(s, input, false)
    }
    // ------------------------=
    // FUNC: start_dialogue
    // DESC: Use the conversation tokenizer for the paired dialogue bank.
    // ------------------=
    pub(crate) fn start_dialogue(&self, s: &mut State, input: &[u8]) -> Result<(), Error> {
        self.begin(s, input, true)
    }
    // ------------------------=
    // FUNC: begin
    // DESC: Use one learned routing decision for both autoregressive and forced-choice decoding.
    // ------------------=
    fn begin(&self, s: &mut State, input: &[u8], dialogue: bool) -> Result<(), Error> {
        if let Some(c) = &self.continued {
            let structured = c.structure.as_ref().and_then(|r| {
                r.predict(
                    input,
                    || c.meaning.as_ref()?.compare(input, &c.model),
                    |route, x| {
                        let z = self.message(route, x);
                        z[1] - z[0]
                    },
                )
            });
            let mut natural = structured.is_some_and(|v| v.0);
            if let Some(score) = structured
                .map(|v| v.1)
                .or_else(|| c.perception.as_ref().and_then(|p| p.compare(input)))
                .or_else(|| {
                    let routes = c.reasoning?;
                    crate::composition::infer(
                        input,
                        c.meaning.as_ref()?,
                        &self.transitions,
                        c.concepts.map(|routes| {
                            move |k: usize, x: &[f32; W]| {
                                let z = self.message(routes[k], x);
                                z[1] - z[0]
                            }
                        }),
                        c.fluid.map(|routes| {
                            move |k: usize, x: &[f32; W]| {
                                let z = self.message(routes[k], x);
                                z[1] - z[0]
                            }
                        }),
                        |k, x| {
                            let z = self.message(routes[k], x);
                            z[1] - z[0]
                        },
                    )
                    .map(|(plain, margin)| {
                        natural = plain;
                        margin
                    })
                })
                .or_else(|| {
                    let value = c.meaning.as_ref()?.compare(input, &c.model)?;
                    natural = c.concepts.is_some()
                        && input.iter().rev().find(|b| !b.is_ascii_whitespace()) == Some(&b'?');
                    Some(value)
                })
            {
                s.reset();
                s.prefix = 2;
                s.tokens[..2].copy_from_slice(&[2, 3]);
                s.branch = if natural { 4 } else { 3 };
                s.comparison = score;
                return Ok(());
            }
            if c.model.encode(s, input, false, dialogue).is_ok() {
                s.branch = c.select(s);
                if s.branch != 0 {
                    return Ok(());
                }
            }
        }
        self.model.encode(s, input, false, dialogue)
    }
    // ------------------------=
    // FUNC: relational
    // DESC: Score the unrestricted vocabulary from the compressed relative-position expert.
    // ------------------=
    fn relational(&self, c: &Continuation, x: &[f32; W], scores: &mut [f32]) {
        let e = &self.bank[c.expert * STRIDE..(c.expert + 1) * STRIDE];
        let mut h = [0.; H];
        let mut z = [0.; W];
        if self
            .continued
            .as_ref()
            .and_then(|c| c.structure.as_ref())
            .is_some_and(|s| s.walk.is_some())
        {
            sparse_up(&e[..UP], x, &mut h);
        } else {
            project(&e[..UP], x, &mut h);
        }
        for v in &mut h {
            *v = v.max(0.);
        }
        project(&e[UP..], &h, &mut z);
        c.model.project_text(&z, scores);
    }
    // ------------------------=
    // FUNC: refine
    // DESC: Select the nearest spherical centroid and add just its compressed expert's calibrated residual.
    // ------------------=
    fn refine(&self, x: &mut [f32; W]) -> usize {
        let mut best = f32::NEG_INFINITY;
        let mut route = 0;
        for (i, c) in self.centers.chunks_exact(W * 4).enumerate() {
            let score: f32 = c
                .chunks_exact(4)
                .zip(x.iter())
                .map(|(a, b)| scalar(a) * b)
                .sum();
            if score > best {
                best = score;
                route = i;
            }
        }
        self.apply_route(x, route);
        route
    }
    // ------------------------=
    // FUNC: apply_route
    // DESC: Apply exactly one signed Q4 residual, shared by normal and research-only routes.
    // ------------------=
    fn apply_route(&self, x: &mut [f32; W], route: usize) {
        let expert = &self.bank[route * STRIDE..(route + 1) * STRIDE];
        let mut h = [0.; H];
        let mut delta = [0.; W];
        project(&expert[..UP], x, &mut h);
        for v in &mut h {
            *v = v.max(0.);
        }
        project(&expert[UP..], &h, &mut delta);
        for (v, d) in x.iter_mut().zip(delta) {
            *v += self.gain * d;
        }
    }
    // ------------------------=
    // FUNC: fabric_state
    // DESC: Extract a normalized state from known words only, without changing the live session.
    // ------------------=
    #[cfg(feature = "acf-probe")]
    pub fn fabric_state(&self, s: &mut State, text: &[u8]) -> Option<[f32; W]> {
        let mut buf = [0; 512];
        let mut n = 0;
        for w in text.split(|v| !v.is_ascii_alphanumeric()).filter(|w| !w.is_empty()) {
            if n + w.len() + 1 > buf.len() { break; }
            if self.model.vocab[6..self.model.count].binary_search_by(|&p| self.model.word(p).cmp(w)).is_ok() {
                buf[n..n+w.len()].copy_from_slice(w);
                n += w.len();
                buf[n] = b' ';
                n += 1;
            }
        }
        self.model.encode(s, &buf[..n], false, true).ok()?;
        while s.at + 1 < s.prefix { self.model.step(s).ok()?; }
        let mut state = None;
        let _ = self.model.step_with(s, |x, _| state = Some(*x));
        s.reset();
        state
    }
    // ------------------------=
    // FUNC: fabric_apply
    // DESC: Apply one bounded research proposal without changing bank data or attention state.
    // ------------------=
    #[cfg(feature = "acf-probe")]
    pub fn fabric_apply(&self, route: usize, x: &mut [f32; W]) -> Result<(), Error> {
        if route >= EXPERTS || !x.iter().all(|v| v.is_finite() && v.abs() <= 64.) {
            return Err(Error::Unsupported);
        }
        self.apply_route(x, route);
        Ok(())
    }
    // ------------------------=
    // FUNC: step
    // DESC: Bound residual influence and fall back if a specialist obscures a confident decision.
    // ------------------=
    pub fn step(&self, s: &mut State) -> Result<(Progress, Option<usize>), Error> {
        self.decode(s, false)
    }
    // ------------------------=
    // FUNC: adaptive_step
    // DESC: Skip expert reads whenever the confidence gate guarantees an identical greedy token.
    // ------------------=
    pub fn adaptive_step(&self, s: &mut State) -> Result<(Progress, Option<usize>), Error> {
        self.decode(s, true)
    }
    // ------------------------=
    // FUNC: decode
    // DESC: Share inference between full routing and the equivalent branch-on-uncertainty path.
    // ------------------=
    fn decode(&self, s: &mut State, adaptive: bool) -> Result<(Progress, Option<usize>), Error> {
        if let Some(c) = self.continued.as_ref().filter(|_| s.branch != 0) {
            // The continued heads predict exactly one token per query.
            if !s.text().is_empty() {
                // Class IDs are public. Keep the original token namespace for paired comparisons.
                s.tokens[s.at] = self.model.vocab[6..self.model.count]
                    .binary_search_by(|&p| self.model.word(p).cmp(s.text()))
                    .map_or(1, |i| i + 6);
                s.at += 1;
                s.prefix = 0;
                s.branch = 0;
                return Ok((Progress::Text, None));
            }
            if matches!(s.branch, 3 | 4) {
                let (output, labels): (_, [&[u8]; 2]) = if s.branch == 4 {
                    (&self.model, [b"yes", b"no"])
                } else {
                    (&c.model, [b"A", b"B"])
                };
                let mut scores = [f32::NEG_INFINITY; crate::ariaes::CAPACITY];
                for (label, value) in labels.into_iter().zip([s.comparison, -s.comparison]) {
                    let i = output.vocab[6..output.count]
                        .binary_search_by(|&p| output.word(p).cmp(label))
                        .map_err(|_| Error::Model)?;
                    scores[6 + i] = value / 2.;
                }
                s.at = s.prefix;
                return Ok((output.emit(s, &scores[..output.count])?, None));
            }
            if s.branch == 2 {
                let mut scores = [0.; crate::ariaes::CAPACITY];
                let scores = &mut scores[..c.model.count];
                self.relational(c, &c.relative(s), scores);
                s.at = s.prefix;
                return Ok((c.model.emit(s, scores)?, Some(c.expert)));
            }
            return Ok((c.model.step(s)?, None));
        }
        let mut route = None;
        let progress = self.model.step_with(s, |x, scores| {
            route = self.refine_scores(x, scores, adaptive);
        })?;
        Ok((progress, route))
    }
    // ------------------------=
    // FUNC: refine_scores
    // DESC: Share the exact native confidence gate between decoding and choice measurements.
    // ------------------=
    fn refine_scores(&self, x: &[f32; W], scores: &mut [f32], adaptive: bool) -> Option<usize> {
        if adaptive && margin(scores).1 >= 1.5 {
            return None;
        }
        let mut h = *x;
        let route = self.refine(&mut h);
        let mut refined = [0.; crate::ariaes::CAPACITY];
        let candidate = &mut refined[..scores.len()];
        self.model.project_text(&h, candidate);
        combine(scores, candidate);
        Some(route)
    }
    // ------------------------=
    // FUNC: probe
    // DESC: Restrict a scored query to the retained delay state and clear all state on return.
    // ------------------=
    pub fn probe(
        &self,
        state: &mut State,
        parts: &[&str],
        labels: &[u8],
        output: &mut [f32],
    ) -> Result<(), Error> {
        if let (Some(c), Some(first)) = (&self.continued, parts.first()) {
            if let Some(memory) = &c.memory {
                if parts.len() == 3
                    && first
                        .split_ascii_whitespace()
                        .rev()
                        .take_while(|w| w.len() == 1 && w.as_bytes()[0].is_ascii_digit())
                        .count()
                        >= 3
                {
                    let result = memory.probe(state, parts, labels, output, |_, _| {});
                    state.reset();
                    return result;
                }
            }
            // Decide from the study only. No retained input, router features or answer across the delay.
            if c.model.encode(state, first.as_bytes(), false, true).is_ok() && c.select(state) == 1
            {
                let result = c.model.probe(state, parts, labels, output, |_, _| {});
                state.reset();
                return result;
            }
        }
        let result = self.model.probe(state, parts, labels, output, |x, scores| {
            self.refine_scores(x, scores, true);
        });
        state.reset();
        result
    }
    // ------------------------=
    // FUNC: label_margin
    // DESC: Use the adaptive resident bank on the first prediction without any language tools.
    // ------------------=
    pub(crate) fn label_margin(
        &self,
        state: &mut State,
        input: &[u8],
        labels: [&[u8]; 2],
    ) -> Result<f32, Error> {
        if let Some(c) = &self.continued {
            self.begin(state, input, true)?;
            if matches!(state.branch, 3 | 4) {
                let natural = state.branch == 4;
                let value = state.comparison;
                state.reset();
                return match (natural, labels) {
                    (false, [b"A", b"B"]) | (true, [b"yes", b"no"]) => Ok(value),
                    (false, [b"B", b"A"]) | (true, [b"no", b"yes"]) => Ok(-value),
                    _ => Err(Error::Unsupported),
                };
            }
            if state.branch != 0 {
                let features = (state.branch == 2).then(|| c.relative(state));
                return c.model.label_margin(state, input, labels, |_, scores| {
                    if let Some(x) = features {
                        self.relational(c, &x, scores);
                    }
                });
            }
        }
        self.model.label_margin(state, input, labels, |x, scores| {
            self.refine_scores(x, scores, true);
        })
    }
}

// ------------------------=
// FUNC: margin
// DESC: Return the most likely legal text token and gap to its closest alternative.
// ------------------=
fn margin(scores: &[f32]) -> (usize, f32) {
    let mut winner = 4;
    let mut second = f32::NEG_INFINITY;
    for i in 6..scores.len() {
        if scores[i] > scores[winner] {
            second = scores[winner];
            winner = i;
        } else {
            second = second.max(scores[i]);
        }
    }
    (winner, scores[winner] - second)
}

// ------------------------=
// FUNC: combine
// DESC: Limit any log-odds swing and allow a specialist to resolve only uncertain tokens.
// ------------------=
fn combine(scores: &mut [f32], candidate: &mut [f32]) {
    let (original, gap) = margin(scores);
    for (v, &base) in candidate.iter_mut().zip(scores.iter()) {
        *v = base + ((*v - base) * 0.5).clamp(-1.5, 1.5);
    }
    let (winner, confidence) = margin(candidate);
    if confidence >= 1.5 && (gap < 1.5 || winner == original) {
        scores.copy_from_slice(candidate);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // ------------------------=
    // FUNC: confidence_gate
    // DESC: Verify that a confident base answer survives a contradictory residual but a tie can resolve.
    // ------------------=
    #[test]
    fn confidence_gate() {
        let mut strong = [0., 0., 0., 0., 0., 0., 4., 2.];
        let mut other = [0., 0., 0., 0., 0., 0., -10., 20.];
        combine(&mut strong, &mut other);
        assert_eq!(margin(&strong), (6, 2.));
        let mut uncertain = [0., 0., 0., 0., 0., 0., 2., 2.];
        combine(&mut uncertain, &mut [0., 0., 0., 0., 0., 0., -10., 20.]);
        assert_eq!(margin(&uncertain), (7, 3.));
    }
    // ------------------------=
    // FUNC: q4_rows
    // DESC: Check nibble order, negative weights, per-row scales and zero activations.
    // ------------------=
    #[test]
    fn q4_rows() {
        let mut block = alloc::vec![0u8;UP];
        for s in block[..H * 4].chunks_exact_mut(4) {
            s.copy_from_slice(&0.23f32.to_le_bytes())
        }
        for (i, v) in block[H * 4..].iter_mut().enumerate() {
            *v = (29 * i + 11) as u8
        }
        let mut x = [0.; W];
        let mut a = [0.; H];
        let mut b = [0.; H];
        for i in 0..19 {
            x[7 * i] = 1.;
            sparse_up(&block, &x, &mut a);
            project(&block, &x, &mut b);
            assert!(a == b);
        }
        let bytes = [0, 0, 0, 63, 0, 0, 128, 62, 0x1f, 0x88, 0xf1, 0x88];
        let mut y = [0.; 2];
        project(&bytes, &[1., -1., 0., 0.], &mut y);
        assert_eq!(y, [7., -3.5]);
        project(&bytes, &[0.; 4], &mut y);
        assert_eq!(y, [0.; 2]);
        assert!(Core::load(&bytes, &[0; 32]).is_err());
    }
}
