//! Local pinhole projection for low-resolution outlined solids.
type Basis = [[f32; 3]; 2];

// ------------------------=
// FUNC: fit
// DESC: Scale each cube by camera depth, then test its six silhouette support planes in raster space.
// ------------------=
pub(crate) fn fit(points: &[u8], frame: Basis, mask: &[u8; 144], f: f32) -> f32 {
    let [u, v] = frame;
    let w = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let mut center = [0.; 3];
    let mut count = 1;
    while count < points.len() / 3
        && points[count * 3..count * 3 + 3] != points[count * 3 - 3..count * 3]
    {
        count += 1;
    }
    for p in points[..3 * count].chunks_exact(3) {
        for i in 0..3 {
            center[i] += p[i] as i8 as f32 / count as f32
        }
    }
    let mut lo = [f32::MAX; 2];
    let mut hi = [f32::MIN; 2];
    let mut boxes = [[[0.; 3]; 3]; 16];
    let mut xy = [[0.; 2]; 16];
    for ((planes, pos), p) in boxes
        .iter_mut()
        .zip(&mut xy)
        .zip(points[..3 * count].chunks_exact(3))
    {
        let d = [
            p[0] as i8 as f32 - center[0],
            p[1] as i8 as f32 - center[1],
            p[2] as i8 as f32 - center[2],
        ];
        let dot = |r: [f32; 3]| r[0] * d[0] + r[1] * d[1] + r[2] * d[2];
        let inv = 1. / (1. + f * dot(w));
        let (x, y) = (dot(u) * inv, dot(v) * inv);
        let mut basis = frame;
        let rim = 0.032;
        for i in 0..2 {
            let pos = [x, y][i];
            for j in 0..3 {
                basis[i][j] = (frame[i][j] - f * pos * w[j]) * inv;
            }
            let half = basis[i].iter().map(|a| a.abs()).sum::<f32>() * 0.5 + rim;
            lo[i] = lo[i].min(pos - half);
            hi[i] = hi[i].max(pos + half);
        }
        for k in 0..3 {
            let (a, b) = (basis[1][k], -basis[0][k]);
            let norm = libm::sqrtf(a * a + b * b).max(0.0001);
            let (a, b) = (a / norm, b / norm);
            let width = 0.5
                * (0..3)
                    .map(|i| (a * basis[0][i] + b * basis[1][i]).abs())
                    .sum::<f32>()
                + rim;
            planes[k] = [a, b, width];
        }
        *pos = [x, y];
    }
    let step = [(hi[0] - lo[0]) / 12., (hi[1] - lo[1]) / 12.];
    // Rasterize across adjacent pixels so LLVM can vectorize the same code on both CPUs.
    // Preserve the scalar reduction order for camera selection.
    let xs: [f32; 12] = core::array::from_fn(|i| lo[0] + step[0] * (i as f32 + 0.5));
    let mut distances = [[f32::MAX; 12]; 12];
    for (planes, [cx, cy]) in boxes[..count].iter().zip(xy) {
        let [[a, b, r], [c, d, s], [e, g, t]] = *planes;
        let dx = xs.map(|x| x - cx);
        for (j, row) in distances.iter_mut().enumerate() {
            let dy = lo[1] + step[1] * (j as f32 + 0.5) - cy;
            for i in 0..12 {
                let u = (a * dx[i] + b * dy).abs() - r;
                let v = (c * dx[i] + d * dy).abs() - s;
                let w = (e * dx[i] + g * dy).abs() - t;
                row[i] = row[i].min(u.max(v).max(w));
            }
        }
    }
    let mut total = 0.;
    for (&best, &on) in distances.as_flattened().iter().zip(mask) {
        let z = if on == 0 { -28. * best } else { 28. * best };
        total += z.max(0.)
            + if z.abs() > 8. {
                0.
            } else {
                libm::log1pf(libm::expf(-z.abs()))
            };
    }
    total
}

// ------------------------=
// FUNC: shade
// DESC: Trace the front surface; reward bright head-on faces and dark projected grid seams.
// ------------------=
pub(crate) fn shade(points: &[u8], frame: Basis, mask: &[u8; 144], f: f32) -> f32 {
    let [u, v] = frame;
    let w = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let mut cubes = [[0.; 3]; 16];
    let mut count = 1;
    while count < points.len() / 3
        && points[count * 3..count * 3 + 3] != points[count * 3 - 3..count * 3]
    {
        count += 1;
    }
    let mut center = [0.; 3];
    for p in points[..3 * count].chunks_exact(3) {
        for i in 0..3 {
            center[i] += p[i] as i8 as f32 / count as f32
        }
    }
    let mut lo = [f32::MAX; 2];
    let mut hi = [f32::MIN; 2];
    let mut bounds = [([f32::MAX; 2], [f32::MIN; 2]); 16];
    let mut bounded = true;
    for ((c, (low, high)), p) in cubes
        .iter_mut()
        .zip(&mut bounds)
        .zip(points[..3 * count].chunks_exact(3))
    {
        for i in 0..3 {
            c[i] = p[i] as i8 as f32 - center[i];
        }
        for corner in 0..8 {
            let mut a = *c;
            for k in 0..3 {
                a[k] += if corner & (1 << k) == 0 { -0.5 } else { 0.5 }
            }
            let dot = |r: [f32; 3]| r[0] * a[0] + r[1] * a[1] + r[2] * a[2];
            let distance = 1. + f * dot(w);
            bounded &= distance > 0.01;
            for k in 0..2 {
                let x = dot(frame[k]) / distance;
                low[k] = low[k].min(x - 0.032);
                high[k] = high[k].max(x + 0.032);
                lo[k] = lo[k].min(x - 0.032);
                hi[k] = hi[k].max(x + 0.032);
            }
        }
    }
    let mut sx = 0.;
    let mut xx = 0.;
    let mut sy = 0.;
    let mut yy = 0.;
    let mut xy = 0.;
    let mut total = 0.;
    let mut n = 0.;
    let dx = (hi[0] - lo[0]) / 12.;
    let dy = (hi[1] - lo[1]) / 12.;
    // Positive-depth perspective preserves convexity. Conservatively tile the projected
    // bounding rectangles. Fall back to exhaustive intersections across the near plane.
    let mut tiles = [[0u16; 12]; 12];
    for (k, (low, high)) in bounds[..count].iter().enumerate() {
        for (j, row) in tiles.iter_mut().enumerate() {
            if bounded
                && (lo[1] + dy * ((j + 1) as f32) < low[1] || lo[1] + dy * j as f32 > high[1])
            {
                continue;
            }
            for (i, tile) in row.iter_mut().enumerate() {
                if !bounded
                    || (lo[0] + dx * (i + 1) as f32 >= low[0] && lo[0] + dx * (i as f32) <= high[0])
                {
                    *tile |= 1 << k;
                }
            }
        }
    }
    for (i, &level) in mask.iter().enumerate() {
        let candidates = tiles.as_flattened()[i];
        if candidates == 0 && level == 0 {
            continue;
        }
        let mut coverage = 0f32;
        let mut intensity = 0.;
        for tx in [0.166667, 0.5, 0.833333] {
            for ty in [0.166667, 0.5, 0.833333] {
                let x = lo[0] + dx * ((i % 12) as f32 + tx);
                let y = lo[1] + dy * ((i / 12) as f32 + ty);
                let mut origin = [0.; 3];
                let mut ray = [0.; 3];
                let mut inv = [0.; 3];
                for j in 0..3 {
                    origin[j] = x * u[j] + y * v[j];
                    ray[j] = w[j] + f * origin[j];
                    inv[j] = 1. / if ray[j].abs() < 1e-6 { 1e-6 } else { ray[j] };
                }
                let mut depth = f32::MAX;
                let mut hit = None;
                let mut pending = candidates;
                while pending != 0 {
                    let c = &cubes[pending.trailing_zeros() as usize];
                    pending &= pending - 1;
                    let mut near = f32::MIN;
                    let mut far = f32::MAX;
                    let mut face = 0;
                    for j in 0..3 {
                        let t = (c[j] - origin[j]) * inv[j];
                        let d = 0.5 * inv[j].abs();
                        if t - d > near {
                            near = t - d;
                            face = j
                        }
                        far = far.min(t + d);
                    }
                    if near > far || near >= depth {
                        continue;
                    }
                    depth = near;
                    hit = Some((c, face));
                }
                // Only the closest visible face contributes intensity. Empty target
                // pixels only need coverage and never consume the seam shading.
                if let Some((c, face)) = hit {
                    coverage += 1.;
                    if level == 0 {
                        continue;
                    }
                    let mut edge = 1f32;
                    for j in 0..3 {
                        if j != face {
                            let d = 0.5 - (origin[j] + ray[j] * depth - c[j]).abs();
                            let ratio = ray[j] * inv[face];
                            let norm = libm::sqrtf(1. + ratio * ratio);
                            edge = edge.min(d / norm);
                        }
                    }
                    intensity +=
                        (0.5 + 0.5 * w[face].abs()) * (edge / (0.08 * dx.min(dy) + 0.01)).min(1.);
                }
            }
        }
        let observed = if level == 0 { 0. } else { 1. };
        let error = (coverage / 9. - observed) as f32;
        total += error * error;
        if level > 0 {
            let z = level as f32;
            let y = intensity / coverage.max(1.) * (0.5 + 0.5 * coverage / 9.);
            n += 1.;
            sx += z;
            sy += y;
            xx += z * z;
            yy += y * y;
            xy += z * y;
        }
    }
    let corr =
        (n * xy - sx * sy) / libm::sqrtf(((n * xx - sx * sx) * (n * yy - sy * sy)).max(0.01));
    total * 2. - 0.65 * n * corr
}

// ------------------------=
// FUNC: complexity
// DESC: Charge for each distinct run length and extra junction in a lattice skeleton description.
// ------------------=
pub(crate) fn complexity(points: &[u8]) -> f32 {
    let mut count = 1;
    while count < points.len() / 3
        && points[count * 3..count * 3 + 3] != points[count * 3 - 3..count * 3]
    {
        count += 1;
    }
    let occupied = |q: [i16; 3]| {
        points[..3 * count]
            .chunks_exact(3)
            .any(|p| (0..3).all(|k| p[k] as i8 as i16 == q[k]))
    };
    let mut lengths = 0u32;
    let mut runs = 0;
    for p in points[..3 * count].chunks_exact(3) {
        let a = [p[0] as i8 as i16, p[1] as i8 as i16, p[2] as i8 as i16];
        for k in 0..3 {
            let mut q = a;
            q[k] -= 1;
            if occupied(q) {
                continue;
            }
            q[k] += 2;
            while occupied(q) {
                q[k] += 1
            }
            let len = q[k] - a[k] - 1;
            if len > 0 {
                runs += 1;
                lengths |= 1 << len;
            }
        }
    }
    (lengths.count_ones() as f32 - 1.) * libm::logf(4.) + runs as f32 * libm::logf(3.)
}

// ------------------------=
// FUNC: skeleton
// DESC: Remove repeated straight slices, retaining junctions, bends and handedness under proper rotations.
// ------------------=
pub(crate) fn skeleton(points: &[u8]) -> (usize, [u16; 16]) {
    let mut grid = [[0i16; 3]; 16];
    let mut n = 0;
    for p in points.chunks_exact(3) {
        let v = [p[0] as i8 as i16, p[1] as i8 as i16, p[2] as i8 as i16];
        if n > 0 && grid[n - 1] == v {
            break;
        }
        grid[n] = v;
        n += 1;
    }
    let size = n;
    // A degree-two vertex along a straight chain adds length but no new orientation.
    // Rank the remaining coordinates to remove unknown absolute scale on each axis.
    let mut joints = [[0i16; 3]; 16];
    let mut count = 0;
    for &v in &grid[..n] {
        if (0..3).any(|k| {
            let mut a = v;
            let mut b = v;
            a[k] -= 1;
            b[k] += 1;
            grid[..n].contains(&a) && grid[..n].contains(&b)
        }) && grid[..n]
            .iter()
            .filter(|p| (0..3).map(|k| (p[k] - v[k]).abs()).sum::<i16>() == 1)
            .count()
            == 2
        {
            continue;
        }
        joints[count] = v;
        count += 1;
    }
    let mut ranked = [[0u16; 3]; 16];
    let mut max = [0u16; 3];
    for k in 0..3 {
        let mut levels = [0i16; 16];
        for i in 0..count {
            levels[i] = joints[i][k]
        }
        levels[..count].sort_unstable();
        let mut distinct = 0;
        for i in 0..count {
            if i == 0 || levels[i] != levels[i - 1] {
                levels[distinct] = levels[i];
                distinct += 1
            }
        }
        max[k] = distinct.saturating_sub(1) as u16;
        for i in 0..count {
            ranked[i][k] = levels[..distinct].binary_search(&joints[i][k]).unwrap() as u16;
        }
    }
    let mut best = [u16::MAX; 16];
    for a in 0..3 {
        for b in 0..3 {
            if a == b {
                continue;
            }
            let axes = [a, b, 3 - a - b];
            for signs in 0..8u32 {
                if (signs.count_ones() % 2 == 0) != (b == (a + 1) % 3) {
                    continue;
                }
                let mut key = [0u16; 16];
                for i in 0..count {
                    for (j, &k) in axes.iter().enumerate() {
                        let r = ranked[i][k];
                        key[i] = 16 * key[i] + if signs & (1 << j) == 0 { r } else { max[k] - r };
                    }
                    key[i] += 1;
                }
                key[..count].sort_unstable();
                best = best.min(key);
            }
        }
    }
    (size, best)
}

#[cfg(test)]
mod tests {
    use super::*;
    // ------------------------=
    // FUNC: preserve_handedness
    // DESC: Verify that a stretched elbow retains its skeleton but its mirror remains distinct.
    // ------------------=
    #[test]
    fn preserve_handedness() {
        let a = skeleton(&[0, 0, 0, 1, 0, 0, 1, 1, 0, 1, 1, 1, 1, 1, 2]);
        let b = skeleton(&[0, 0, 0, 1, 0, 0, 1, 1, 0, 1, 1, 1, 1, 1, 2, 1, 1, 3]);
        assert_eq!(a.1, b.1);
        assert_eq!(a.0 + 1, b.0);
        assert_ne!(
            a.1,
            skeleton(&[0, 0, 0, 1, 0, 0, 1, 1, 0, 1, 1, 255, 1, 1, 254]).1
        );
    }
}
