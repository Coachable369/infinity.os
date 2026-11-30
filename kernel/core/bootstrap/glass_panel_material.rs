use super::DisplayDevice;

impl DisplayDevice {
    // ------------------------=
    // FUNC: paint_glass_panel_material
    // DESC: Composites the native glass surface after backdrop preparation.
    // ------------------=
    pub(crate) fn paint_glass_panel_material(
        &mut self,
        left: usize,
        top: usize,
        width: usize,
        height: usize,
        strong: bool,
        panel: (u8, u8, u8),
        outline: (u8, u8, u8),
        opacity: u8,
    ) {
        let (fill, edge) = match self.skin_visual_mode() {
            1 => ((248, 251, 255), (122, 145, 166)),
            2 => ((8, 8, 8), (255, 255, 255)),
            _ => (panel, outline),
        };
        self.precision_surface(
            crate::ui::geometry::Rect {
                x: left as i32,
                y: top as i32,
                width: width as u32,
                height: height as u32,
            },
            crate::ui::panel_recipe::Surface::Panel,
            crate::ui::panel_recipe::Material {
                fill,
                edge,
                opacity: ((if strong { 240u16 } else { 220 }) * opacity as u16 / 100) as u8,
                edge_opacity: 255,
                focus: if strong { 80 } else { 0 },
                pressed: false,
                scale: self.ui_scale(),
            },
        );
    }
}
