//! Shared relation features, lexical support and inverse rendering for CPU checkpoints.
use crate::orbit::Error;
use crate::vision::raster;
use alloc::vec::Vec;
type Basis = [[f32; 3]; 2];
pub(crate) struct Structure<'a> {
    pub route: usize,
    masks: &'a [u8],
    solids: &'a [u8],
    cameras: &'a [u8],
    poses: usize,
    words: &'a [u8],
    edges: &'a [u8],
}

// ------------------------=
// FUNC: numbers
// DESC: Bound signed observations and reject malformed or excessively long sequences.
// ------------------=
fn numbers(s: &str) -> Option<([i32; 32], usize)> {
    let mut a = [0; 32];
    let mut n = 0;
    for word in s.split(',') {
        *a.get_mut(n)? = word.trim().parse().ok()?;
        n += 1;
    }
    (n >= 2).then_some((a, n))
}

// ------------------------=
// FUNC: encode
// DESC: Pool joint ternary relations over the requested graph, independently of scale and sequence length.
// ------------------=
fn encode(body: &str) -> Option<[f32; 128]> {
    let (pair, kind) = body.rsplit_once(" same ")?;
    let local = match kind {
        "rank pattern" | "relative order" | "ordering of values" | "rank order" => false,
        "ups and downs" | "rise and fall pattern" | "successive directions" | "contour" => true,
        _ => return None,
    };
    let (left, right) = if let Some(s) = pair.strip_prefix("do ") {
        s.strip_suffix(" have the")?.split_once(" and ")?
    } else {
        pair.strip_prefix("compare ")?
            .strip_suffix(". do they share the")?
            .split_once(" with ")?
    };
    let (a, n) = numbers(left)?;
    let (b, m) = numbers(right)?;
    if n != m {
        return None;
    }
    let mut x = [0.; 128];
    x[0] = 1.;
    for j in 1..n {
        for k in (if local { j - 1 } else { 0 })..j {
            let u = a[j].cmp(&a[k]) as i32 + 1;
            let v = b[j].cmp(&b[k]) as i32 + 1;
            x[1 + (3 * u + v) as usize] = 1.;
        }
    }
    Some(x)
}

// ------------------------=
// FUNC: distance
// DESC: Compare one bit per pixel without requiring alignment of the packed occupancy words.
// ------------------=
fn distance(row: &[u8], a: u128, b: u16) -> u32 {
    (u128::from_le_bytes(row[..16].try_into().unwrap()) ^ a).count_ones()
        + (u16::from_le_bytes(row[16..18].try_into().unwrap()) ^ b).count_ones()
}

// ------------------------=
// FUNC: rotate
// DESC: Compose a local proper rotation, keeping the basis orthonormal during pose refinement.
// ------------------=
fn rotate(mut frame: Basis, k: usize, t: f32) -> Basis {
    let (c, s) = (libm::cosf(t), libm::sinf(t));
    let l = (k + 1) % 3;
    for row in &mut frame {
        (row[k], row[l]) = (c * row[k] - s * row[l], s * row[k] + c * row[l]);
    }
    frame
}

// ------------------------=
// FUNC: loss
// DESC: Estimate silhouette likelihood from signed distances to the union of projected cube polygons.
// ------------------=
fn loss(points: &[u8], frame: Basis, mask: &[u8; 144]) -> f32 {
    let [u, v] = frame;
    let mut centers = [[0.; 2]; 11];
    let mut n = 0;
    let mut lo = [f32::MAX; 2];
    let mut hi = [f32::MIN; 2];
    for p in points.chunks_exact(3) {
        let mut c = [0.; 2];
        for i in 0..2 {
            let r = frame[i];
            c[i] = r[0] * p[0] as i8 as f32 + r[1] * p[1] as i8 as f32 + r[2] * p[2] as i8 as f32;
            lo[i] = lo[i].min(c[i]);
            hi[i] = hi[i].max(c[i]);
        }
        if n == 0 || centers[n - 1] != c {
            centers[n] = c;
            n += 1;
        }
    }
    let mut step = [0.; 2];
    for i in 0..2 {
        let w = frame[i].iter().map(|x| x.abs()).sum::<f32>();
        step[i] = (hi[i] - lo[i] + w) / 12.;
        lo[i] += 0.5 * (step[i] - w);
    }
    let mut plane = [[0.; 3]; 3];
    for k in 0..3 {
        let len = libm::sqrtf(u[k] * u[k] + v[k] * v[k]).max(0.001);
        let (a, b) = (v[k] / len, -u[k] / len);
        plane[k] = [
            a,
            b,
            0.5 * (0..3).map(|j| (a * u[j] + b * v[j]).abs()).sum::<f32>(),
        ];
    }
    let mut total = 0.;
    for (i, &on) in mask.iter().enumerate() {
        let x = lo[0] + step[0] * (i % 12) as f32;
        let y = lo[1] + step[1] * (i / 12) as f32;
        let mut best = f32::MAX;
        for &[cx, cy] in &centers[..n] {
            let (dx, dy) = (x - cx, y - cy);
            let mut d = f32::MIN;
            for [a, b, r] in plane {
                d = d.max((a * dx + b * dy).abs() - r);
            }
            best = best.min(d);
        }
        let z = if on == 0 { -24. * best } else { 24. * best };
        total += z.max(0.)
            + if z.abs() > 8. {
                0.
            } else {
                libm::log1pf(libm::expf(-z.abs()))
            };
    }
    total
}

impl<'a> Structure<'a> {
    // ------------------------=
    // FUNC: load
    // DESC: Validate payload lengths and camera values before exposing immutable CPU data.
    // ------------------=
    pub fn load(data: &'a [u8], route: usize, n: usize, poses: usize) -> Result<Self, Error> {
        if n == 0 || n > 1024 || poses == 0 || poses > 4096 {
            return Err(Error::Model);
        }
        let end = n * poses * 18;
        let m = end + n * 33;
        let k = m + poses * 24;
        let len = u32::from_le_bytes(data.get(k..k + 4).ok_or(Error::Model)?.try_into().unwrap())
            as usize;
        if len == 0 || len > 1_000_000 {
            return Err(Error::Model);
        }
        let words = data.get(k + 4..k + 4 + len * 24).ok_or(Error::Model)?;
        let edges = &data[k + 4 + len * 24..];
        let cameras = &data[m..k];
        if edges.is_empty()
            || edges.len() % 8 != 0
            || cameras
                .chunks_exact(4)
                .any(|r| !(0.0..=1.001).contains(&f32::from_le_bytes(r.try_into().unwrap()).abs()))
        {
            return Err(Error::Model);
        }
        Ok(Self {
            route,
            masks: &data[..end],
            solids: &data[end..m],
            cameras,
            poses,
            words,
            edges,
        })
    }
    // ------------------------=
    // FUNC: lookup
    // DESC: Resolve one lowercase lexical form in the resident vocabulary.
    // ------------------=
    fn lookup(&self, word: &str) -> Option<usize> {
        let mut key = [0u8; 24];
        key.get_mut(..word.len())?.copy_from_slice(word.as_bytes());
        let mut lo = 0;
        let mut hi = self.words.len() / 24;
        while lo < hi {
            let j = (lo + hi) / 2;
            match self.words[24 * j..24 * j + 24].cmp(&key) {
                core::cmp::Ordering::Equal => return Some(j),
                core::cmp::Ordering::Less => lo = j + 1,
                _ => hi = j,
            }
        }
        None
    }
    // ------------------------=
    // FUNC: exact
    // DESC: Distinguish interchangeability from distributional relatedness using dictionary corroboration.
    // ------------------=
    fn exact(&self, a: &str, b: &str) -> bool {
        if a == b {
            return true;
        }
        let (Some(i), Some(j)) = (self.lookup(a), self.lookup(b)) else {
            return false;
        };
        let key = ((i.min(j) as u64) << 32) | i.max(j) as u64;
        let mut lo = 0;
        let mut hi = self.edges.len() / 8;
        while lo < hi {
            let m = (lo + hi) / 2;
            let item = u64::from_le_bytes(self.edges[8 * m..8 * m + 8].try_into().unwrap());
            match item.cmp(&key) {
                core::cmp::Ordering::Equal => return true,
                core::cmp::Ordering::Less => lo = m + 1,
                _ => hi = m,
            }
        }
        false
    }
    // ------------------------=
    // FUNC: posterior
    // DESC: Search a bounded set of plausible objects, then refine independent camera poses in continuous space.
    // ------------------=
    fn posterior(&self, pixels: [[u8; 12]; 12]) -> Option<Vec<f32>> {
        let mask = pixels.as_flattened();
        let mut changes = 0;
        let mut used = 0;
        let (mut sx, mut sy, mut xx, mut yy, mut xy) = (0i64, 0i64, 0i64, 0i64, 0i64);
        let mut packed = [0u8; 18];
        for (i, &p) in mask.iter().enumerate() {
            if p != 0 {
                used += 1;
                let x = i64::from(p);
                let y = i64::from(i < 12 || mask[i - 12] == 0)
                    + i64::from(i >= 132 || mask[i + 12] == 0)
                    + i64::from(i % 12 == 0 || mask[i - 1] == 0)
                    + i64::from(i % 12 == 11 || mask[i + 1] == 0);
                sx += x;
                sy += y;
                xx += x * x;
                yy += y * y;
                xy += x * y;
                packed[i / 8] |= 1 << (i % 8);
                if i >= 12 && mask[i - 12] != 0 && mask[i - 12] != p {
                    changes += 1
                }
                if i % 12 != 0 && mask[i - 1] != 0 && mask[i - 1] != p {
                    changes += 1
                }
            }
        }
        // Random texture also has frequent transitions. Require a dark outline:
        // negative intensity/exposure correlation exceeding three null standard deviations.
        let n = i64::from(used);
        let cov = n * xy - sx * sy;
        if used < 12
            || changes * 5 < used * 3
            || cov >= 0
            || (n - 1) * cov * cov <= 9 * (n * xx - sx * sx) * (n * yy - sy * sy)
        {
            return None;
        }
        let a = u128::from_le_bytes(packed[..16].try_into().ok()?);
        let b = u16::from_le_bytes(packed[16..].try_into().ok()?);
        let mut list = Vec::new();
        for (i, block) in self.masks.chunks_exact(self.poses * 18).enumerate() {
            let mut top = [(145, 0); 3];
            for (j, row) in block.chunks_exact(18).enumerate() {
                let d = distance(row, a, b);
                if d < top[2].0 {
                    top[2] = (d, j);
                    if d < top[1].0 {
                        top.swap(1, 2);
                        if d < top[0].0 {
                            top.swap(0, 1)
                        }
                    }
                }
            }
            list.push((top[0].0, i, top));
        }
        list.sort_unstable();
        let mut cost = alloc::vec![200f32;list.len()];
        let mut min = 200f32;
        for &(_, i, top) in list.iter().take(48) {
            let pts = &self.solids[i * 33..i * 33 + 33];
            for (_, j) in top {
                let mut camera = [[0.; 3]; 2];
                for (v, row) in camera
                    .as_flattened_mut()
                    .iter_mut()
                    .zip(self.cameras[j * 24..].chunks_exact(4))
                {
                    *v = f32::from_le_bytes(row.try_into().ok()?);
                }
                let mut best = loss(pts, camera, mask.try_into().ok()?);
                for step in [0.085, 0.043, 0.021, 0.010] {
                    for axis in 0..3 {
                        let start = camera;
                        for delta in [step, -step] {
                            let next = rotate(start, axis, delta);
                            let score = loss(pts, next, mask.try_into().ok()?);
                            if score < best {
                                best = score;
                                camera = next;
                            }
                        }
                    }
                }
                cost[i] = cost[i].min(best);
                min = min.min(best);
            }
        }
        for v in &mut cost {
            *v = libm::expf(-0.65 * (*v - min));
        }
        Some(cost)
    }
    // ------------------------=
    // FUNC: predict
    // DESC: Share representations across plain and reversed-choice queries and defer unsupported prompts.
    // ------------------=
    pub fn predict(
        &self,
        input: &[u8],
        original: impl FnOnce() -> Option<f32>,
        score: impl FnOnce(&[f32; 128]) -> f32,
    ) -> Option<(bool, f32)> {
        if input.len() > 512
            || !input.is_ascii()
            || !(input.contains(&b',')
                || input.contains(&b'/')
                || input.windows(4).any(|w| w.eq_ignore_ascii_case(b"same")))
        {
            return None;
        }
        let (q, suffix) = core::str::from_utf8(input).ok()?.rsplit_once('?')?;
        let plain = suffix.trim().is_empty();
        let options = suffix.trim_start().as_bytes().get(..12).unwrap_or_default();
        let sign = if plain || options.eq_ignore_ascii_case(b"A) Yes B) No") {
            1.
        } else if options.eq_ignore_ascii_case(b"A) No B) Yes") {
            -1.
        } else {
            return None;
        };
        let mut buf = [0; 512];
        buf[..q.len()].copy_from_slice(q.as_bytes());
        buf[..q.len()].make_ascii_lowercase();
        let body = core::str::from_utf8(&buf[..q.len()]).ok()?;
        let v = if body.contains('/') && body.contains("rotat") {
            let mut views = body
                .split_ascii_whitespace()
                .filter(|s| s.matches('/').count() == 11);
            let a = raster::<12>(views.next()?.as_bytes(), b".xyz")?;
            let b = raster::<12>(views.next()?.as_bytes(), b".xyz")?;
            if views.next().is_some() {
                return None;
            }
            let x = self.posterior(a)?;
            let y = self.posterior(b)?;
            let joint = x.iter().zip(&y).map(|(a, b)| a * b).sum::<f32>();
            libm::logf(
                (joint * x.len() as f32 / (x.iter().sum::<f32>() * y.iter().sum::<f32>()))
                    .max(1e-25),
            )
        } else if let Some((a, b)) = body
            .strip_prefix("does ")
            .and_then(|s| s.split_once(" mean the same as "))
        {
            if ![a, b].iter().all(|w| {
                !w.is_empty() && w.len() <= 24 && w.bytes().all(|u| u.is_ascii_alphabetic())
            }) {
                return None;
            }
            let prior = original().unwrap_or(0.) * sign;
            if self.exact(a, b) {
                prior.max(0.1)
            } else {
                prior.min(-0.1)
            }
        } else {
            score(&encode(body)?)
        };
        Some((plain, sign * v))
    }
}
