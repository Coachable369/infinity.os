    let mut lower = 0.;
    let mut projected = [[0f32;12];12];
    for j in 0..12 {
        let y = lo[1] + step[1] * (j as f32 + 0.5);
        let mut row = [f32::MAX; 12];
        for (planes, [cx, cy]) in boxes[..count].iter().zip(xy) {
            let [[a, b, r], [c, d, s], [e, g, t]] = *planes;
            let dy = y - cy;
            for i in 0..12 {
                let dx = xs[i] - cx;
                let u = (a * dx + b * dy).abs() - r;
                let v = (c * dx + d * dy).abs() - s;
                let w = (e * dx + g * dy).abs() - t;
                row[i] = row[i].min(u.max(v).max(w));
            }
        }
        for (i,best) in row.into_iter().enumerate() {
            let z = if mask[12*j+i] == 0 { -28.*best } else { 28.*best };
            projected[j][i] = z;
            lower += z.max(0.);
        }
        if lower>limit {return lower;}
    }
    let mut total = 0.;
    for z in projected.into_iter().flatten() {
        total += z.max(0.) + if z.abs()>8. {0.} else {libm::log1pf(libm::expf(-z.abs()))};
    }
