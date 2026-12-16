//! Bounded, non-executable Gravity Wall arguments from voice, chat and model tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Add,
    Satellite,
    CreateSystem,
    ExploreSystem,
    Planet,
    Update,
    Remove,
    Explore,
    Galaxy,
    Confirm,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    pub op: Operation,
    text: [u8; 192],
    len: u8,
    split: u8,
}
impl Request {
    // ------------------------=
    // FUNC: arguments
    // DESC: Borrows the two validated names without allocating on the dispatch path.
    // ------------------=
    pub fn arguments(&self) -> (&[u8], &[u8]) {
        (
            &self.text[..self.split as usize],
            &self.text[self.split as usize..self.len as usize],
        )
    }
    // ------------------------=
    // FUNC: parse
    // DESC: Converts bounded natural-language operations into typed arguments without executing model output.
    // ------------------=
    pub fn parse(input: &[u8]) -> Option<Self> {
        use Operation::*;
        let mut s = input.trim_ascii();
        for prefix in [
            b"infinity, ".as_slice(),
            b"infinity ",
            b"please ",
            b"on the gravity wall, ",
        ] {
            if s.get(..prefix.len())
                .is_some_and(|p| p.eq_ignore_ascii_case(prefix))
            {
                s = &s[prefix.len()..];
            }
        }
        s = s.strip_suffix(b".").unwrap_or(s).trim_ascii_end();
        let (op, a, b) = if s.eq_ignore_ascii_case(b"return to the galaxy")
            || s.eq_ignore_ascii_case(b"explore the gravity wall")
        {
            (Galaxy, &[][..], &[][..])
        } else if s.eq_ignore_ascii_case(b"confirm idea removal") {
            (Confirm, &[][..], &[][..])
        } else {
            let (prefix, op) = [
                (b"add an idea called ".as_slice(), Add),
                (b"add a new idea called ", Add),
                (b"add a new idea ", Add),
                (b"add an idea ", Add),
                (b"add idea ", Add),
                (b"create a solar system called ", CreateSystem),
                (b"create solar system ", CreateSystem),
                (b"add solar system ", CreateSystem),
                (b"add moon ", Satellite),
                (b"add sub-idea ", Satellite),
                (b"add planet ", Planet),
                (b"update idea ", Update),
                (b"rename idea ", Update),
                (b"remove idea ", Remove),
                (b"delete idea ", Remove),
                (b"zoom into ", Explore),
                (b"explore the solar system ", ExploreSystem),
                (b"explore system ", ExploreSystem),
            ]
            .into_iter()
            .find(|(p, _)| s.get(..p.len()).is_some_and(|v| v.eq_ignore_ascii_case(p)))?;
            let arg = s[prefix.len()..].trim_ascii();
            if arg.is_empty() {
                return None;
            }
            if matches!(op, Update | Satellite | Planet) {
                let at = arg
                    .windows(4)
                    .position(|v| v.eq_ignore_ascii_case(b" to "))?;
                let (left, right) = (arg[..at].trim_ascii(), arg[at + 4..].trim_ascii());
                if left.is_empty() || right.is_empty() {
                    return None;
                }
                if matches!(op, Satellite | Planet) {
                    (op, right, left)
                } else {
                    (op, left, right)
                }
            } else {
                (op, arg, &[][..])
            }
        };
        let len = a.len() + b.len();
        if len > 192 || a.iter().chain(b).any(|v| !(32..=126).contains(v)) {
            return None;
        }
        let mut text = [0; 192];
        text[..a.len()].copy_from_slice(a);
        text[a.len()..len].copy_from_slice(b);
        Some(Self {
            op,
            text,
            len: len as u8,
            split: a.len() as u8,
        })
    }
}
