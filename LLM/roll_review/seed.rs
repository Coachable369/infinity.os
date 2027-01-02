// ------------------------=
// FUNC: leading_seeds
// DESC: Use the current sixth loss as an upper bound. Recompute all seeds on a tie to preserve sort order.
// ------------------=
fn leading_seeds(pts: &[u8], mask: &[u8; 144], cameras: &[u8]) -> Vec<(f32, Basis)> {
    let mut best = Vec::with_capacity(7);
    let mut tied = false;
    let unpack = |row: &[u8]| {
        let mut cam = [[0.; 3]; 2];
        for (d, b) in cam.as_flattened_mut().iter_mut().zip(row.chunks_exact(4)) {
            *d = f32::from_le_bytes(b.try_into().unwrap());
        }
        cam
    };
    for row in cameras.chunks_exact(24) {
        let cam = unpack(row);
        let limit = if best.len() < 6 {
            f32::INFINITY
        } else {
            let (score, _) = best[5];
            score
        };
        let loss = bounded::fit(pts, cam, mask, 0.06, limit);
        if loss > limit {
            continue;
        }
        let pos = best.partition_point(|&(v, _)| v < loss);
        tied |= best.get(pos).is_some_and(|&(v, _)| v == loss);
        best.insert(pos, (loss, cam));
        best.truncate(6);
    }
    if tied {
        best = cameras
            .chunks_exact(24)
            .map(|row| {
                let cam = unpack(row);
                (crate::perspective::fit(pts, cam, mask, 0.06), cam)
            })
            .collect();
        best.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    }
    best
}
