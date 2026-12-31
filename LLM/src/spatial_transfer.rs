//! Bounded structural inference. No training examples or question identifiers.
const SIDE: usize = 16;
#[derive(Clone, Copy)]
struct Grid {
    rows: [u16; SIDE],
}

impl Grid {
    // ------------------------=
    // FUNC: read
    // DESC: Decode a rectangular binary bitmap while rejecting ragged and oversized rows.
    // ------------------=
    fn read(s: &str) -> Option<Self> {
        let mut out = Self { rows: [0; SIDE] };
        let n = s.split('/').next()?.len();
        if !(1..=SIDE).contains(&n) {
            return None;
        }
        for (i, row) in s.split('/').enumerate() {
            if row.len() != n {
                return None;
            }
            for (j, x) in row.bytes().enumerate() {
                match x {
                    b'0' => {}
                    b'1' => *out.rows.get_mut(i)? |= 1 << j,
                    _ => return None,
                }
            }
            if i >= SIDE {
                return None;
            }
        }
        out.rows.iter().any(|&v| v != 0).then_some(out)
    }
    // ------------------------=
    // FUNC: trim
    // DESC: Remove empty margins while retaining the relative positions of all components.
    // ------------------=
    fn trim(mut self) -> [u16; SIDE] {
        let x = self.rows.iter().fold(0u16, |a, b| a | b).trailing_zeros();
        let top = self.rows.iter().position(|&r| r != 0).unwrap_or(0);
        self.rows.rotate_left(top);
        self.rows.map(|r| r >> x)
    }
    // ------------------------=
    // FUNC: aligns
    // DESC: Compare silhouettes under translation and the four proper planar quarter turns.
    // ------------------=
    fn aligns(mut self, other: Self) -> bool {
        let rhs = other.trim();
        for _ in 0..4 {
            if self.trim() == rhs {
                return true;
            }
            let mut rows = [0; SIDE];
            for (y, mut bits) in self.rows.into_iter().enumerate() {
                while bits != 0 {
                    rows[bits.trailing_zeros() as usize] |= 1 << (SIDE - 1 - y);
                    bits &= bits - 1;
                }
            }
            self.rows = rows;
        }
        false
    }
    // ------------------------=
    // FUNC: folds
    // DESC: Carry an oriented tangent frame across each shared hinge and require six distinct normals.
    // ------------------=
    fn folds(self) -> bool {
        if self.rows.iter().map(|r| r.count_ones()).sum::<u32>() != 6 {
            return false;
        }
        let mut cells = [(0i16, 0i16); 6];
        let mut k = 0;
        for (y, mut row) in self.rows.into_iter().enumerate() {
            while row != 0 {
                cells[k] = (row.trailing_zeros() as i16, y as i16);
                k += 1;
                row &= row - 1;
            }
        }
        let mut frames = [[0i8; 3]; 6];
        frames[0] = [1, 2, 3];
        let mut todo = 1u8;
        while todo != 0 {
            let i = todo.trailing_zeros() as usize;
            todo &= todo - 1;
            let [u, v, n] = frames[i];
            for j in 0..6 {
                let rotated = match (cells[j].0 - cells[i].0, cells[j].1 - cells[i].1) {
                    (1, 0) => [-n, v, u],
                    (-1, 0) => [n, v, -u],
                    (0, 1) => [u, -n, v],
                    (0, -1) => [u, n, -v],
                    _ => continue,
                };
                if frames[j][2] == 0 {
                    frames[j] = rotated;
                    todo |= 1 << j
                } else if frames[j] != rotated {
                    return false;
                }
            }
        }
        frames
            .iter()
            .enumerate()
            .all(|(i, f)| f[2] != 0 && frames[..i].iter().all(|other| other[2] != f[2]))
    }
}

// ------------------------=
// FUNC: figure
// DESC: Route explicit folding and rigid silhouette questions, leaving shaded scenes to the network.
// ------------------=
pub fn figure(body: &str) -> Option<f32> {
    let mut cube = false;
    let mut rigid = false;
    let mut shift = false;
    let mut maps = [None; 2];
    let mut count = 0;
    for token in body.split_ascii_whitespace() {
        let w = token.trim_matches(['?', ',', ':', '.']);
        if w.contains('/') {
            *maps.get_mut(count)? = Some(Grid::read(w)?);
            count += 1;
        } else if ["not", "cannot", "mirror", "reflected"]
            .iter()
            .any(|s| w.eq_ignore_ascii_case(s))
        {
            return None;
        }
        cube |= w.eq_ignore_ascii_case("cube");
        rigid |= ["rotation", "turns", "turning", "rotating", "rotated"]
            .iter()
            .any(|s| w.eq_ignore_ascii_case(s));
        shift |= [
            "translation",
            "translations",
            "shifting",
            "shifted",
            "sliding",
        ]
        .iter()
        .any(|s| w.eq_ignore_ascii_case(s));
    }
    let yes = match (maps, cube, rigid, shift) {
        ([Some(a), None], true, _, _) => a.folds(),
        ([Some(a), Some(b)], false, true, true) => a.aligns(b),
        _ => return None,
    };
    Some(if yes { 6. } else { -6. })
}

// ------------------------=
// FUNC: comparative
// DESC: Normalize complementary adjective pairs to one strict ordering for each attribute.
// ------------------=
fn comparative(w: &str) -> Option<(usize, bool)> {
    [
        ("older", "younger"),
        ("taller", "shorter"),
        ("heavier", "lighter"),
        ("faster", "slower"),
        ("larger", "smaller"),
        ("higher", "lower"),
        ("earlier", "later"),
        ("warmer", "colder"),
        ("stronger", "weaker"),
        ("wider", "narrower"),
    ]
    .iter()
    .enumerate()
    .find_map(|(i, (a, b))| {
        if w.eq_ignore_ascii_case(a) {
            Some((i, true))
        } else if w.eq_ignore_ascii_case(b) {
            Some((i, false))
        } else {
            None
        }
    })
}

// ------------------------=
// FUNC: vertex
// DESC: Intern a local entity name in a bounded table shared only within the current request.
// ------------------=
fn vertex<'a>(names: &mut [&'a str; 32], w: &'a str) -> Option<usize> {
    if !w.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return None;
    }
    let i = names
        .iter()
        .position(|v| v.is_empty() || v.eq_ignore_ascii_case(w))?;
    names[i] = w;
    Some(i)
}

// ------------------------=
// FUNC: order
// DESC: Close a directed comparison graph, abstaining on cycles, mixed attributes and missing paths.
// ------------------=
pub fn order(body: &str) -> Option<f32> {
    let mut parts = body.split('.').peekable();
    let mut names = [""; 32];
    let mut edges = [0u32; 32];
    let mut dimension = None;
    let (a, b) = loop {
        let mut terms = parts.next()?.split_ascii_whitespace();
        let first = terms.next()?;
        let second = terms.next()?;
        let asking = parts.peek().is_none();
        let (actor, is) = if asking {
            (second, first)
        } else {
            (first, second)
        };
        let (id, forward) = comparative(terms.next()?)?;
        if !is.eq_ignore_ascii_case("is")
            || !terms.next()?.eq_ignore_ascii_case("than")
            || dimension.is_some_and(|d| d != id)
        {
            return None;
        }
        dimension = Some(id);
        let i = vertex(&mut names, actor)?;
        let j = vertex(&mut names, terms.next()?)?;
        if terms.next().is_some() {
            return None;
        }
        let (x, y) = if forward { (i, j) } else { (j, i) };
        if asking {
            break (x, y);
        }
        edges[x] |= 1 << y;
    };
    let n = names.iter().take_while(|w| !w.is_empty()).count();
    for k in 0..n {
        let descendants = edges[k];
        for row in &mut edges[..n] {
            if *row & (1 << k) != 0 {
                *row |= descendants
            }
        }
    }
    if edges.iter().enumerate().any(|(i, &r)| r & (1 << i) != 0) {
        return None;
    }
    if edges[a] & (1 << b) != 0 {
        Some(6.)
    } else if edges[b] & (1 << a) != 0 {
        Some(-6.)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // ------------------------=
    // FUNC: incompatible_facts
    // DESC: Refuse cyclic, disconnected, mixed-attribute and over-capacity premises.
    // ------------------=
    #[test]
    fn incompatible_facts() {
        for premise in [
            "A is older than B. B is older than A. Is A older than B",
            "A is wider than B. C is wider than D. Is A wider than D",
            "A is wider than B. B is faster than C. Is A wider than C",
            "A is lighter than A. Is A heavier than A",
            "A is not older than B. Is B younger than A",
        ] {
            assert_eq!(order(premise), None);
        }
        let mut long = alloc::string::String::new();
        for i in 0..32 {
            use core::fmt::Write;
            write!(long, "Q{i} is older than Q{}. ", i + 1).unwrap();
        }
        long.push_str("Is Q0 older than Q32");
        assert_eq!(order(&long), None);
    }
    // ------------------------=
    // FUNC: malformed_grids
    // DESC: Exercise integer bounds, cyclic folds, disconnected pieces and handedness.
    // ------------------=
    #[test]
    fn malformed_grids() {
        for raw in [
            "1/",
            "00/00",
            "10/1",
            "1x/01",
            "11111111111111111/11111111111111111",
            "1/1/1/1/1/1/1/1/1/1/1/1/1/1/1/1/0",
        ] {
            assert!(Grid::read(raw).is_none());
        }
        assert!(!Grid::read("111/111").unwrap().folds());
        assert!(!Grid::read("111/000/111").unwrap().folds());
        let a = Grid::read("100/100/110").unwrap();
        assert!(!a.aligns(Grid::read("001/001/011").unwrap()));
        assert!(a.aligns(Grid::read("01110/01000").unwrap()));
    }
}
