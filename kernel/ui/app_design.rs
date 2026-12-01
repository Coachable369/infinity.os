//! Studio-authored application titles; stable runtime identities remain unchanged.
const DESIGNS: &[u8; 1536] = include_bytes!("../../assets/ui-design-kit/default/app-design.bin");

// ------------------------=
// FUNC: title
// DESC: Resolves a bounded authored display title without changing app dispatch identity.
// ------------------=
pub fn title(app: usize, fallback: &'static [u8]) -> &'static [u8] {
    if app >= 12 { return fallback; }
    let start = app * 128;
    let designs = records();
    if designs[start + 6] == 0 { return fallback; }
    let length = designs[start] as usize;
    if length == 0 || length > 96 { return fallback; }
    &designs[start + 16..start + 16 + length]
}

// ------------------------=
// FUNC: records
// DESC: Reads the installed appearance projection or the Studio canvas's unsaved projection.
// ------------------=
fn records() -> &'static [u8] {
    #[cfg(studio_native_preview)]
    let designs = crate::studio_native_render::asset_override(b"app-design.bin").filter(|v| v.len() == DESIGNS.len()).unwrap_or(DESIGNS);
    #[cfg(not(studio_native_preview))]
    let designs = DESIGNS;
    designs
}

// ------------------------=
// FUNC: icon_role
// DESC: Resolves the title icon independently of the optional custom display title.
// ------------------=
pub fn icon_role(app: usize) -> usize {
    const DEFAULTS: [usize; 12] = [3, 49, 25, 19, 26, 60, 62, 61, 9, 8, 59, 58];
    let Some(&default) = DEFAULTS.get(app) else { return 49; };
    match records()[app * 128 + 7].checked_sub(1).map(usize::from) {
        Some(role) if DEFAULTS.contains(&role) || role == 32 => role,
        _ => default,
    }
}
