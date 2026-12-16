//! Shared native glass recipe, used directly by the desktop and pixel regression harness.
use super::*;
#[path="glass_panel_material.rs"] mod glass_panel_material;
impl DisplayDevice {
    // ------------------------=
    // FUNC: spatial_glass_action
    // DESC: Renders spatial controls with a continuous glass gradient and luminous cyan primary state.
    // ------------------=
    pub(in super::super) fn spatial_glass_action(
        &mut self, x: usize, y: usize, width: usize, height: usize,
        label: &[u8], primary: bool,
    ) {
        if width < 32 || height < 16 || self.clipped_render_region(x.saturating_sub(5),y.saturating_sub(5),width+10,height+10).is_none() { return; }
        self.app_button_surface(crate::ui::geometry::Rect{x:x as i32,y:y as i32,
            width:width as u32,height:height as u32},primary,0,false,self.ui_scale());
        let available=width.saturating_sub(12);
        let text_width=self.ui_text_width_weighted(label,1,true).min(available);
        self.ui_text_elided_strong(x+(width-text_width)/2,y+height.saturating_sub(UI_FONT_CELL_HEIGHT)/2,available,label,236,248,255);
    }

    // ------------------------=
    // FUNC: glass_panel
    // DESC: Builds a layered translucent panel with restrained shadow, highlight, and cyan edge treatment.
    // ------------------=
    pub(in super::super) fn glass_panel(
        &mut self,
        left: usize,
        top: usize,
        width: usize,
        height: usize,
        strong: bool,
    ) {
        let (panel_r, panel_g, panel_b) =
            self.active_accent_surface(crate::ui::skin::AccentSurface::Widget);
        let (outline_r, outline_g, outline_b) =
            self.active_accent_surface(crate::ui::skin::AccentSurface::WindowOutline);
        self.glass_panel_with_palette(
            left,
            top,
            width,
            height,
            strong,
            (panel_r, panel_g, panel_b),
            (outline_r, outline_g, outline_b),
        );
    }

    // ------------------------=
    // FUNC: glass_panel_with_palette
    // DESC: Draws the shared layered glass recipe using one caller-selected surface and edge palette.
    // ------------------=
    pub(in super::super) fn glass_panel_with_palette(
        &mut self,
        left: usize,
        top: usize,
        width: usize,
        height: usize,
        strong: bool,
        panel: (u8, u8, u8),
        outline: (u8, u8, u8),
    ) {
        let (opacity, blur) = self.active_background_effects();
        if blur >= 2 && opacity < 100 && !self.fast_motion_frame
            && crate::ui::panel_recipe::surface_style(crate::ui::panel_recipe::Surface::Panel).material<2 {
            self.blur_framebuffer_region(left, top, width, height, blur as usize);
        }
        self.paint_glass_panel_material(left,top,width,height,strong,panel,outline,opacity);
    }
}
