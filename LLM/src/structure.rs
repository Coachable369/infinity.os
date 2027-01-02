//! Shared relation features, lexical support and inverse rendering for CPU checkpoints.
use crate::ariaes::Error;
use crate::vision::raster;
use alloc::vec::Vec;
type Basis = [[f32; 3]; 2];

// ------------------------=
// FUNC: paired
// DESC: Run two independent tasks with at most one extra host worker, retaining a freestanding serial path.
// ------------------=
fn paired<T: Send, U>(parallel: bool, a: impl Fn() -> T + Sync, b: impl FnOnce() -> U) -> (T, U) {
    #[cfg(feature = "parallel-views")]
    if parallel {
        extern crate std;
        return std::thread::scope(|scope| {
            match std::thread::Builder::new().spawn_scoped(scope, &a) {
                Ok(worker) => {
                    let y = b();
                    (worker.join().unwrap_or_else(|_| a()), y)
                }
                Err(_) => (a(), b()),
            }
        });
    }
    let _ = parallel;
    (a(), b())
}

pub(crate) struct Structure<'a> {
    pub dependencies: bool,
    pub joint: bool,
    pub route: usize,
    pub walk: Option<usize>,
    branches: &'a [u8],
    extra: &'a [u8],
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
            dependencies: false,
            joint: false,
            route,
            walk: None,
            branches: &[],
            extra: &[],
            masks: &data[..end],
            solids: &data[end..m],
            cameras,
            poses,
            words,
            edges,
        })
    }
    // ------------------------=
    // FUNC: extend
    // DESC: Require a complete pose table and one padded point array per branched hypothesis.
    // ------------------=
    pub fn extend(&mut self, data: &'a [u8]) -> Result<(), Error> {
        let size = self.poses * 18 + 48;
        let count = data.len() / size;
        if !(1..=1024).contains(&count) || count * size != data.len() {
            return Err(Error::Model);
        }
        (self.extra, self.branches) = data.split_at(count * self.poses * 18);
        if self.branches.iter().any(|&v| (v as i8).unsigned_abs() > 16) {
            return Err(Error::Model);
        }
        Ok(())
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
        let mask: &[u8; 144] = pixels.as_flattened().try_into().ok()?;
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
        let detailed = self.walk.is_some();
        let mut list = Vec::new();
        for (i, block) in self
            .masks
            .chunks_exact(self.poses * 18)
            .chain(self.extra.chunks_exact(self.poses * 18))
            .enumerate()
        {
            let mut top = [(145, 0); 8];
            let last = if detailed { 7 } else { 2 };
            for (j, row) in block.chunks_exact(18).enumerate() {
                let d = distance(row, a, b);
                if d < top[last].0 {
                    top[last] = (d, j);
                    for k in (1..=last).rev() {
                        if d >= top[k - 1].0 {
                            break;
                        }
                        top.swap(k, k - 1);
                    }
                }
            }
            let prior = if self.walk.is_some() {
                crate::perspective::complexity(self.points(i))
            } else {
                0.
            };
            list.push((top[0].0 * 4 + (4. * prior) as u32, i, top));
        }
        list.sort_unstable();
        let mut cost = alloc::vec![200f32;list.len()];
        let mut min = 200f32;
        let mut hypotheses = Vec::new();
        for (rank, &(_, i, top)) in list.iter().take(48).enumerate() {
            let pts = self.points(i);
            let seeds = if detailed && rank < 12 { 8 } else { 3 };
            for &(_, j) in &top[..seeds.min(self.poses)] {
                let mut camera = [[0.; 3]; 2];
                for (v, row) in camera
                    .as_flattened_mut()
                    .iter_mut()
                    .zip(self.cameras[j * 24..].chunks_exact(4))
                {
                    *v = f32::from_le_bytes(row.try_into().ok()?);
                }
                let measure = |c, f| {
                    if self.walk.is_some() {
                        crate::perspective::fit(pts, c, mask, f)
                    } else {
                        loss(pts, c, mask)
                    }
                };
                let mut focal = 0.055;
                let mut best = measure(camera, focal);
                for step in [0.085, 0.043, 0.021, 0.010] {
                    for axis in 0..3 {
                        let start = camera;
                        for delta in [step, -step] {
                            let next = rotate(start, axis, delta);
                            let score = measure(next, focal);
                            if score < best {
                                best = score;
                                camera = next;
                            }
                        }
                    }
                    if self.walk.is_some() {
                        let start = focal;
                        for f in [start + step * 0.4, start - step * 0.4] {
                            if !(0.01..=0.105).contains(&f) {
                                continue;
                            }
                            let score = measure(camera, f);
                            if score < best {
                                best = score;
                                focal = f
                            }
                        }
                    }
                }
                if self.walk.is_some() {
                    hypotheses.push((
                        best + crate::perspective::complexity(pts) / 0.65,
                        i,
                        camera,
                        focal,
                    ));
                    continue;
                }
                cost[i] = cost[i].min(best);
                min = min.min(best);
            }
        }
        // Use the more expensive subpixel renderer only for promising fits. Revisit pose and
        // zoom jointly so a slightly better silhouette cannot hide a mismatched front surface.
        hypotheses.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let mut refined = 0;
        let mut counts = alloc::vec![0;list.len()];
        for &(base, i, mut camera, mut f) in &hypotheses {
            if counts[i] >= 2 {
                continue;
            }
            counts[i] += 1;
            if refined >= 24 {
                break;
            }
            refined += 1;
            let pts = self.points(i);
            let prior = crate::perspective::complexity(pts) / 0.65;
            let measure = |c, d| {
                crate::perspective::fit(pts, c, mask, d)
                    + crate::perspective::shade(pts, c, mask, d)
                    + prior
            };
            let mut best = base + crate::perspective::shade(pts, camera, mask, f);
            for step in [0.036, 0.018] {
                for axis in 0..4 {
                    let (origin, zoom) = (camera, f);
                    for delta in [step, -step] {
                        let (c, d) = if axis == 3 {
                            (origin, (zoom + delta * 0.5).clamp(0.01, 0.105))
                        } else {
                            (rotate(origin, axis, delta), zoom)
                        };
                        let score = measure(c, d);
                        if score < best {
                            best = score;
                            camera = c;
                            f = d
                        }
                    }
                }
            }
            cost[i] = cost[i].min(best);
            min = min.min(best);
        }
        if detailed && min > -5. {
            // Ambiguous projections often have several local minima in orientation.
            // Re-seed distinct camera regions for the leading shape families.
            let mut seen = alloc::vec![false;list.len()];
            let mut remaining = 12;
            for &(_, i, _, _) in &hypotheses {
                if seen[i] {
                    continue;
                }
                seen[i] = true;
                cost[i] = cost[i].min(self.refit(i, mask));
                min = min.min(cost[i]);
                remaining -= 1;
                if remaining == 0 {
                    break;
                }
            }
        }
        Some(cost)
    }

    // ------------------------=
    // FUNC: refit
    // DESC: Search a single shape from independent camera seeds, including proposals from another view.
    // ------------------=
    fn refit(&self, i: usize, mask: &[u8; 144]) -> f32 {
        let mut result = 200f32;
        let pts = self.points(i);
        let prior = crate::perspective::complexity(pts) / 0.65;
        let mut starts = Vec::with_capacity(self.poses);
        for row in self.cameras.chunks_exact(24) {
            let mut cam = [[0.; 3]; 2];
            for (d, b) in cam.as_flattened_mut().iter_mut().zip(row.chunks_exact(4)) {
                *d = f32::from_le_bytes(b.try_into().unwrap())
            }
            let loss = crate::perspective::fit(pts, cam, mask, 0.06);
            starts.push((loss, cam));
        }
        starts.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        for &(_, mut cam) in starts.iter().take(6) {
            let mut f = 0.06f32;
            let mut best = crate::perspective::fit(pts, cam, mask, f);
            for step in [0.14, 0.08, 0.04, 0.02, 0.01] {
                for axis in 0..4 {
                    let (start, z) = (cam, f);
                    for delta in [step, -step] {
                        let (next, d) = if axis == 3 {
                            (start, (z + delta * 0.4).clamp(0.01, 0.105))
                        } else {
                            (rotate(start, axis, delta), z)
                        };
                        let score = crate::perspective::fit(pts, next, mask, d);
                        if score < best {
                            best = score;
                            cam = next;
                            f = d
                        }
                    }
                }
            }
            best += prior + crate::perspective::shade(pts, cam, mask, f);
            if self.joint && best < result + 2. {
                for step in [0.024, 0.012] {
                    for axis in 0..4 {
                        let (start, z) = (cam, f);
                        for delta in [step, -step] {
                            let (next, d) = if axis == 3 {
                                (start, (z + delta * 0.4).clamp(0.01, 0.105))
                            } else {
                                (rotate(start, axis, delta), z)
                            };
                            let score = prior
                                + crate::perspective::fit(pts, next, mask, d)
                                + crate::perspective::shade(pts, next, mask, d);
                            if score < best {
                                best = score;
                                cam = next;
                                f = d;
                            }
                        }
                    }
                }
            }
            result = result.min(best);
        }
        result
    }

    // ------------------------=
    // FUNC: normalize
    // DESC: Convert the complete cost vector to relative likelihoods after any cross-view refinements.
    // ------------------=
    fn normalize(&self, cost: &mut [f32]) {
        let detailed = self.walk.is_some();
        let min = cost.iter().copied().fold(200f32, f32::min);
        // Weak fits leave more pose uncertainty. Flatten the likelihood continuously when residuals rise.
        let precision = if detailed {
            0.65 / (1. + (min + 5.).max(0.) / 6.)
        } else {
            0.65
        };
        for v in cost {
            *v = libm::expf(-precision * (*v - min));
        }
    }
    // ------------------------=
    // FUNC: points
    // DESC: Resolve a hypothesis from the contiguous rod and branched model spaces.
    // ------------------=
    fn points(&self, i: usize) -> &[u8] {
        let offset = i * 33;
        if offset < self.solids.len() {
            &self.solids[offset..offset + 33]
        } else {
            let j = (i - self.solids.len() / 33) * 48;
            &self.branches[j..j + 48]
        }
    }
    // ------------------------=
    // FUNC: predict
    // DESC: Share representations across plain and reversed-choice queries and defer unsupported prompts.
    // ------------------=
    pub fn predict(
        &self,
        input: &[u8],
        original: impl FnOnce() -> Option<f32>,
        score: impl Fn(usize, &[f32; 128]) -> f32,
    ) -> Option<(bool, f32)> {
        if input.len() > 512
            || !input.is_ascii()
            || !(input.contains(&b',')
                || input.contains(&b'>')
                || input.contains(&b'/')
                || (self.dependencies
                    && input
                        .windows(8)
                        .any(|w| w.eq_ignore_ascii_case(b". rules:")))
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
            let (first, second) = paired(self.joint, || self.posterior(a), || self.posterior(b));
            let (mut x, mut y) = (first?, second?);
            if self.joint {
                // A single view may obscure an entire limb. Exchange the strongest
                // proposals simultaneously so input order cannot affect selection.
                let winners = |cost: &[f32]| {
                    let mut index = (0..cost.len()).collect::<Vec<_>>();
                    index.sort_unstable_by(|&i, &j| cost[i].total_cmp(&cost[j]).then(i.cmp(&j)));
                    index.truncate(3);
                    index
                };
                let first = winners(&x);
                let second = winners(&y);
                if first.first() != second.first() {
                    let refine = |cost: &mut [f32], mask: &[u8; 144], other: &[usize]| {
                        for &i in other {
                            cost[i] = cost[i].min(self.refit(i, mask));
                        }
                    };
                    let left = a.as_flattened().try_into().ok()?;
                    let right = b.as_flattened().try_into().ok()?;
                    let (r, ()) = paired(
                        true,
                        || {
                            let mut result = x.clone();
                            refine(&mut result, left, &second);
                            result
                        },
                        || refine(&mut y, right, &first),
                    );
                    x = r;
                }
            }
            self.normalize(&mut x);
            self.normalize(&mut y);
            // A competing reconstruction is a close variant of the most likely object.
            // Compare pooled evidence with the number of local edits (3 axes, 2 signs).
            if self.walk.is_some() {
                let mut overlap = x.iter().zip(&y).map(|(a, b)| a * b).sum::<f32>();
                // Marginalize one-cube length errors without identifying reflections.
                let plausible = |mass: &[f32]| {
                    mass.iter()
                        .enumerate()
                        .filter(|(_, v)| **v > 0.025)
                        .map(|(i, &v)| (v, crate::perspective::skeleton(self.points(i))))
                        .collect::<Vec<_>>()
                };
                let left = plausible(&x);
                let right = plausible(&y);
                for (p, (n, key)) in left {
                    for (q, (m, other)) in &right {
                        if n.abs_diff(*m) == 1 && key == *other {
                            overlap += p * q / 3.;
                        }
                    }
                }
                let effective = if self.joint {
                    x.iter().sum::<f32>() * y.iter().sum::<f32>()
                } else {
                    libm::sqrtf(
                        x.iter().map(|a| a * a).sum::<f32>() * y.iter().map(|a| a * a).sum::<f32>(),
                    )
                };
                return Some((
                    plain,
                    sign * libm::logf((6. * overlap / effective).max(1e-25)),
                ));
            }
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
        } else if self.dependencies && body.contains(". rules: ") {
            let route = self.walk?;
            crate::walk::dependency(body, |x| score(route, x))?
        } else if body.contains('>') {
            let route = self.walk?;
            crate::walk::infer(body, |x| score(route, x))?
        } else {
            score(self.route, &encode(body)?)
        };
        Some((plain, sign * v))
    }
}
