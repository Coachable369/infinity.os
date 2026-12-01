//! Compact native-app typography and surfaces from the editor IDesign kit.
use crate::ui::geometry::Rect;
pub(super) const TEXT: (u8, u8, u8) = (255, 255, 255);
pub(super) const MUTED: (u8, u8, u8) = (159, 176, 200);
pub(super) const CYAN: (u8, u8, u8) = (134, 199, 255);
pub(super) const FONT: &[u8] = include_bytes!("../../../assets/fonts/InfinityUI-Regular-16.atlas");
pub(super) const MEDIUM: &[u8] =
    include_bytes!("../../../assets/fonts/InfinityUI-Semibold-16.atlas");
const METRICS: &[u8] = include_bytes!("../../../assets/fonts/InfinityUI-Regular-16.metrics");
const STRONG_METRICS: &[u8] =
    include_bytes!("../../../assets/fonts/InfinityUI-Semibold-16.metrics");
const KERN: &[u8] = include_bytes!("../../../assets/fonts/InfinityUI-Regular-16.kern");
const STRONG_KERN: &[u8] = include_bytes!("../../../assets/fonts/InfinityUI-Semibold-16.kern");
const MENU_FONT: &[u8] = include_bytes!("../../../assets/fonts/InfinityBrowser-Regular-14.atlas");
const MENU_METRICS: &[u8] = include_bytes!("../../../assets/fonts/InfinityBrowser-Regular-14.metrics");
const MENU_KERN: &[u8] = include_bytes!("../../../assets/fonts/InfinityBrowser-Regular-14.kern");
impl super::DisplayDevice {
    // ------------------------=
    // FUNC: editor_window_substrate
    // DESC: Paints the shared Editor and Command Window surface beneath the compositor frame.
    // ------------------=
    pub(super) fn editor_window_substrate(&mut self, w: Rect, s: usize) {
        let x = w.x.max(0) as usize;
        let y = w.y.max(0) as usize;
        let material = crate::ui::panel_recipe::Material {
            fill: self.active_accent_surface(crate::ui::skin::AccentSurface::Header),
            edge: self.active_accent_surface(crate::ui::skin::AccentSurface::WindowOutline),
            opacity: 255, edge_opacity: 0, focus: 0, pressed: false, scale: s };
        let header_height = (48 * s).min(w.height as usize);
        if w.height as usize > header_height {
            self.window_substrate(w, material, 0);
        }
        // Sample the same top portion of an Editor-sized sapphire panel at every window height.
        let previous_clip = self.render_clip;
        self.intersect_render_clip(x, y, w.width as usize, header_height);
        self.window_substrate(Rect { height: (480 * s) as u32, ..w }, material, 0);
        self.render_clip = previous_clip;
        self.fill_rect(x + s, y + (46 * s).min((w.height as usize).saturating_sub(2 * s)), (w.width as usize).saturating_sub(2 * s), s, 33, 58, 85);
    }

    // ------------------------=
    // FUNC: application_title
    // DESC: Places the app identity artwork and Editor typography inside the shared title row.
    // ------------------=
    pub(super) fn application_title(&mut self, title: Rect, app: usize, text: &[u8], s: usize) {
        let size = 24 * s;
        let cx = title.x + (28 * s) as i32;
        let cy = title.y + title.height as i32 / 2;
        if cx >= 0 && cy >= 0 {
            self.launcher_icon(cx as usize, cy as usize, crate::ui::app_design::icon_role(app), size);
        }
        self.app_window_title(Rect { x: title.x + (54 * s) as i32,
            width: title.width.saturating_sub((170 * s) as u32), ..title }, text, TEXT, s);
    }

    // ------------------------=
    // FUNC: authored_caption
    // DESC: Aligns and clips the selected installed font inside its authored control.
    // ------------------=
    pub(super) fn authored_caption(&mut self, r: Rect, style: &crate::ui::app_scene::ControlAppearance,
        default_text: &[u8], color: (u8,u8,u8), default_pixels: u8, scale: usize, center: bool) {
        if r.x < 0 || r.y < 0 { return; }
        let family = if style.face == 0 { 1 } else { style.face };
        let pixels = if style.pixels == 0 { default_pixels } else { style.pixels.clamp(12,48) };
        let size = super::primitives::FontSize::new(24, pixels as usize * scale);
        let text = style.caption.unwrap_or(default_text);
        let (_, metrics, kern) = crate::runtime::font_faces::face(family, false);
        let mut width = 0usize;
        let mut previous = None;
        for &byte in text {
            if !(32..=126).contains(&byte) { previous = None; continue; }
            width = Self::font_position_advance(width, size.scale_isize(Self::font_pair_adjustment(kern, previous, byte)));
            width += size.scale_usize(metrics[(byte - 32) as usize] as usize);
            previous = Some(byte);
        }
        let x = r.x as usize + if center { (r.width as usize).saturating_sub(width) / 2 } else { 0 };
        let y = r.y as usize + (r.height as usize).saturating_sub(size.scale_usize(super::primitives::UI_FONT_CELL_HEIGHT)) / 2;
        let old = self.render_clip;
        self.intersect_render_clip(r.x as usize, r.y as usize, r.width as usize, r.height as usize);
        self.ui_text_raster_face(x,y,text,color.0,color.1,color.2,size,false,None,family);
        self.render_clip = old;
    }
    // ------------------------=
    // FUNC: native_application_menu
    // DESC: Paints the fixed-height native menu row using the same rectangles as pointer dispatch and Studio previews.
    // ------------------=
    pub(super) fn native_application_menu(&mut self, toolbar: Rect, content_height: u32, terminal: bool, open: usize, scale: usize) {
        let s=scale.max(1);
        let menus=if terminal {crate::ui::command_terminal::Layout::header_menus(toolbar,s)} else {crate::ui::task_management::header_menus(toolbar,content_height,s)};
        let row=Rect{x:toolbar.x,y:toolbar.y-36*s as i32,width:toolbar.width,height:36*s as u32};
        if terminal {
            self.fill_rect(row.x.max(0) as usize, (row.bottom() - 1).max(0) as usize, row.width as usize, 1, 33, 58, 85);
        } else {
            self.fill_rect_alpha(row.x.max(0) as usize,row.y.max(0) as usize,row.width as usize,row.height as usize,9,27,53,248);
        }
        for (index,label) in [b"File".as_slice(),b"Preferences",b"Performance"].into_iter().enumerate() {
            if index==1 && !terminal {continue;}
            let rect=menus[index];
            let active=if index==2 {open==20}else if index==1 {crate::ui::command_terminal::inspect(|state|state.menu!=crate::ui::command_terminal::Menu::None)}else{open==21};
            if active {self.app_dropdown_row(Rect{y:rect.y+2*s as i32,height:32*s as u32,..rect},true,s);}
            self.app_label(Rect{x:rect.x+8*s as i32,width:rect.width.saturating_sub(16*s as u32),..rect},label,TEXT,false,s);
        }
        if terminal {
            let rect=crate::ui::command_terminal::Layout::help_menu(toolbar,s);
            if crate::ui::command_terminal::inspect(|state|state.help) {self.app_dropdown_row(Rect{y:rect.y+2*s as i32,height:32*s as u32,..rect},true,s);}
            self.app_label(Rect{x:rect.x+8*s as i32,width:rect.width.saturating_sub(16*s as u32),..rect},b"Help",TEXT,false,s);
        }
    }
    // ------------------------=
    // FUNC: native_application_file_menu
    // DESC: Uses the shared dropdown recipe for the native application's guarded Close operation.
    // ------------------=
    pub(super) fn native_application_file_menu(&mut self, toolbar: Rect, content_height: u32, terminal: bool, scale: usize) {
        let s = scale.max(1);
        let header = if terminal {crate::ui::command_terminal::Layout::header_menus(toolbar, s)[0]} else {crate::ui::task_management::header_menus(toolbar,content_height,s)[0]};
        let panel = Rect { x: header.x, y: header.bottom(), width: (232*s).min((toolbar.right()-header.x).max(0) as usize) as u32,
            height: (crate::ui::app_menu::panel_height(1, false)*s) as u32 };
        self.app_dropdown_panel(panel, s);
        self.app_label(Rect { x: panel.x + 14*s as i32,
            y: panel.y + (crate::ui::app_menu::PANEL_PADDING*s) as i32,
            width: panel.width.saturating_sub(28*s as u32),
            height: (crate::ui::app_menu::ROW_HEIGHT*s) as u32 }, b"Close window", TEXT, false, s);
    }
    // ------------------------=
    // FUNC: glass_window_substrate
    // DESC: Retains the current glass tint, blur and background opacity without adding a competing outer window border.
    // ------------------=
    pub(super) fn glass_window_substrate(&mut self,
        rect: crate::ui::geometry::Rect, strong: bool) {
        use crate::ui::skin::AccentSurface;
        let (opacity, blur) = self.active_background_effects();
        let (fill, edge) = match self.skin_visual_mode() {
            1 => ((248, 251, 255), (122, 145, 166)),
            2 => ((8, 8, 8), (255, 255, 255)),
            _ => (self.active_accent_surface(AccentSurface::Widget),
                self.active_accent_surface(AccentSurface::WindowOutline)),
        };
        self.window_substrate(rect, crate::ui::panel_recipe::Material { fill, edge,
            opacity: ((if strong { 240u16 } else { 220 }) * opacity as u16 / 100) as u8,
            edge_opacity: 0, focus: if strong { 80 } else { 0 }, pressed: false,
            scale: self.ui_scale() }, if opacity < 100 { blur } else { 0 });
    }
    // ------------------------=
    // FUNC: app_disclosure
    // DESC: Reuses the Settings kit's antialiased twiddle stroke for compact expandable app panels.
    // ------------------=
    pub(super) fn app_disclosure(&mut self,rect:Rect,expanded:bool,color:(u8,u8,u8),scale:usize){
        let x=rect.x+rect.width as i32/2;let y=rect.y+rect.height as i32/2;let s=scale as i32;
        let (a,b,c)=if expanded{((x-5*s,y-3*s),(x,y+3*s),(x+5*s,y-3*s))}else{((x-3*s,y-5*s),(x+3*s,y),(x-3*s,y+5*s))};
        self.icon_line(a.0,a.1,b.0,b.1,color,12*scale);self.icon_line(b.0,b.1,c.0,c.1,color,12*scale);
    }
    // ------------------------=
    // FUNC: app_menu_text_width
    // DESC: Measures the shared compact 14 px Inter application-menu face.
    // ------------------=
    pub(super) fn app_menu_text_width(&self, text: &[u8], scale: usize) -> usize {
        let mut width = 0usize;
        let mut previous = None;
        for &byte in text {
            if !(32..=126).contains(&byte) { previous = None; continue; }
            let index = (byte - 32) as usize;
            if let Some(left) = previous {
                width = width.saturating_add_signed(
                    (MENU_KERN[left * 95 + index] as isize - 128) * scale as isize,
                );
            }
            width += MENU_METRICS[index] as usize * scale;
            previous = Some(index);
        }
        width
    }
    // ------------------------=
    // FUNC: app_menu_label
    // DESC: Paints and clips one compact Inter application-menu label inside its shared row geometry.
    // ------------------=
    pub(super) fn app_menu_label(&mut self, row: Rect, text: &[u8], color: (u8,u8,u8), scale: usize) {
        let old_clip = self.render_clip;
        self.intersect_render_clip(row.x.max(0) as usize, row.y.max(0) as usize,
            row.width as usize, row.height as usize);
        let mut end = text.len();
        while end > 0 && self.app_menu_text_width(&text[..end], scale) > row.width as usize { end -= 1; }
        let mut x = row.x.max(0) as usize;
        let y = row.y.max(0) as usize + (row.height as usize).saturating_sub(20 * scale) / 2;
        let mut previous = None;
        for &byte in &text[..end] {
            if !(32..=126).contains(&byte) { previous = None; continue; }
            let index = (byte - 32) as usize;
            if let Some(left) = previous {
                x = Self::font_position_advance(x,
                    (MENU_KERN[left * 95 + index] as isize - 128) * scale as isize);
            }
            for gy in 0..20 * scale { for gx in 0..14 * scale {
                let alpha = MENU_FONT[gy / scale * 14 * 95 + index * 14 + gx / scale];
                if alpha != 0 { self.blend_color((x + gx) as i32, (y + gy) as i32,
                    color.0, color.1, color.2, alpha); }
            }}
            x += MENU_METRICS[index] as usize * scale;
            previous = Some(index);
        }
        self.render_clip = old_clip;
    }
    // ------------------------=
    // FUNC: app_input_surface
    // DESC: Draws native text inputs with the current Studio-authored Node Name material, border, and corners.
    // ------------------=
    pub(crate) fn app_input_surface(&mut self,rect:Rect,focused:bool,scale:usize) {
        use crate::ui::installer_template::{InstallerTemplate,InstallerTemplateRole};
        use core::sync::atomic::{AtomicU8,Ordering};
        static INIT: AtomicU8=AtomicU8::new(0);
        static mut FIELD:Option<crate::ui::installer_template::InstallerTemplateElement<'static>>=None;
        // The linked document is immutable. Publish once, without making another
        // renderer wait or parsing every embedded image on each pointer frame.
        let field=if INIT.load(Ordering::Acquire)==2 {unsafe{FIELD}}else{
            let field=InstallerTemplate::parse(crate::ui::installer_layout::CONFIGURATION_TEMPLATE_BYTES)
                .ok().and_then(|doc|doc.element(2,InstallerTemplateRole::Input));
            if INIT.compare_exchange(0,1,Ordering::Acquire,Ordering::Relaxed).is_ok() {
                unsafe{FIELD=field;}INIT.store(2,Ordering::Release);
            }
            field
        };
        self.kit_text_field(rect,field,focused,scale);
    }
    // ------------------------=
    // FUNC: app_choice_field
    // DESC: Paints a themed choice with a dedicated indicator well and returns the nonoverlapping label bounds.
    // ------------------=
    pub(super) fn app_choice_field(&mut self, bounds: Rect, focused: bool, scale: usize) -> Rect {
        let unit = scale.max(1) as u32;
        let well_width = (32 * unit).min(bounds.width / 3);
        let inset = (10 * unit).min(bounds.width / 6);
        self.app_button_surface(bounds, false, if focused { 220 } else { 0 }, false, scale);
        let well = Rect { x: bounds.right() - well_width as i32, width: well_width, ..bounds };
        let edge = self.active_accent_surface(crate::ui::skin::AccentSurface::WindowOutline);
        if well_width >= 14 * unit && bounds.height >= 16 * unit {
            let margin = bounds.height / 4;
            self.fill_rect_alpha(well.x.max(0) as usize, (well.y + margin as i32).max(0) as usize,
                unit as usize, (bounds.height - 2 * margin) as usize, edge.0, edge.1, edge.2, 95);
            self.app_disclosure(well, true, edge, scale);
        }
        Rect { x: bounds.x + inset as i32, width: bounds.width.saturating_sub(well_width + inset * 2), ..bounds }
    }

    // ------------------------=
    // FUNC: app_dropdown_panel
    // DESC: Draws the shared smoked-navy application dropdown surface and restrained cyan border.
    // ------------------=
    pub(super) fn app_dropdown_panel(&mut self, panel: Rect, scale: usize) {
        use crate::ui::{panel_recipe::{Material, Surface}, skin::AccentSurface};
        self.precision_surface(panel, Surface::Panel, Material {
            fill: self.active_accent_surface(AccentSurface::Widget),
            edge: self.active_accent_surface(AccentSurface::WindowOutline),
            opacity: 252, edge_opacity: 175, focus: 0, pressed: false, scale,
        });
    }
    // ------------------------=
    // FUNC: app_dropdown_row
    // DESC: Draws a compact selected application-menu row using the reusable cyan glass focus state.
    // ------------------=
    pub(super) fn app_dropdown_row(&mut self, row: Rect, selected: bool, scale: usize) {
        if !selected || row.width < 6 || row.height < 4 { return; }
        use crate::ui::{panel_recipe::{Surface, Material}, skin::AccentSurface};
        let inset = (2 * scale.max(1) as u32).min(row.width / 4);
        let plate = Rect { x: row.x + inset as i32, y: row.y + 1,
            width: row.width - 2 * inset, height: row.height - 2 };
        self.precision_surface(plate, Surface::Secondary, Material {
            fill: self.active_accent_surface(AccentSurface::Selection),
            edge: self.active_accent_surface(AccentSurface::WindowOutline),
            opacity: 232, edge_opacity: 150, focus: 145, pressed: false, scale,
        });
    }
    // ------------------------=
    // FUNC: app_text_width
    // DESC: Measures compact app typography with the same advances and kerning used for painting.
    // ------------------=
    pub(super) fn app_text_width(&self, text: &[u8], strong: bool, scale: usize) -> usize {
        let metrics = if strong { STRONG_METRICS } else { METRICS };
        let kern = if strong { STRONG_KERN } else { KERN };
        let mut width = 0;
        let mut previous = None;
        for &c in text {
            if !(32..=126).contains(&c) {
                continue;
            }
            width = Self::font_position_advance(
                width,
                Self::font_pair_adjustment(kern, previous, c) * scale as isize,
            );
            width += metrics[c as usize - 32] as usize * scale;
            previous = Some(c);
        }
        width
    }
    // ------------------------=
    // FUNC: app_text
    // DESC: Paints the kit's antialiased 16 px regular and medium fonts without changing unrelated system typography.
    // ------------------=
    pub(super) fn app_text(
        &mut self,
        mut x: usize,
        y: usize,
        text: &[u8],
        color: (u8, u8, u8),
        strong: bool,
        scale: usize,
    ) {
        let atlas = if strong { MEDIUM } else { FONT };
        let metrics = if strong { STRONG_METRICS } else { METRICS };
        let kern = if strong { STRONG_KERN } else { KERN };
        let mut previous = None;
        for &c in text {
            if !(32..=126).contains(&c) {
                continue;
            }
            x = Self::font_position_advance(
                x,
                Self::font_pair_adjustment(kern, previous, c) * scale as isize,
            );
            for row in 0..24 * scale {
                for col in 0..20 * scale {
                    let alpha = atlas[row / scale * 20 * 95 + (c as usize - 32) * 20 + col / scale];
                    if alpha != 0 {
                        self.blend_color(
                            (x + col) as i32,
                            (y + row) as i32,
                            color.0,
                            color.1,
                            color.2,
                            alpha,
                        );
                    }
                }
            }
            x += metrics[c as usize - 32] as usize * scale;
            previous = Some(c);
        }
    }
    // ------------------------=
    // FUNC: app_window_title
    // DESC: Uses the shared fixed 20-pixel Inter title role without coupling typography to window dimensions.
    // ------------------=
    pub(super) fn app_window_title(&mut self, r: Rect, text: &[u8], color: (u8,u8,u8), scale: usize) {
        let s=scale.max(1);
        let clip=self.render_clip;
        self.intersect_render_clip(r.x.max(0) as usize,r.y.max(0) as usize,r.width as usize,r.height as usize);
        let mut length=text.len();
        while length>0 && self.access_text_width(&text[..length],20*s,true)>r.width as usize {length-=1;}
        self.access_text(r.x.max(0) as usize,r.y.max(0) as usize+(r.height as usize).saturating_sub(28*s)/2,
            &text[..length],color.0,color.1,color.2,255,20*s,true);
        self.render_clip=clip;
    }
    // ------------------------=
    // FUNC: app_label
    // DESC: Fits one readable line inside a real control's gutter and clips overflow to its bounds.
    // ------------------=
    pub(super) fn app_label(
        &mut self,
        r: Rect,
        text: &[u8],
        color: (u8, u8, u8),
        strong: bool,
        s: usize,
    ) {
        let clip = self.render_clip;
        self.intersect_render_clip(
            r.x.max(0) as usize,
            r.y.max(0) as usize,
            r.width as usize,
            r.height as usize,
        );
        let mut n = text.len();
        while n > 0 && self.app_text_width(&text[..n], strong, s) > r.width as usize {
            n -= 1;
        }
        self.app_text(
            r.x.max(0) as usize,
            r.y.max(0) as usize + (r.height as usize).saturating_sub(24 * s) / 2,
            &text[..n],
            color,
            strong,
            s,
        );
        self.render_clip = clip;
    }
    // ------------------------=
    // FUNC: app_card
    // DESC: Draws the reference glass recipe with a curved blue top light and a soft one-pixel border.
    // ------------------=
    pub(super) fn app_card(
        &mut self,
        r: Rect,
        color: (u8, u8, u8),
        border: (u8, u8, u8),
        s: usize,
    ) {
        self.app_card_alpha(r, color, border, 255, s);
    }
    // ------------------------=
    // FUNC: app_card_alpha
    // DESC: Uses the approved panel artwork with caller-owned background transparency and an independently opaque edge.
    // ------------------=
    pub(super) fn app_card_alpha(&mut self, r: Rect, color: (u8, u8, u8),
        border: (u8, u8, u8), opacity: u8, s: usize) {
        // Legacy dark stroke colors are not atlas tint colors: subtracting
        // them from the silver reference crushes its antialiased rim to black.
        let border = crate::ui::panel_recipe::legacy_panel_edge(border,
            self.active_accent_surface(crate::ui::skin::AccentSurface::WindowOutline));
        self.precision_surface(r,crate::ui::panel_recipe::Surface::Panel,
            crate::ui::panel_recipe::Material{fill:color,edge:border,opacity,
                edge_opacity:255,focus:0,pressed:false,scale:s});
    }
    // ------------------------=
    // FUNC: window_substrate
    // DESC: Paints only the signed window background; the compositor exclusively owns its active or inactive frame.
    // ------------------=
    pub(super) fn window_substrate(&mut self, rect: Rect,
        mut material: crate::ui::panel_recipe::Material, blur: u8) {
        if blur >= 2 && !self.fast_motion_frame
            && crate::ui::panel_recipe::surface_style(crate::ui::panel_recipe::Surface::WindowFill).material<2 {
            let left = rect.x.max(0) as usize;
            let top = rect.y.max(0) as usize;
            let right = rect.right().max(0).min(self.width as i32) as usize;
            let bottom = rect.bottom().max(0).min(self.height as i32) as usize;
            if right > left && bottom > top {
                self.blur_framebuffer_region(left, top, right - left, bottom - top, blur as usize);
            }
        }
        material.edge_opacity = 0;
        self.precision_surface(rect, crate::ui::panel_recipe::Surface::WindowFill, material);
    }
    // ------------------------=
    // FUNC: app_symbol
    // DESC: Draws the kit's small functional line icons using the native vector primitive family.
    // ------------------=
    pub(super) fn app_symbol(&mut self, r: Rect, symbol: u8, color: (u8, u8, u8), s: usize) {
        let x = r.x + r.width as i32 / 2;
        let y = r.y + r.height as i32 / 2;
        let k = s as i32;
        let lines: &[(i32, i32, i32, i32)] = match symbol {
            b'x' => &[(-5, -5, 5, 5), (-5, 5, 5, -5)],
            b'+' => &[(-5, 0, 5, 0), (0, -5, 0, 5)],
            b'^' => &[(0, 7, 0, -7), (-5, -2, 0, -7), (0, -7, 5, -2)],
            b'v' => &[(0, -7, 0, 7), (-5, 2, 0, 7), (0, 7, 5, 2)],
            b'-' => &[(-5, 0, 5, 0)],
            b'm' => &[
                (-5, -5, 5, -5),
                (5, -5, 5, 5),
                (5, 5, -5, 5),
                (-5, 5, -5, -5),
            ],
            b'd' => &[
                (-5, -7, 1, -7),
                (1, -7, 5, -3),
                (5, -3, 5, 7),
                (5, 7, -5, 7),
                (-5, 7, -5, -7),
                (1, -7, 1, -3),
                (1, -3, 5, -3),
                (-2, 1, 2, 1),
                (-2, 4, 2, 4),
            ],
            _ => &[],
        };
        for &(a, b, c, d) in lines {
            for offset in 0..s as i32 {
                self.line(
                    x + a * k + offset,
                    y + b * k,
                    x + c * k + offset,
                    y + d * k,
                    color.0,
                    color.1,
                    color.2,
                );
            }
        }
    }
    // ------------------------=
    // FUNC: app_ai_mark
    // DESC: Extends the native icon family with the reference's luminous four-point assistant mark.
    // ------------------=
    pub(super) fn app_ai_mark(&mut self, r: Rect) {
        let cx = r.x + r.width as i32 / 2;
        let cy = r.y + r.height as i32 / 2;
        let radius = (r.width.min(r.height) as i32 / 2).max(1);
        for y in -radius..=radius {
            for x in -radius..=radius {
                let distance = x * x + y * y;
                if distance < radius * radius {
                    let glow = ((radius * radius - distance) * 65 / (radius * radius)) as u8;
                    self.blend_color(cx + x, cy + y, 34, 211, 238, glow);
                }
                let ax = x.abs();
                let ay = y.abs();
                let arm = (radius - ax - ay).max(0);
                if arm > 0 && ax * ay * 7 < radius * radius / 2 {
                    self.blend_color(
                        cx + x,
                        cy + y,
                        150,
                        239,
                        255,
                        (arm * 255 / (radius / 3).max(1)).min(255) as u8,
                    );
                }
            }
        }
    }
    // ------------------------=
    // FUNC: app_button_surface
    // DESC: Uses the shared glossy button artwork for every native action without borrowing field or panel geometry.
    // ------------------=
    pub(super) fn app_button_surface(&mut self, r: Rect, primary: bool, focus: u8, pressed: bool, scale: usize) {
        use crate::ui::panel_recipe::{Material,Surface};
        let interaction=crate::ui::app_launcher::window_controls::state(r);
        let focus=if interaction!=0 {255}else{focus};
        let pressed=pressed || interaction==2;
        let colors=crate::ui::skin::kit_tokens::runtime_colors();
        let rgb=|v:u32|((v>>16)as u8,(v>>8)as u8,v as u8);
        self.precision_surface(r,if primary {Surface::Primary}else{Surface::Secondary},
            Material{fill:rgb(colors[if primary{6}else{1}]),edge:rgb(colors[3]),
                opacity:255,edge_opacity:255,focus,pressed,scale});
    }
    // ------------------------=
    // FUNC: app_button
    // DESC: Centers an enabled action in a consistently padded 32 px kit button.
    // ------------------=
    pub(super) fn app_button(&mut self, r: Rect, label: &[u8], primary: bool, s: usize) {
        self.app_button_surface(r,primary,0,false,s);
        let w = self.app_text_width(label, true, s);
        let x = r.x + (r.width as usize).saturating_sub(w) as i32 / 2;
        self.app_label(
            Rect {
                x,
                width: w as u32,
                ..r
            },
            label,
            crate::ui::panel_recipe::button_caption(crate::ui::panel_recipe::surface_style(
                if primary {crate::ui::panel_recipe::Surface::Primary}else{crate::ui::panel_recipe::Surface::Secondary}),TEXT),
            true,
            s,
        );
    }
}
