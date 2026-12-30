// ------------------------=
// FUNC: normalize
// DESC: Use identical conservative plural folding for offline guide construction and runtime matching.
// ------------------=
fn normalize(s: &[u8]) -> &[u8] {
    if s.len() >= 4
        && s.ends_with(b"s")
        && ![b"ss", b"is", b"us", b"os"]
            .iter()
            .any(|ending| s.ends_with(*ending))
    {
        &s[..s.len() - 1]
    } else {
        s
    }
}
