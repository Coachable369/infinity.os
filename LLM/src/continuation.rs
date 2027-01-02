//! Sequence-level routing for continued checkpoints. All inputs use the same tokenizer and weights.
use crate::ariaes::{Error, Model, State};
use crate::specialist::EXPERTS;

pub(crate) struct Continuation<'a> {
    pub model: Model<'a>,
    pub memory: Option<Model<'a>>,
    pub perception: Option<crate::vision::Perception<'a>>,
    pub meaning: Option<crate::meaning::Meaning<'a>>,
    pub expert: usize,
    pub reasoning: Option<[usize; 4]>,
    pub concepts: Option<[usize; 3]>,
    pub fluid: Option<[usize; 3]>,
    pub structure: Option<crate::structure::Structure<'a>>,
    weights: &'a [u8],
}

// ------------------------=
// FUNC: index
// DESC: Read a little-endian field from an already bounded header.
// ------------------=
fn index(raw: &[u8]) -> usize {
    u32::from_le_bytes(raw[..4].try_into().unwrap()) as usize
}

impl<'a> Continuation<'a> {
    // ------------------------=
    // FUNC: split
    // DESC: Validate both embedded attention models and every routing row before enabling inference.
    // ------------------=
    pub fn split(raw: &'a [u8]) -> Result<(Model<'a>, Option<Self>), Error> {
        if let Some(bytes) = raw.strip_prefix(b"ORBR09\0\0") {
            let n = index(bytes.get(4..8).ok_or(Error::Model)?);
            let (extra, inner) = bytes[8..].split_at_checked(n).ok_or(Error::Model)?;
            if !inner.starts_with(b"ORBR08\0\0") {
                return Err(Error::Model);
            }
            let (model, parent) = Self::split(inner)?;
            let mut c = parent.ok_or(Error::Model)?;
            let r = index(bytes);
            let s = c.structure.as_mut().ok_or(Error::Model)?;
            if r >= EXPERTS
                || r == s.route
                || r == c.expert
                || c.fluid.ok_or(Error::Model)?.contains(&r)
                || c.reasoning.ok_or(Error::Model)?.contains(&r)
                || c.concepts.ok_or(Error::Model)?.contains(&r)
            {
                return Err(Error::Model);
            }
            s.walk = Some(r);
            s.extend(extra)?;
            return Ok((model, Some(c)));
        }
        if let Some(bytes) = raw.strip_prefix(b"ORBR08\0\0") {
            let header = bytes.get(..16).ok_or(Error::Model)?;
            let n = index(&header[12..]);
            let (data, inner) = bytes[16..].split_at_checked(n).ok_or(Error::Model)?;
            if !inner.starts_with(b"ORBR07\0\0") {
                return Err(Error::Model);
            }
            let (model, parent) = Self::split(inner)?;
            let mut c = parent.ok_or(Error::Model)?;
            let r = index(header);
            if r >= EXPERTS
                || r == c.expert
                || c.fluid.ok_or(Error::Model)?.contains(&r)
                || c.reasoning.ok_or(Error::Model)?.contains(&r)
                || c.concepts.ok_or(Error::Model)?.contains(&r)
            {
                return Err(Error::Model);
            }
            c.structure = Some(crate::structure::Structure::load(
                data,
                r,
                index(&header[4..]),
                index(&header[8..]),
            )?);
            return Ok((model, Some(c)));
        }
        if let Some(payload) = raw.strip_prefix(b"ORBR07\0\0") {
            let inner = payload.get(12..).ok_or(Error::Model)?;
            if !inner.starts_with(b"ORBR06\0\0") {
                return Err(Error::Model);
            }
            let (mut model, parent) = Self::split(inner)?;
            let mut c = parent.ok_or(Error::Model)?;
            let routes = core::array::from_fn(|i| index(&payload[i * 4..]));
            for (i, &r) in routes.iter().enumerate() {
                if r >= EXPERTS
                    || r == c.expert
                    || routes[..i].contains(&r)
                    || c.concepts.ok_or(Error::Model)?.contains(&r)
                    || c.reasoning.ok_or(Error::Model)?.contains(&r)
                {
                    return Err(Error::Model);
                }
            }
            c.fluid = Some(routes);
            model.enable_fixed_dots();
            c.model.enable_fixed_dots();
            return Ok((model, Some(c)));
        }
        if let Some(payload) = raw.strip_prefix(b"ORBR06\0\0") {
            let count = index(payload.get(12..16).ok_or(Error::Model)?);
            let end = count
                .checked_mul(8)
                .and_then(|v| v.checked_add(16))
                .ok_or(Error::Model)?;
            let inner = payload.get(end..).ok_or(Error::Model)?;
            if !inner.starts_with(b"ORBR05\0\0") {
                return Err(Error::Model);
            }
            let (mut model, parent) = Self::split(inner)?;
            let mut c = parent.ok_or(Error::Model)?;
            let prior = c.reasoning.ok_or(Error::Model)?;
            let routes: [usize; 3] = core::array::from_fn(|i| index(&payload[4 * i..]));
            for (i, &r) in routes.iter().enumerate() {
                if r >= EXPERTS || prior.contains(&r) || r == c.expert || routes[..i].contains(&r) {
                    return Err(Error::Model);
                }
            }
            c.concepts = Some(routes);
            c.meaning
                .as_mut()
                .ok_or(Error::Model)?
                .attach(&payload[16..end])?;
            model.enable_kv_prefill();
            c.model.enable_kv_prefill();
            return Ok((model, Some(c)));
        }
        if let Some(bytes) = raw.strip_prefix(b"ORBR05\0\0") {
            let inner = bytes.get(16..).ok_or(Error::Model)?;
            if !inner.starts_with(b"ORBR04\0\0") {
                return Err(Error::Model);
            }
            let (mut model, parent) = Self::split(inner)?;
            let mut c = parent.ok_or(Error::Model)?;
            let routes: [usize; 4] = core::array::from_fn(|i| index(&bytes[i * 4..]));
            for (i, &r) in routes.iter().enumerate() {
                if r >= EXPERTS || r == c.expert || routes[..i].contains(&r) {
                    return Err(Error::Model);
                }
            }
            c.reasoning = Some(routes);
            model.prepare_start();
            c.model.prepare_start();
            return Ok((model, Some(c)));
        }
        let lexical = raw.starts_with(b"ORBR04\0\0");
        if lexical || raw.starts_with(b"ORBR03\0\0") {
            let header = if lexical { 20 } else { 16 };
            let payload = raw.get(header..).ok_or(Error::Model)?;
            let n = index(&raw[8..]);
            let m = index(&raw[12..]);
            let parent = payload.get(..n).ok_or(Error::Model)?;
            if !parent.starts_with(b"ORBR02\0\0") {
                return Err(Error::Model);
            }
            let rest = &payload[n..];
            let memory = Model::load(rest.get(..m).ok_or(Error::Model)?)?;
            let extra = &rest[m..];
            let (view, meaning) = if lexical {
                let len = index(&raw[16..]);
                let language =
                    crate::meaning::Meaning::load(extra.get(len..).ok_or(Error::Model)?)?;
                (&extra[..len], Some(language))
            } else {
                (extra, None)
            };
            let perception = crate::vision::Perception::load(view)?;
            let (base, continued) = Self::split(parent)?;
            let mut c = continued.ok_or(Error::Model)?;
            c.memory = Some(memory);
            c.perception = Some(perception);
            c.meaning = meaning;
            return Ok((base, Some(c)));
        }
        if !raw.starts_with(b"ORBR02\0\0") {
            return Ok((Model::load(raw)?, None));
        }
        let payload = raw.get(20..).ok_or(Error::Model)?;
        let n = index(&raw[8..]);
        let m = index(&raw[12..]);
        let expert = index(&raw[16..]);
        let first = Model::load(payload.get(..n).ok_or(Error::Model)?)?;
        let rest = &payload[n..];
        let model = Model::load(rest.get(..m).ok_or(Error::Model)?)?;
        let weights = &rest[m..];
        if weights.len() != model.count * 12
            || expert >= EXPERTS
            || weights
                .chunks_exact(4)
                .any(|v| !f32::from_le_bytes(v.try_into().unwrap()).is_finite())
        {
            return Err(Error::Model);
        }
        Ok((
            first,
            Some(Self {
                model,
                memory: None,
                perception: None,
                meaning: None,
                expert,
                reasoning: None,
                concepts: None,
                fluid: None,
                structure: None,
                weights,
            }),
        ))
    }

    // ------------------------=
    // FUNC: select
    // DESC: Pool learned token logits and abstain to the original decoder on uncertain routing.
    // ------------------=
    pub fn select(&self, state: &State) -> u8 {
        let mut sums = [0.; 3];
        for &id in &state.tokens[..state.prefix - 1] {
            for (sum, raw) in sums.iter_mut().zip(self.weights[12 * id..].chunks_exact(4)) {
                *sum += f32::from_le_bytes(raw.try_into().unwrap());
            }
        }
        let best = if sums[1] >= sums[2] { 1 } else { 2 };
        if sums[best] > sums[0] + 2. {
            best as u8
        } else {
            0
        }
    }

    // ------------------------=
    // FUNC: relative
    // DESC: Encode the distance to prior individual symbols independent of their identities.
    // ------------------=
    pub fn relative(&self, state: &State) -> [f32; 128] {
        let mut seen = [0usize; 128];
        let mut x = [0.; 128];
        let mut pos = 0;
        for &id in &state.tokens[1..state.prefix - 1] {
            let item = self.model.word(self.model.vocab[id]);
            if item.len() == 1 && item[0].is_ascii_alphanumeric() {
                let previous = &mut seen[item[0] as usize];
                let d = pos + 1 - *previous;
                x[8 * pos + if *previous > 0 && d < 8 { d } else { 0 }] = 1.;
                *previous = pos + 1;
                pos += 1;
                if pos == 16 {
                    break;
                }
            }
        }
        x
    }
}
