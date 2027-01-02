use std::collections::HashMap;
type View = [u8; 144];

#[derive(Default)]
pub(crate) struct Cache {
    fits: HashMap<View, Option<Vec<f32>>>,
    refinements: HashMap<(View, usize), f32>,
}

// ------------------------=
// FUNC: turn
// DESC: Rotate a square by a quarter turn while retaining handedness and all shade samples.
// ------------------=
fn turn(a: View) -> View {
    core::array::from_fn(|i| a[(i % 12) * 12 + 11 - i / 12])
}

// ------------------------=
// FUNC: best
// DESC: Preserve original camera ranking including tie order.
// ------------------=
fn best(cost: &[f32]) -> [usize; 3] {
    let mut indices = (0..cost.len()).collect::<Vec<_>>();
    indices.sort_unstable_by(|&i, &j| cost[i].total_cmp(&cost[j]).then(i.cmp(&j)));
    [indices[0], indices[1], indices[2]]
}

impl Structure<'_> {
    // ------------------------=
    // FUNC: prepare
    // DESC: Schedule two bounded independent view queues, sharing no mutable state across threads.
    // ------------------=
    pub(crate) fn prepare(&self, c: &mut Cache, pairs: &[[u8; 288]]) {
        c.fits.clear();
        let mut work = Vec::new();
        for pair in pairs {
            for image in pair.chunks_exact(144) {
                let view: View = image.try_into().unwrap();
                if c.fits.insert(view, None).is_none() {
                    work.push(view);
                }
            }
        }
        let compute = |lane| {
            work.iter()
                .skip(lane)
                .step_by(2)
                .map(|&a| (a, self.fit_view(a)))
                .collect::<Vec<_>>()
        };
        let (a, b) = paired(true, || compute(0), || compute(1));
        c.fits.extend(a);
        c.fits.extend(b);
    }

    // ------------------------=
    // FUNC: fit_view
    // DESC: Use the sealed reconstruction with its existing shade and exposure validation.
    // ------------------=
    fn fit_view(&self, a: View) -> Option<Vec<f32>> {
        self.posterior(core::array::from_fn(|i| {
            core::array::from_fn(|j| a[12 * i + j])
        }))
    }

    // ------------------------=
    // FUNC: overlap
    // DESC: Compute joint evidence with pair-independent image fits and bounded per-batch reuse.
    // ------------------=
    fn overlap(&self, c: &mut Cache, a: View, b: View) -> Option<f32> {
        if c.fits.len() >= 128 {
            c.fits.clear();
        }
        if c.refinements.len() >= 1024 {
            c.refinements.clear();
        }
        if !c.fits.contains_key(&a) && !c.fits.contains_key(&b) && a != b {
            let (x, y) = paired(true, || self.fit_view(a), || self.fit_view(b));
            c.fits.insert(a, x);
            c.fits.insert(b, y);
        }
        let mut x = c
            .fits
            .entry(a)
            .or_insert_with(|| self.fit_view(a))
            .clone()?;
        let mut y = c
            .fits
            .entry(b)
            .or_insert_with(|| self.fit_view(b))
            .clone()?;
        let (first, second) = (best(&x), best(&y));
        if first[0] != second[0] {
            let refine = |view: View, other: [usize; 3]| {
                other.map(|i| {
                    c.refinements
                        .get(&(view, i))
                        .copied()
                        .unwrap_or_else(|| self.refit(i, &view))
                })
            };
            let (left, right) = paired(true, || refine(a, second), || refine(b, first));
            for (view, cost, other, values) in
                [(a, &mut x, second, left), (b, &mut y, first, right)]
            {
                for (i, v) in other.into_iter().zip(values) {
                    c.refinements.insert((view, i), v);
                    cost[i] = cost[i].min(v);
                }
            }
        }
        self.normalize(&mut x);
        self.normalize(&mut y);
        let mut overlap = x.iter().zip(&y).map(|(a, b)| a * b).sum::<f32>();
        let plausible = |mass: &[f32]| {
            mass.iter()
                .enumerate()
                .filter(|(_, p)| **p > 0.025)
                .map(|(i, &p)| (p, crate::perspective::skeleton(self.points(i))))
                .collect::<Vec<_>>()
        };
        let right = plausible(&y);
        for (p, (n, key)) in plausible(&x) {
            for (q, (m, other)) in &right {
                if n.abs_diff(*m) == 1 && key == *other {
                    overlap += p * q / 3.;
                }
            }
        }
        let total = x.iter().sum::<f32>() * y.iter().sum::<f32>();
        Some(libm::logf((6. * overlap / total).max(1e-25)))
    }

    // ------------------------=
    // FUNC: review
    // DESC: Require majority overlap under both an opposite and a perpendicular orientation to rescue a weak mismatch.
    // ------------------=
    pub(crate) fn review(&self, c: &mut Cache, a: View, b: View) -> [f32; 5] {
        let Some(base) = self.overlap(c, a, b) else {
            return [0.; 5];
        };
        let mut result = [1., base, base, 0., 0.];
        if base >= 0. || base <= -libm::logf(6.) {
            return result;
        }
        let (x, y) = (turn(turn(a)), turn(turn(b)));
        let majority = libm::logf(3.);
        let Some(opposite) = self.overlap(c, x, y) else {
            return result;
        };
        result[0] = 2.;
        result[3] = opposite;
        if opposite <= majority {
            return result;
        }
        let (Some(left), Some(right)) = (
            self.overlap(c, turn(a), turn(b)),
            self.overlap(c, turn(x), turn(y)),
        ) else {
            return result;
        };
        result[0] = 4.;
        result[4] = left.max(right);
        if result[4] > majority {
            result[2] = opposite.min(result[4]);
        }
        result
    }
}
