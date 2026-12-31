//! Checked Cartesian transformations, routes and rectangular solids.
use alloc::{
    string::{String, ToString},
    vec::Vec,
};

// ------------------------=
// FUNC: planar
// DESC: Apply reflections or signed quarter turns about the origin to an integer coordinate.
// ------------------=
fn planar(q: &str) -> Option<(i64, i64)> {
    let (prefix, rest) = q.split_once('(')?;
    let (pair, operation) = rest.split_once(')')?;
    let (a, b) = pair.split_once(',')?;
    let (mut x, mut y) = (a.trim().parse::<i64>().ok()?, b.trim().parse::<i64>().ok()?);
    let op = operation
        .trim()
        .trim_end_matches(['.', '?'])
        .replace("the ", "")
        .replace("-axis", " axis");
    if prefix.contains("reflect") || op.starts_with("reflected") {
        match op.split_once("across ")?.1 {
            "x axis" => y = y.checked_neg()?,
            "y axis" => x = x.checked_neg()?,
            "y=x" | "y = x" => core::mem::swap(&mut x, &mut y),
            _ => return None,
        }
    } else {
        let op = op
            .strip_suffix(" about origin")
            .or_else(|| op.strip_suffix(" around origin"))
            .unwrap_or(&op);
        let (angle, direction) = op.strip_prefix("rotated ")?.split_once(" degrees")?;
        let angle = angle.parse::<i32>().ok()?;
        if angle % 90 != 0 {
            return None;
        }
        let sign = match direction.trim() {
            "clockwise" => -1,
            "counterclockwise" | "anticlockwise" | "" => 1,
            _ => return None,
        };
        for _ in 0..(angle / 90 * sign).rem_euclid(4) {
            (x, y) = (y.checked_neg()?, x);
        }
    }
    Some((x, y))
}

// ------------------------=
// FUNC: route
// DESC: Sum cardinal displacements with cancellation and consistent signed axes.
// ------------------=
fn route(text: &str) -> Option<(i64, i64)> {
    let mut p = (0_i64, 0_i64);
    for leg in text.split(',') {
        let mut words = leg.trim().trim_start_matches("then ").split_whitespace();
        let n = words.next()?.parse::<i64>().ok()?;
        if n < 0 {
            return None;
        }
        match words.next()? {
            "north" => p.1 = p.1.checked_add(n)?,
            "south" => p.1 = p.1.checked_sub(n)?,
            "east" => p.0 = p.0.checked_add(n)?,
            "west" => p.0 = p.0.checked_sub(n)?,
            _ => return None,
        }
        if words.next().is_some() {
            return None;
        }
    }
    Some(p)
}

// ------------------------=
// FUNC: solid
// DESC: Count unit cells by number of exposed faces, including slabs one cell thick.
// ------------------=
fn solid(dims: [u64; 3]) -> Option<[u64; 7]> {
    let mut counts = [1u64, 0, 0, 0, 0, 0, 0];
    for d in dims {
        if d == 0 {
            return None;
        }
        let mut next = [0u64; 7];
        for (i, n) in counts.into_iter().enumerate().filter(|(_, n)| *n != 0) {
            if d == 1 {
                next[i + 2] = next[i + 2].checked_add(n)?
            } else {
                next[i] = next[i].checked_add(n.checked_mul(d - 2)?)?;
                next[i + 1] = next[i + 1].checked_add(n.checked_mul(2)?)?;
            }
        }
        counts = next;
    }
    Some(counts)
}

// ------------------------=
// FUNC: solve
// DESC: Return an exact value only for a supported geometry description and requested quantity.
// ------------------=
pub(crate) fn solve(q: &str) -> Option<String> {
    let (description, ask) = q.trim_end_matches('?').split_once(". ")?;
    if let Some(d) = description
        .strip_prefix("block ")
        .or_else(|| description.strip_prefix("cuboid "))
    {
        let size = d.strip_suffix(" painted outside, cut into unit cubes")?;
        let dims: Vec<_> = size
            .split(" by ")
            .map(str::parse::<u64>)
            .collect::<Result<_, _>>()
            .ok()?;
        let counts = solid(dims.try_into().ok()?)?;
        let index = match ask {
            "how many unpainted" | "how many interior cubes" => 0,
            _ => ask
                .strip_prefix("how many with ")?
                .strip_suffix(" painted faces")?
                .parse::<usize>()
                .ok()?,
        };
        return Some(counts.get(index)?.to_string());
    }
    let (x, y) = if let Some(s) = description
        .strip_prefix("walk ")
        .or_else(|| description.strip_prefix("move "))
    {
        route(s)?
    } else {
        planar(description)?
    };
    Some(match ask {
        "new x" | "signed east displacement" | "x coordinate" => x.to_string(),
        "new y" | "signed north displacement" | "y coordinate" => y.to_string(),
        "signed west displacement" => x.checked_neg()?.to_string(),
        "signed south displacement" => y.checked_neg()?.to_string(),
        "manhattan distance" => x.unsigned_abs().checked_add(y.unsigned_abs())?.to_string(),
        "new point" | "final position" => alloc::format!("({x},{y})"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    // ------------------------=
    // FUNC: properties
    // DESC: Check conservation, signed cancellation, invalid specifications and overflow.
    // ------------------=
    #[test]
    fn properties() {
        for d in 1..10 {
            for h in 1..10 {
                assert_eq!(
                    solid([d, h, 4]).unwrap().into_iter().sum::<u64>(),
                    4 * d * h
                );
            }
        }
        assert_eq!(solid([1, 1, 1]).unwrap()[6], 1);
        assert_eq!(solid([3, 4, 5]).unwrap()[0], 6);
        assert!(solid([0, 4, 5]).is_none());
        assert!(solid([u64::MAX, 4, 5]).is_none());
        assert_eq!(
            planar("point (-5,3) rotated 270 degrees counterclockwise"),
            Some((3, 5))
        );
        assert_eq!(planar("reflect (4, 3) across the x-axis"), Some((4, -3)));
        assert!(planar("point (1,2) rotated 45 degrees").is_none());
        assert_eq!(route("8 west, 2 east, then 7 south"), Some((-6, -7)));
        assert_eq!(route("8 west, -3 north"), None);
    }
}
