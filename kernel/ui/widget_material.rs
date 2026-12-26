//! Shared native Weather coverage and the AI-specific galaxy glass substrate.
use super::{bitmap::RuntimeBitmap, installer_template::InstallerTemplateElement};

const FRAMES: [&[u8]; 4] = [
    include_bytes!("../../assets/ui-design-kit/default/weather-day.bmp"),
    include_bytes!("../../assets/ui-design-kit/default/weather-cloud-1.bmp"),
    include_bytes!("../../assets/ui-design-kit/default/weather-cloud-2.bmp"),
    include_bytes!("../../assets/ui-design-kit/default/weather-cloud-3.bmp"),
];
const NIGHT: &[u8] = include_bytes!("../../assets/ui-design-kit/default/weather-glass.bmp");
#[used]
static GALAXY: &[u8] = include_bytes!("../../assets/ui-design-kit/default/ai-galaxy-glass.bmp");

// ------------------------=
// FUNC: weather_pixel
// DESC: Preserves the original Weather frame interpolation and authored BGRA coverage exactly.
// ------------------=
pub fn weather_pixel(width: usize, height: usize, x: usize, y: usize, day: bool, phase: u8) -> [u8; 4] {
    if width == 0 || height == 0 || x >= width || y >= height { return [0; 4]; }
    let phase = usize::from(phase) % 128;
    let first = FRAMES[phase / 32];
    let next = FRAMES[(phase / 32 + 1) % 4];
    let mix = (phase % 32) as u16;
    let at = 54 + 4 * ((255 - y * 256 / height) * 512 + x * 512 / width);
    let channel = |c: usize| {
        let cloud = (u16::from(first[at + c]) * (32 - mix) + u16::from(next[at + c]) * mix) / 32;
        if day { cloud as u8 } else { ((u16::from(NIGHT[at + c]) * 7 + cloud) / 8) as u8 }
    };
    [channel(2), channel(1), channel(0), first[at + 3]]
}

// ------------------------=
// FUNC: coverage
// DESC: Extends Weather's opaque middle rows while retaining its exact top and bottom corner coverage at matched width.
// ------------------=
pub fn coverage(width: usize, height: usize, x: usize, y: usize) -> u8 {
    if width == 0 || height == 0 || x >= width || y >= height { return 0; }
    let native_height = (width / 2).max(1);
    let cap = (native_height * 16).div_ceil(256).max(1);
    let source_y = if height < cap * 2 {
        y * 256 / height
    } else if y < cap { y * 256 / native_height }
    else if y >= height - cap { (native_height - (height - y)) * 256 / native_height }
    else { 128 };
    FRAMES[0][54 + 4 * ((255 - source_y) * 512 + x * 512 / width) + 3]
}

// ------------------------=
// FUNC: factory_ai_surface
// DESC: Selects galaxy glass only for the uncustomized native AI panel recipe, preserving explicit frame and image choices.
// ------------------=
pub fn factory_ai_surface(element: InstallerTemplateElement<'_>) -> bool {
    let palette = matches!((element.fill, element.border),
        ([16, 27, 58, 230], [134, 199, 255, 0 | 255])
        | ([14, 28, 54, 230], [54, 87, 116, 0 | 255]));
    element.kind == 1 && element.role == 2 && element.surface_material == 0
        && element.corner_style == 0 && element.corner_radius == 10
        && palette && element.image_asset.is_empty()
}

// ------------------------=
// FUNC: galaxy_art
// DESC: Shares the retained installed bitmap with Studio's validated unsaved artwork override.
// ------------------=
pub fn galaxy_art() -> RuntimeBitmap<'static> {
    #[cfg(studio_native_preview)]
    if let Some(bytes) = crate::studio_native_render::asset_override(b"assets/ui-design-kit/default/ai-galaxy-glass.bmp") {
        if let Some(bitmap) = RuntimeBitmap::parse(bytes) { return bitmap; }
    }
    RuntimeBitmap::parse(GALAXY).expect("packaged galaxy bitmap")
}

// ------------------------=
// FUNC: galaxy_pixel
// DESC: Samples the static galaxy artwork beneath Weather coverage and the existing widget transparency value.
// ------------------=
pub fn galaxy_pixel(art: RuntimeBitmap<'_>, width: usize, height: usize, x: usize, y: usize, opacity: u8) -> [u8; 4] {
    let mask = coverage(width, height, x, y);
    if mask == 0 || opacity == 0 { return [0; 4]; }
    let mut rgba = art.rgba(x * art.width() / width, y * art.height() / height).unwrap_or([0; 4]);
    rgba[3] = (u32::from(rgba[3]) * u32::from(mask) * u32::from(opacity) / (255 * 255)) as u8;
    rgba
}
