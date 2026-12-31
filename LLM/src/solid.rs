//! Rotation pooling over unordered integer voxel sets. Reflections are excluded.
const LIMIT: usize = 64;
type Point = [i32; 3];

// ------------------------=
// FUNC: points
// DESC: Parse distinct bounded voxel triples, rejecting ambiguous and overflowing inputs.
// ------------------=
fn points(raw: &str, out: &mut [Point; LIMIT]) -> Option<usize> {
    let mut size = 0;
    for triple in raw.split(';') {
        let mut values = triple.split(',');
        let mut p = [0; 3];
        for x in &mut p {
            *x = i32::from(values.next()?.parse::<i16>().ok()?);
        }
        if values.next().is_some() || size == LIMIT || out[..size].contains(&p) {
            return None;
        }
        out[size] = p;
        size += 1;
    }
    Some(size)
}

// ------------------------=
// FUNC: normalize
// DESC: Remove a common translation independent of point order.
// ------------------=
fn normalize(rows: &mut [Point]) {
    for axis in 0..3 {
        let origin = rows.iter().map(|p| p[axis]).min().unwrap_or(0);
        for p in rows.iter_mut() {
            p[axis] -= origin;
        }
    }
}

// ------------------------=
// FUNC: discrepancy
// DESC: Minimize occupancy mismatch over proper axis permutations and sign flips.
// ------------------=
fn discrepancy(a: &[Point], b: &mut [Point]) -> usize {
    normalize(b);
    let mut best = a.len().max(b.len());
    let mut scratch = [[0; 3]; LIMIT];
    for i in 0..3 {
        for (step, parity) in [(1, 1), (2, -1)] {
            for x in [-1, 1] {
                for y in [-1, 1] {
                    let rows = &mut scratch[..a.len()];
                    for (dst, p) in rows.iter_mut().zip(a) {
                        *dst = [
                            p[i] * x,
                            p[(i + step) % 3] * y,
                            p[(i + 3 - step) % 3] * x * y * parity,
                        ];
                    }
                    normalize(rows);
                    let common = rows.iter().filter(|p| b.contains(p)).count();
                    best = best.min(a.len().max(b.len()) - common);
                    if best == 0 {
                        return best;
                    }
                }
            }
        }
    }
    best
}

// ------------------------=
// FUNC: compare
// DESC: Apply the resident occupancy classifier only to explicit rigid voxel comparisons.
// ------------------=
pub(crate) fn compare(raw: &[u8], weight: f32, bias: f32) -> Option<f32> {
    if raw.len() > 3072 || !raw.contains(&b';') {
        return None;
    }
    let text = core::str::from_utf8(raw).ok()?;
    let (body, choices) = text.rsplit_once('?')?;
    let sign = match choices.trim().get(..12)? {
        "A) Yes B) No" => 1.,
        "A) No B) Yes" => -1.,
        _ => return None,
    };
    let mut terms = body.split_ascii_whitespace();
    let mut rotation = false;
    let mut voxel = false;
    let mut a = [[0; 3]; LIMIT];
    let mut b = [[0; 3]; LIMIT];
    let left = loop {
        let word = terms.next()?;
        if word.contains(';') {
            break word;
        }
        rotation |= word.eq_ignore_ascii_case("rotation") || word.eq_ignore_ascii_case("rotating");
        voxel |= word.eq_ignore_ascii_case("voxels") || word.eq_ignore_ascii_case("voxel");
        if ["not", "cannot", "mirror", "reflected"]
            .iter()
            .any(|w| word.eq_ignore_ascii_case(w))
        {
            return None;
        }
    };
    if !rotation || !voxel || !matches!(terms.next()?, "vs" | "and" | "to") {
        return None;
    }
    let n = points(left, &mut a)?;
    let m = points(terms.next()?, &mut b)?;
    if terms.next().is_some() {
        return None;
    }
    Some(sign * (bias + weight * discrepancy(&a[..n], &mut b[..m]).min(1) as f32))
}
