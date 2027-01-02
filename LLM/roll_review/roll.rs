// The executable uses the original loader and frame protocol. Only the in-memory
// image comparison changes. No model assets are appended or rewritten.
pub(crate) mod adapter {
    use super::{turn, View};
    use std::collections::HashMap;
    use std::ops::{Deref, DerefMut};

    pub(crate) struct Structure<'a>(super::Structure<'a>);
    impl<'a> Deref for Structure<'a> {
        type Target = super::Structure<'a>;
        // ------------------------=
        // FUNC: deref
        // DESC: Share the immutable decoder configuration.
        // ------------------=
        fn deref(&self) -> &Self::Target {
            &self.0
        }
    }
    impl DerefMut for Structure<'_> {
        // ------------------------=
        // FUNC: deref_mut
        // DESC: Allow the original loader to initialize its geometry and walk settings.
        // ------------------=
        fn deref_mut(&mut self) -> &mut Self::Target {
            &mut self.0
        }
    }

    struct Fit {
        identity: usize,
        votes: usize,
        mass: Vec<f64>,
    }

    #[derive(Default)]
    pub(crate) struct Cache {
        base: super::Cache,
        pooled: HashMap<View, Fit>,
        eligible: std::collections::HashSet<(View, View)>,
    }

    // ------------------------=
    // FUNC: rolls
    // DESC: Enumerate the four proper in-plane rotations without resampling or reflection.
    // ------------------=
    fn rolls(a: View) -> [View; 4] {
        let b = turn(a);
        let c = turn(b);
        [a, b, c, turn(c)]
    }

    // ------------------------=
    // FUNC: pool
    // DESC: Minimize each shape's residual over camera roll before computing relative evidence.
    // ------------------=
    fn pool(cache: &super::Cache, image: View) -> Option<Fit> {
        let mut winners = Vec::with_capacity(4);
        let mut costs = Vec::<f32>::new();
        for r in rolls(image) {
            let Some(f) = cache.fits.get(&r)?.as_ref() else {
                continue;
            };
            winners.push(f.iter().enumerate().min_by(|a, b| a.1.total_cmp(b.1))?.0);
            if costs.is_empty() {
                costs = f.clone();
            } else {
                for (x, y) in costs.iter_mut().zip(f) {
                    *x = x.min(*y);
                }
            }
        }
        let (identity, &low) = costs.iter().enumerate().min_by(|a, b| a.1.total_cmp(b.1))?;
        let precision = 0.65 / (1. + (low as f64 + 5.).max(0.) / 6.);
        let mut mass: Vec<_> = costs
            .iter()
            .map(|&x| (-(x as f64 - low as f64) * precision).exp())
            .collect();
        let sum = mass.iter().sum::<f64>();
        for x in &mut mass {
            *x /= sum;
        }
        Some(Fit {
            identity,
            votes: winners.iter().filter(|&&i| i == identity).count(),
            mass,
        })
    }

    impl<'a> Structure<'a> {
        // ------------------------=
        // FUNC: load
        // DESC: Delegate all model parsing and dimension checks to the checkpoint decoder.
        // ------------------=
        pub(crate) fn load(
            data: &'a [u8],
            route: usize,
            n: usize,
            poses: usize,
        ) -> Result<Self, crate::ariaes::Error> {
            super::Structure::load(data, route, n, poses).map(Self)
        }

        // ------------------------=
        // FUNC: fit_batch
        // DESC: Schedule only uncached images and bound concurrent CPU tasks.
        // ------------------=
        fn fit_batch(&self, c: &mut Cache, images: impl Iterator<Item = View>) {
            let mut jobs = Vec::new();
            for image in images {
                if let std::collections::hash_map::Entry::Vacant(slot) = c.base.fits.entry(image) {
                    slot.insert(None);
                    jobs.push(image);
                }
            }
            let next = std::sync::atomic::AtomicUsize::new(0);
            std::thread::scope(|s| {
                let handles: Vec<_> = (0..jobs.len().min(8))
                    .map(|_| {
                        s.spawn(|| {
                            let mut results = Vec::new();
                            while let Some(&image) =
                                jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                            {
                                results.push((image, self.0.fit_view(image)));
                            }
                            results
                        })
                    })
                    .collect();
                for h in handles {
                    c.base.fits.extend(h.join().unwrap());
                }
            });
        }

        // ------------------------=
        // FUNC: prepare
        // DESC: Reserve additional poses for pairs where exactly one fit lacks net shading support.
        // ------------------=
        pub(crate) fn prepare(&self, c: &mut Cache, pairs: &[[u8; 288]]) {
            *c = Cache::default();
            self.fit_batch(
                c,
                pairs
                    .iter()
                    .flat_map(|p| p.as_chunks::<144>().0.iter().copied()),
            );
            let mut views = Vec::new();
            let supported = |v: &View| {
                c.base
                    .fits
                    .get(v)?
                    .as_ref()
                    .map(|f| f.iter().any(|&x| x <= 0.))
            };
            for pair in pairs {
                let a: View = pair[..144].try_into().unwrap();
                let b: View = pair[144..].try_into().unwrap();
                if matches!((supported(&a),supported(&b)),(Some(x),Some(y)) if x!=y) {
                    c.eligible.insert((a, b));
                    for view in [a, b] {
                        if !views.contains(&view) {
                            views.push(view);
                        }
                    }
                }
            }
            self.fit_batch(c, views.iter().copied().flat_map(rolls));
            for &image in &views {
                if let Some(fit) = pool(&c.base, image) {
                    c.pooled.insert(image, fit);
                }
            }
            if c.base.fits.len() >= 128 {
                c.base
                    .fits
                    .retain(|k, _| pairs.iter().any(|p| p.as_chunks::<144>().0.contains(k)));
            }
        }

        // ------------------------=
        // FUNC: review
        // DESC: Correct only well-supported disagreements. Require repeated evidence to overturn matches.
        // ------------------=
        pub(crate) fn review(&self, c: &mut Cache, a: View, b: View) -> [f32; 5] {
            let baseline = self.0.review(&mut c.base, a, b)[2];
            let mut row = [0., baseline, baseline, 0., 0.];
            if !c.eligible.contains(&(a, b)) {
                return row;
            }
            let (Some(x), Some(y)) = (c.pooled.get(&a), c.pooled.get(&b)) else {
                return row;
            };
            if baseline == 0. {
                return row;
            }
            let overlap = x.mass.iter().zip(&y.mass).map(|(a, b)| a * b).sum::<f64>();
            let support = x.mass[x.identity].min(y.mass[y.identity]);
            let repeated = x.votes.min(y.votes);
            row[0] = 4.;
            row[3] = overlap as f32;
            row[4] = repeated as f32;
            if (baseline < 0. && x.identity == y.identity && overlap > 6. / 7.)
                || (baseline > 0.
                    && x.identity != y.identity
                    && repeated >= 2
                    && support > 6. / 7.
                    && overlap < 1. / 36.)
            {
                row[2] = (6. * overlap).max(1e-25).ln() as f32;
            }
            row
        }
    }
}
