//! Runtime compositor for the exact layer model saved by Installer Studio.

#[path = "reveal.rs"]
mod boot_reveal;
#[path = "login_wave_backdrop.rs"]
mod login_wave_backdrop;

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
use super::desktop::ONBOARDING_BMP;
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
use super::installer::{
    INSTALLER_MASTHEAD_BMP, INSTALLER_PROGRESS_HERO_BMP, INSTALLER_WELCOME_MASTHEAD_BMP,
};
use super::*;
use super::installer::{INSTALLER_FONT_CELL_HEIGHT, INSTALLER_FONT_NATIVE_SIZE_PX};
use crate::ui::installer_layout::{
    scale_template_rect, CONFIGURATION_TEMPLATE_BYTES, INSTALLER_TEMPLATE_BYTES,
};
use crate::ui::installer_template::{
    template_image_uses_aspect_fill, InstallerTemplate, InstallerTemplateElement,
    InstallerTemplateRole,
};

#[derive(Clone, Copy)]
pub(super) struct ConfigurationViewState<'a> {
    pub input: &'a [u8],
    pub masked: bool,
    pub validation_error: bool,
    pub network: Option<super::onboarding_network_view::NetworkViewState<'a>>,
}

#[cfg(any(feature="installer",studio_native_preview))]
pub(super) use super::installer_glass as glass;
#[cfg(any(feature="installer",studio_native_preview))]
pub(super) static INSTALL_PHASE:core::sync::atomic::AtomicUsize=core::sync::atomic::AtomicUsize::new(0);
#[cfg(any(feature="installer",studio_native_preview))]
pub(super) static INSTALL_DETAILS:core::sync::atomic::AtomicBool=core::sync::atomic::AtomicBool::new(false);

impl DisplayDevice {
    #[cfg(any(feature="installer",studio_native_preview))]
    // ------------------------=
    // FUNC: installer_effect_layer
    // DESC: Draws the bound circuit or live progress component at its authored position in the layer stack.
    // ------------------=
    fn installer_effect_layer(&mut self,e:InstallerTemplateElement<'_>,progress:Option<(usize,&[u8])>)->bool {
        let circuit=e.code_identifier==b"installerCircuitLight";
        if !circuit && e.code_identifier!=b"sapphireReadout" {return false;}
        let r=scale_template_rect(e.frame,self.width,self.height);
        let (mut x,mut y,mut right,mut bottom)=(r.left,r.top,r.right().min(self.width),r.bottom().min(self.height));
        if let Some(clip)=self.render_clip {x=x.max(clip.left);y=y.max(clip.top);right=right.min(clip.right);bottom=bottom.min(clip.bottom);}
        if x>=right || y>=bottom {return true;}
        let phase=INSTALL_PHASE.load(core::sync::atomic::Ordering::Relaxed);
        let alpha=(u16::from(e.opacity)*255/100) as u8;
        if circuit {
            let (l,t,h,v)=glass::TRACE;
            for py in y..bottom {for px in x..right {
                let light=glass::circuit_light(l+(px-r.left)*(h-l)/r.width,t+(py-r.top)*(v-t)/r.height,phase);
                if light!=0 {self.blend_color_unchecked(px,py,e.border[0],e.border[1],e.border[2],(u16::from(light)*u16::from(alpha)/255) as u8);}
            }}
        } else {
            let (percent,label)=progress.unwrap_or((0,e.text));
            glass::render_layer(glass::READOUT,(r.left,r.top,r.width,r.height),(x,y,right,bottom),percent,label,
                INSTALL_DETAILS.load(core::sync::atomic::Ordering::Relaxed),phase,
                |px,py,[r,g,b]|self.blend_color_unchecked(px,py,r,g,b,alpha));
        }
        self.mark_dirty_rect(x,y,right-x,bottom-y);
        true
    }

    // ------------------------=
    // FUNC: metric_ring
    // DESC: Draws a bounded annular metric against the UIKit track, with a fixed twelve-o'clock origin.
    // ------------------=
    pub(crate) fn metric_ring(&mut self,x:usize,y:usize,r:usize,value:u8,color:(u8,u8,u8)){
        let outer=r as i32;
        let stroke=(outer/5).max(2);
        let inner=(outer-stroke).max(0);
        let mid=(outer+inner)/2;
        let v=usize::from(value.min(100));
        let first=ARC_POINTS[v/2];
        let next=ARC_POINTS[(v.div_ceil(2)).min(50)];
        let end=((first.0 as i32+next.0 as i32)/2,(first.1 as i32+next.1 as i32)/2);
        let tip=(mid*end.0/1024,mid*end.1/1024);
        let cap=stroke*stroke/4;
        for dy in -outer..=outer {
            for dx in -outer..=outer {
                let distance=dx*dx+dy*dy;
                let border=(outer*outer-distance+outer).min(distance-inner*inner+inner);
                if border<=0 {continue;}
                let cross=dx*end.1-dy*end.0;
                let sector=if v<=50 {dx>=0 && cross>=0} else {dx>=0 || cross>=0};
                let rounded=(dx-tip.0).pow(2)+(dy-tip.1).pow(2)<=cap || dx*dx+(dy+mid).pow(2)<=cap;
                let (red,green,blue)=if v!=0 && (v==100 || sector || rounded) {color} else {(45,69,92)};
                let alpha=(border*255/(outer*2).max(1)).clamp(0,255) as u8;
                self.blend_color(x as i32+dx,y as i32+dy,red,green,blue,alpha);
            }
        }
    }
    // ------------------------=
    // FUNC: overview_charts
    // DESC: Pairs live eased percentages with large consistently scaled CPU and memory rings.
    // ------------------=
    pub(crate) fn overview_charts(&mut self,panel:crate::ui::geometry::Rect,readings:[u8;2]) {
        let width=panel.width as usize;
        let row=crate::ui::desktop_template::overview_chart_height(panel.width,self.height) as usize;
        if width<40 || row<32 { return; }
        let radius=(row*36/100).min(width/5);
        let y=panel.y.max(0) as usize+(self.height*54/1000)+radius;
        for (i,(label,color)) in [(b"CPU".as_slice(),(91,222,249)),(b"Memory".as_slice(),(184,157,255))].iter().enumerate(){
            let x=panel.x.max(0) as usize+width*(1+2*i)/4;
            let v=readings[i].min(100);
            self.metric_ring(x,y,radius,v,*color);
            let digits=[b'0'+v/100,b'0'+v/10%10,b'0'+v%10,b'%'];
            let start=if v==100{0}else if v>=10{1}else{2};
            let font=(radius*48/100).clamp(10,48);
            let text=&digits[start..];
            let bounds=crate::ui::geometry::Rect{x:(x-radius) as i32,y:(y-radius) as i32,width:(2*radius) as u32,height:(2*radius) as u32};
            let ink_y=self.template_centered_value_y(bounds,text,font).max(0) as usize;
            self.template_text(x-self.template_text_width(text,font,true)/2,ink_y,text,236,246,255,255,font,true);
            let caption=(radius*30/100).clamp(10,30);
            self.template_text(x-self.template_text_width(label,caption,false)/2,y+radius+2,label,208,221,236,255,caption,false);
        }
    }
    // ------------------------=
    // FUNC: widget_shadow
    // DESC: Draws the same downward soft shadow underneath a desktop widget at every density.
    // ------------------=
    pub(crate) fn widget_shadow(&mut self,r:crate::ui::geometry::Rect,scale:usize) {
        let scale=scale.max(1) as i32;
        for band in (1..=4).rev() {
            let spread=band*2*scale;
            let left=r.x-spread;
            let top=r.y+4*scale-spread;
            let right=r.right()+spread;
            let bottom=r.bottom()+4*scale+spread;
            if right<=0 || bottom<=0 {continue;}
            self.fill_rounded_rect_alpha(left.max(0) as usize,top.max(0) as usize,
                (right-left.max(0)) as usize,(bottom-top.max(0)) as usize,
                (12*scale+spread) as usize,2,6,12,16);
        }
    }

    // ------------------------=
    // FUNC: smoke_backdrop
    // DESC: Composites the shared neutral smoke material behind live controls.
    // ------------------=
    pub(crate) fn smoke_backdrop(&mut self,r:crate::ui::geometry::Rect,inset:usize) {
        self.smoke_backdrop_alpha(r,inset,255);
    }
    // ------------------------=
    // FUNC: smoke_backdrop_alpha
    // DESC: Applies the selected opacity to the smoke layer.
    // ------------------=
    fn smoke_backdrop_alpha(&mut self,r:crate::ui::geometry::Rect,inset:usize,alpha:u8) {
        let width=(r.width as usize).saturating_sub(inset*2);
        let height=(r.height as usize).saturating_sub(inset*2);
        self.paint_bitmap_alpha_fit_rect_opacity(include_bytes!("../../../assets/ui-design-kit/default/ai-smoke.bmp"),
            (r.x+inset as i32).max(0) as usize,(r.y+inset as i32).max(0) as usize,width,height,alpha);
    }
    // ------------------------=
    // FUNC: widget_grip
    // DESC: Paints the AI widget's six-dot grip at the same offset on every desktop widget.
    // ------------------=
    pub(crate) fn widget_grip(&mut self,left:usize,top:usize,scale:usize){
        for row in 0..3 { for col in 0..2 {
            self.fill_rect(left+(3+col*4)*scale,top+(17+row*4)*scale,scale,scale,120,191,226);
        }}
    }
    // ------------------------=
    // FUNC: restore_boot_template_region
    // DESC: Removes transient boot animation pixels by restoring the authored final scene within its exact damage rectangle.
    // ------------------=
    pub(crate) fn restore_boot_template_region(&mut self, bytes: &[u8], screen: u8,
        left: usize, top: usize, width: usize, height: usize) -> bool {
        let saved = self.render_clip;
        self.intersect_render_clip(left, top, width, height);
        let restored = self.boot_template_scene(bytes, screen, 100, b"", 2400);
        self.render_clip = saved;
        restored
    }

    // ------------------------=
    // FUNC: desktop_bound_surface
    // DESC: Paints a live widget control with its authored material, border, opacity and optional artwork.
    // ------------------=
    pub(crate) fn desktop_bound_surface(&mut self, role:u8, rect:crate::ui::geometry::Rect)->bool {
        let Some(mut e)=crate::ui::desktop_template::element(3,role) else{return false;};
        if e.hidden||e.opacity==0||rect.width==0||rect.height==0{return false;}
        let Some(t)=crate::ui::desktop_template::template() else{return false;};
        e.text=b"";
        if role==67 { e.fill[3]=e.fill[3].min(40); }
        self.template_element_in_rect(e,t.asset(e.image_asset),None,
            crate::ui::installer_layout::InstallerRect{left:rect.x.max(0)as usize,top:rect.y.max(0)as usize,
                width:rect.width as usize,height:rect.height as usize});
        true
    }
    // ------------------------=
    // FUNC: ai_widget_surface
    // DESC: Uses Weather coverage for factory galaxy glass while preserving explicit Studio surfaces without a smoke overlay.
    // ------------------=
    pub(crate) fn ai_widget_surface(&mut self,element:InstallerTemplateElement<'_>,image:Option<&[u8]>,r:crate::ui::geometry::Rect) {
        if element.hidden || element.opacity==0 || r.width==0 || r.height==0 {return;}
        if !crate::ui::widget_material::factory_ai_surface(element) {
            self.template_element_in_rect(element,image,None,crate::ui::installer_layout::InstallerRect{
                left:r.x.max(0)as usize,top:r.y.max(0)as usize,width:r.width as usize,height:r.height as usize});
            return;
        }
        let (left,top,width,height)=(r.x.max(0)as usize,r.y.max(0)as usize,r.width as usize,r.height as usize);
        let Some(clip)=self.clipped_render_region(left,top,width,height)else{return;};
        let art=crate::ui::widget_material::galaxy_art();
        let opacity=(u16::from(element.opacity)*255/100)as u8;
        for y in clip.top..clip.bottom {for x in clip.left..clip.right {
            let rgba=crate::ui::widget_material::galaxy_pixel(art,width,height,x-left,y-top,opacity);
            if rgba[3]!=0 {self.blend_color_unchecked(x,y,rgba[0],rgba[1],rgba[2],rgba[3]);}
        }}
        self.mark_dirty_rect(clip.left,clip.top,clip.right-clip.left,clip.bottom-clip.top);
    }

    // ------------------------=
    // FUNC: desktop_template_scene
    // DESC: Composes authored desktop layers using the production typography, image and glass painters, retaining native value bindings.
    // ------------------=
    pub(crate) fn desktop_template_scene(&mut self, bytes:&[u8], scene:u8, values:&[(u8,&[u8])],
        translation:Option<(i32,i32)>, wallpaper:bool, skip:&[u8])->bool {
        self.desktop_template_scene_with_ai_panel(bytes,scene,values,translation,wallpaper,skip,None)
    }
    // ------------------------=
    // FUNC: desktop_template_scene_with_ai_panel
    // DESC: Keeps the AI plate geometry stable during minimized and partial-damage rendering without reshaping other authored layers.
    // ------------------=
    pub(crate) fn desktop_template_scene_with_ai_panel(&mut self, bytes:&[u8], scene:u8, values:&[(u8,&[u8])],
        translation:Option<(i32,i32)>, wallpaper:bool, skip:&[u8], ai_panel:Option<crate::ui::geometry::Rect>)->bool {
        let template = if core::ptr::eq(bytes.as_ptr(),crate::ui::desktop_template::BYTES.as_ptr())
            && bytes.len()==crate::ui::desktop_template::BYTES.len() {
            crate::ui::desktop_template::template()
        } else {InstallerTemplate::parse_desktop(bytes).ok()};
        let Some(template)=template else{return false;};
        if Some(scene)==crate::ui::desktop_template::dock_scene() && template.elements(scene).is_some_and(|mut es|es.any(|e|e.role==72)) {
            self.native_dock(self.ui_scale(),false);return true;
        }
        let Some(count)=template.element_count(scene) else{return false;};
        for i in 0..count {
            let Some(mut e)=template.layer_at(scene,i) else{return false;};
            if e.hidden||e.opacity==0||skip.contains(&e.role)
                ||(!wallpaper&&e.role==InstallerTemplateRole::SceneBackground as u8){continue;}
            if let Some((_,value))=values.iter().find(|(role,_)|*role==e.role){e.text=value;}
            let offset = if e.role == InstallerTemplateRole::SceneBackground as u8 { None } else { translation };
            let mut r=if scene==2 { crate::ui::desktop_template::overview_layer(e,self.width,self.height,offset) }
                else { crate::ui::desktop_template::mapped(e,self.width,self.height,offset) };
            if scene==3 && e.role==2 {if let Some(panel)=ai_panel {r=panel;}}
            if scene==2 && (60..=64).contains(&e.role) {
                let pixels=e.font_size as usize*self.height/1000;
                let inset=r.width.saturating_sub(self.template_text_width(e.text,pixels,false) as u32);
                r.x+=inset as i32;
                r.width-=inset;
            }
            if scene==2 && e.role==5 {
                if let Some(panel)=crate::ui::desktop_template::bounds(2,2,self.width,self.height) {
                    let right=panel.right()+translation.unwrap_or((0,0)).0;
                    let width=(right-r.x-(r.x-panel.x-translation.unwrap_or((0,0)).0)).max(0) as usize;
                    self.fill_rect_alpha(r.x.max(0) as usize,(r.y-6).max(0) as usize,width,1,110,151,188,60);
                }
            }
            if matches!(scene,2|3) && e.role==2 { e.opacity=crate::ui::desktop_widgets::current().material_alpha((scene-2) as usize,e.opacity); }
            if wallpaper && matches!(scene,2|3) && e.role==2 {self.widget_shadow(r,self.ui_scale());}
            let old=self.render_clip;
            self.intersect_render_clip(r.x.max(0)as usize,r.y.max(0)as usize,r.width as usize,r.height as usize);
            if scene==3 && e.role==2 {
                self.ai_widget_surface(e,template.asset(e.image_asset),r);
            } else if e.role==InstallerTemplateRole::LauncherClose as u8 {
                self.kit_close_control(r);
            } else {self.template_element_in_rect(e,template.asset(e.image_asset),None,
                crate::ui::installer_layout::InstallerRect{left:r.x.max(0)as usize,top:r.y.max(0)as usize,width:r.width as usize,height:r.height as usize});}
            if scene==2 && e.role==2 {self.smoke_backdrop_alpha(r,8,crate::ui::desktop_widgets::current().material_alpha(0,255));}
            self.render_clip=old;
        }
        true
    }
    // ------------------------=
    // FUNC: login_template_scene
    // DESC: Shares authored authentication pixels between Studio and the OS while keeping credentials masked and identity native.
    // ------------------=
    pub(crate) fn login_template_scene(&mut self, bytes: &[u8], account: &[u8], input: &[u8], focus: usize) -> bool {
        self.login_template_scene_motion(bytes, account, input, focus, None)
    }

    // ------------------------=
    // FUNC: login_template_scene_motion
    // DESC: Preserves the authored layer stack while binding the animated hero to the native authentication timeline.
    // ------------------=
    pub(super) fn login_template_scene_motion(&mut self, bytes: &[u8], account: &[u8], input: &[u8], focus: usize,
        motion: Option<crate::ui::authentication_motion::Presentation>) -> bool {
        let Ok(template) = InstallerTemplate::parse_login(bytes) else { return false; };
        let Some(count) = template.element_count(1) else { return false; };
        let voice_frame=crate::ui::login_voice_feedback::current();
        if self.render_clip.is_none() {super::login_voice_view::invalidate();}
        for index in 0..count {
            let Some(mut element) = template.layer_at(1, index) else { return false; };
            if element.hidden || element.opacity == 0 { continue; }
            // The independently animated hero also needs the exact static
            // wallpaper. Do not decode/scale that image on every hero frame.
            // Only reuse when it is the first layer, so lower authored layers
            // can never be accidentally restored over or counted twice.
            if index == 0
                && element.role == InstallerTemplateRole::SceneBackground as u8
                && login_wave_backdrop::restore(self, bytes) {
                self.login_circuit_layer(&template);
                continue;
            }
            let action = crate::ui::installer_template::login_action(&element);
            if action == Some(0) { element.text = account; }
            if element.role == InstallerTemplateRole::ProgressHero as u8 {
                self.login_motion_layer(element, template.asset(element.image_asset), motion.unwrap_or_else(||
                    crate::ui::authentication_motion::presentation_at(0)));
            } else if action == Some(1) {
                let rect = scale_template_rect(element.frame, self.width, self.height);
                self.onboarding_input_field_with_element(Some(element), rect.left, rect.top, rect.width, rect.height,
                    input, true, focus == 1, b"Password");
            } else if element.kind == 3 {
                self.configuration_template_text_layer(element);
            } else if matches!(element.kind, 1 | 4 | 5) {
                // Reuse the shared glass renderer and its native primary/secondary states.
                let rect=scale_template_rect(element.frame,self.width,self.height);
                let covered=(index+1..count).filter_map(|i|template.layer_at(1,i))
                    .filter(|e|!e.hidden && e.opacity>0).any(|e| {
                        let above=scale_template_rect(e.frame,self.width,self.height);
                        rect.left<above.left+above.width && above.left<rect.left+rect.width
                            && rect.top<above.top+above.height && above.top<rect.top+rect.height
                    });
                if action!=Some(3) || element.kind!=5
                    || !self.login_voice_button(element,action==Some(focus),voice_frame,!covered) {
                    self.access_template_control_with_focus(element, None, (0, 0), Some(action == Some(focus)));
                }
            } else {
                self.template_element(element, template.asset(element.image_asset), None);
            }
            if element.role == InstallerTemplateRole::SceneBackground as u8 {
                login_wave_backdrop::capture(self,bytes);
                self.login_circuit_layer(&template);
            }
        }
        true
    }

    // ------------------------=
    // FUNC: login_circuit_layer
    // DESC: Use the configuration traces behind the login controls without sharing first-boot cache state.
    // ------------------=
    fn login_circuit_layer(&mut self, template: &InstallerTemplate<'_>) {
        let Some(panel) = template.element(1, InstallerTemplateRole::Console) else { return; };
        if panel.hidden || panel.opacity == 0 || self.height < 360 || self.width < 480 { return; }
        let card = scale_template_rect(panel.frame, self.width, self.height);
        let time = crate::ui::login_waves::current().time_ms;
        super::configuration_circuits::paint(self, card, u64::from(time), None);
    }

    // ------------------------=
    // FUNC: repaint_login_circuits
    // DESC: Restores exposed wallpaper only; never advances or repaints the independent success hero or controls.
    // ------------------=
    pub(super) fn repaint_login_circuits(&mut self) -> bool {
        let bytes = crate::ui::installer_layout::LOGIN_TEMPLATE_BYTES;
        let Ok(template) = InstallerTemplate::parse_login(bytes) else { return false; };
        let (regions, count) = crate::ui::installer_layout::login_circuit_regions(&template, self.width, self.height);
        let old = self.render_clip;
        for rect in &regions[..count] {
            self.render_clip = old;
            self.intersect_render_clip(rect.left, rect.top, rect.width, rect.height);
            if login_wave_backdrop::restore(self,bytes) {
                self.login_circuit_layer(&template);
            } else {
                self.login_template_scene_motion(bytes, b"", b"", usize::MAX, None);
            }
        }
        self.render_clip = old;
        true
    }

    // ------------------------=
    // FUNC: repaint_login_motion
    // DESC: Reconstructs only the authored animation region without restoring a different wallpaper or touching live credentials.
    // ------------------=
    pub(super) fn repaint_login_motion(&mut self, motion: crate::ui::authentication_motion::Presentation) -> bool {
        let bytes = crate::ui::installer_layout::LOGIN_TEMPLATE_BYTES;
        let Ok(template) = InstallerTemplate::parse_login(bytes) else { return false; };
        let (regions, count) = crate::ui::installer_layout::login_animation_regions(&template, self.width, self.height);
        let previous = self.render_clip;
        for region in &regions[..count] {
            self.render_clip = previous;
            self.intersect_render_clip(region.left, region.top, region.width, region.height);
            self.login_template_scene_motion(bytes, b"", b"", usize::MAX, Some(motion));
        }
        self.render_clip = previous;
        true
    }

    // ------------------------=
    // FUNC: login_motion_layer
    // DESC: Fits existing transparent orb, splash and ripple artwork into the editable animated-hero rectangle.
    // ------------------=
    fn login_motion_layer(&mut self, element: InstallerTemplateElement<'_>, orb: Option<&[u8]>, motion: crate::ui::authentication_motion::Presentation) {
        const AUTHENTICATION_ORB_BMP: &[u8] = include_bytes!("../../../assets/desktop/infinity-auth-success-orb-v1.bmp");
        const AUTHENTICATION_RIPPLE_BMP: &[u8] = include_bytes!("../../../assets/desktop/infinity-auth-success-ripple-v1.bmp");
        const AUTHENTICATION_SPLASH_BMP: &[u8] = include_bytes!("../../../assets/desktop/infinity-auth-success-splash-v1.bmp");
        let rect = scale_template_rect(element.frame, self.width, self.height);
        let previous = self.render_clip;
        self.intersect_render_clip(rect.left, rect.top, rect.width, rect.height);
        let center = rect.left + rect.width / 2;
        let water = rect.top + rect.height * 65 / 100;
        for (size, alpha) in [(motion.primary_ripple_scale, motion.primary_ripple_opacity),
                              (motion.secondary_ripple_scale, motion.secondary_ripple_opacity)] {
            let w = rect.width * 60 / 100 * size as usize / 1000;
            let h = rect.height * 36 / 100 * size as usize / 1000;
            self.paint_bitmap_alpha_fit_rect_opacity(AUTHENTICATION_RIPPLE_BMP,
                center.saturating_sub(w/2), water.saturating_sub(h/2), w.max(1), h.max(1),
                (alpha as u16 * element.opacity as u16 / 100) as u8);
        }
        let base = rect.height * 30 / 100;
        let w = base * motion.orb_width_per_mille as usize / 1000;
        let h = base * motion.orb_height_per_mille as usize / 1000;
        let y = water.saturating_sub((801usize.saturating_sub(motion.orb_y_per_mille as usize)) * rect.height / 500);
        self.paint_bitmap_alpha_fit_rect_opacity(orb.unwrap_or(AUTHENTICATION_ORB_BMP), center.saturating_sub(w/2), y.saturating_sub(h/2),
            w.max(1), h.max(1), (motion.orb_opacity as u16 * element.opacity as u16 / 100) as u8);
        let w = rect.width * 35 / 100 * motion.splash_scale as usize / 1000;
        let h = rect.height * 40 / 100 * motion.splash_scale as usize / 1000;
        self.paint_bitmap_alpha_fit_rect_opacity(AUTHENTICATION_SPLASH_BMP, center.saturating_sub(w/2), water.saturating_sub(h*3/5),
            w.max(1), h.max(1), (motion.splash_opacity as u16 * element.opacity as u16 / 100) as u8);
        self.render_clip = previous;
    }

    // ------------------------=
    // FUNC: access_template_panel_glow
    // DESC: Applies the native breathing rim with the authored panel's same geometry, colors and corner coverage.
    // ------------------=
    pub(super) fn access_template_panel_glow(&mut self,element:InstallerTemplateElement<'_>) {
        if element.hidden || element.opacity==0 {return;}
        use crate::ui::panel_recipe::{self,Surface,Material};
        let rect=scale_template_rect(element.frame,self.width,self.height);
        let edge_opacity=(u32::from(element.border[3])*u32::from(element.opacity)
            *u32::from(super::access_style::panel_motion().glow)/100/255)as u8;
        self.precision_surface_styled(crate::ui::geometry::Rect{x:rect.left as i32,y:rect.top as i32,
            width:rect.width as u32,height:rect.height as u32},Surface::Panel,
            Material{fill:(element.fill[0],element.fill[1],element.fill[2]),
                edge:(element.border[0],element.border[1],element.border[2]),opacity:0,edge_opacity,
                focus:255,pressed:false,scale:self.ui_scale()},
            panel_recipe::template_style(Surface::Panel,element.surface_material,element.corner_style,element.corner_radius));
    }
    // ------------------------=
    // FUNC: settings_template_surface
    // DESC: Applies saved surface colors, alpha, material and geometry to live Settings controls without changing their service-owned contents.
    // ------------------=
    pub(crate) fn settings_template_surface(&mut self, rect:crate::ui::geometry::Rect,
        element:Option<InstallerTemplateElement<'_>>, fallback:crate::ui::panel_recipe::Material) {
        use crate::ui::panel_recipe::{self,Surface};
        let mut material=fallback;
        let mut style=panel_recipe::surface_style(Surface::Panel);
        if let Some(element)=element {
            if element.hidden {return;}
            material.fill=(element.fill[0],element.fill[1],element.fill[2]);
            material.edge=(element.border[0],element.border[1],element.border[2]);
            material.opacity=(u16::from(element.fill[3])*u16::from(element.opacity)/100) as u8;
            material.edge_opacity=(u16::from(element.border[3])*u16::from(element.opacity)/100) as u8;
            style=panel_recipe::template_style(Surface::Panel,element.surface_material,element.corner_style,element.corner_radius);
        }
        self.precision_surface_styled(rect,Surface::Panel,material,style);
    }
    // ------------------------=
    // FUNC: installer_template_screen
    // DESC: Paints every visible installer layer in the editor's deterministic stacking order.
    // ------------------=
    pub(super) fn installer_template_screen(&mut self, screen: u8) -> bool {
        self.template_screen(INSTALLER_TEMPLATE_BYTES, screen, None, true, false, None, None)
    }

    // ------------------------=
    // FUNC: installer_template_screen_with_details
    // DESC: Substitutes live data at its saved layer position instead of drawing a second fixed-position overlay.
    // ------------------=
    pub(super) fn installer_template_screen_with_details(&mut self, screen: u8, details: &[u8]) -> bool {
        self.template_screen(INSTALLER_TEMPLATE_BYTES, screen, None, true, false, Some(details), None)
    }

    // ------------------------=
    // FUNC: installer_template_progress_screen
    // DESC: Composes saved Installing layers in order while substituting only the live progress value and status.
    // ------------------=
    pub(super) fn installer_template_progress_screen(&mut self, percent: usize, label: &[u8]) -> bool {
        self.template_screen(INSTALLER_TEMPLATE_BYTES, 8, None, true, false, None, Some((percent, label)))
    }

    // ------------------------=
    // FUNC: configuration_template_scene_data
    // DESC: Composes live first-boot values at their authored layer positions, including native input, network content and navigation.
    // ------------------=
    pub(super) fn configuration_template_scene_data(&mut self, bytes:&[u8], step:usize,
        focus:usize, state:ConfigurationViewState<'_>) -> bool {
        self.template_scene_data_with_state(bytes,step.saturating_add(1)as u8,
            Some((focus,true,None)),true,false,None,None,true,false,None,Some(state))
    }

    // ------------------------=
    // FUNC: installer_template_navigation
    // DESC: Repaints authored navigation layers while applying current focus and availability state.
    // ------------------=
    pub(super) fn installer_template_navigation(
        &mut self,
        screen: u8,
        focus: usize,
        has_primary: bool,
        cursor_x: i32,
        cursor_y: i32,
        pressed: bool,
    ) -> bool {
        let Ok(template) = crate::ui::installer_layout::bundled_installer_template() else { return false; };
        let previous = self.render_clip;
        for role in [InstallerTemplateRole::BackButton, InstallerTemplateRole::PrimaryButton] {
            let Some(element) = template.element(screen, role) else { continue; };
            let rect = scale_template_rect(element.frame, self.width, self.height);
            self.render_clip = previous;
            self.intersect_render_clip(rect.left, rect.top, rect.width, rect.height);
            // Restore the authored backdrop before compositing translucent states.
            // Repainting over the previous button accumulates its glow and caption.
            self.template_screen(INSTALLER_TEMPLATE_BYTES, screen,
                Some((focus, has_primary, Some((cursor_x, cursor_y, pressed)))),
                true, false, None, None);
        }
        self.render_clip = previous;
        true
    }

    // ------------------------=
    // FUNC: template_screen
    // DESC: Resolves and paints either a complete template scene or only its interactive navigation layers.
    // ------------------=
    fn template_screen(
        &mut self,
        bytes: &'static [u8],
        screen: u8,
        navigation: Option<(usize, bool, Option<(i32, i32, bool)>)>,
        full_scene: bool,
        skip_live_input: bool,
        live_details: Option<&[u8]>,
        progress: Option<(usize, &[u8])>,
    ) -> bool {
        self.template_scene_data(bytes,screen,navigation,full_scene,skip_live_input,live_details,progress,
            bytes.as_ptr()==CONFIGURATION_TEMPLATE_BYTES.as_ptr(),false)
    }

    // ------------------------=
    // FUNC: template_scene_data
    // DESC: Shares the production scene, native glyph and image composition path with validated unsaved Studio documents.
    // ------------------=
    pub(super) fn template_scene_data(&mut self,bytes:&[u8],screen:u8,
        navigation:Option<(usize,bool,Option<(i32,i32,bool)>)>,full_scene:bool,skip_live_input:bool,
        live_details:Option<&[u8]>,progress:Option<(usize,&[u8])>,configuration:bool,settings:bool)->bool {
        self.template_scene_data_with_date_time(bytes,screen,navigation,full_scene,skip_live_input,
            live_details,progress,configuration,settings,None)
    }

    // ------------------------=
    // FUNC: template_scene_data_with_date_time
    // DESC: Substitutes actual installer date/time state at each authored layer position while retaining the shared production compositor.
    // ------------------=
    pub(super) fn template_scene_data_with_date_time(&mut self,bytes:&[u8],screen:u8,
        navigation:Option<(usize,bool,Option<(i32,i32,bool)>)>,full_scene:bool,skip_live_input:bool,
        live_details:Option<&[u8]>,progress:Option<(usize,&[u8])>,configuration:bool,settings:bool,
        date_time:Option<(crate::storage::DateTimeConfiguration,usize)>)->bool {
        self.template_scene_data_with_state(bytes,screen,navigation,full_scene,skip_live_input,
            live_details,progress,configuration,settings,date_time,None)
    }

    // ------------------------=
    // FUNC: template_scene_data_with_state
    // DESC: Uses one deterministic layer walk for authored and service-owned pixels so later layers always retain their stacking order.
    // ------------------=
    fn template_scene_data_with_state(&mut self,bytes:&[u8],screen:u8,
        navigation:Option<(usize,bool,Option<(i32,i32,bool)>)>,full_scene:bool,skip_live_input:bool,
        live_details:Option<&[u8]>,progress:Option<(usize,&[u8])>,configuration:bool,settings:bool,
        date_time:Option<(crate::storage::DateTimeConfiguration,usize)>,
        configuration_state:Option<ConfigurationViewState<'_>>)->bool {
        let parsed=if settings {InstallerTemplate::parse_settings(bytes)}else{crate::ui::installer_layout::configuration_template(bytes)};
        let Ok(template) = parsed else {
            return false;
        };
        let Some(layers) = template.paint_order(screen) else {
            return false;
        };
        // V10 installer scenes own all background pixels, including when their
        // editable background image is hidden or removed. Never reveal a second
        // implicit brand image underneath transparent authored layers.
        if full_scene && !configuration && !settings && template.version >= 10 {
            self.fill_rect(0, 0, self.width, self.height, 0, 0, 0);
        }
        let mut progress_index=0usize;
        for element in layers {
            if element.hidden || element.opacity == 0 {
                continue;
            }
            // Detail-local children are painted only by the expanded Settings row.
            // A template-only view has no parent detail geometry to resolve them.
            if settings && crate::ui::installer_template::settings_row_child_role(element.role) {
                continue;
            }
            if full_scene
                && skip_live_input
                && element.role == InstallerTemplateRole::Input as u8
            {
                continue;
            }
            let is_navigation = element.role == InstallerTemplateRole::BackButton as u8
                || element.role == InstallerTemplateRole::PrimaryButton as u8
                || element.role == InstallerTemplateRole::Footer as u8;
            if full_scene || is_navigation {
                if let Some(state)=configuration_state {
                    if element.role==InstallerTemplateRole::Input as u8 {
                        let rect=scale_template_rect(element.frame,self.width,self.height);
                        let mut fields = state.input.splitn(2, |byte| *byte == 0);
                        let first = fields.next().unwrap_or_default();
                        self.onboarding_input_field_with_element(Some(element),rect.left,rect.top,rect.width,rect.height,
                            first,state.masked,navigation.is_some_and(|(focus,_,_)|focus==1),element.text);
                        let bottom = if state.masked {
                            let top = rect.top + crate::ui::system_layout::SystemLayout::password_confirmation_offset(rect.height);
                            self.onboarding_input_field_with_element(Some(element),rect.left,top,rect.width,rect.height,
                                fields.next().unwrap_or_default(),true,navigation.is_some_and(|(focus,_,_)|focus==2),b"Confirm password");
                            top + rect.height
                        } else { rect.bottom() };
                        if state.validation_error {
                            let color=super::access_style::semantic_color(11);
                            self.access_label((rect.left,bottom.saturating_add(8*self.ui_scale().max(1)),
                                rect.width,24*self.ui_scale().max(1)),
                                if state.masked && first.len()<8 {b"Use at least eight characters."}
                                else if state.masked {b"Check that both passwords match and try again."}
                                else {b"This field is required before continuing."},
                                14*self.ui_scale().max(1),color,false,false);
                        }
                        continue;
                    }
                }
                #[cfg(any(feature="installer",studio_native_preview))]
                if !configuration && !settings && self.installer_effect_layer(element,progress) {continue;}
                if element.kind == 6 {
                    let (percent, label) = progress.unwrap_or((0, element.text));
                    self.template_progress_control(
                        scale_template_rect(element.frame, self.width, self.height),
                        element.fill, element.border, element.opacity, element.corner_radius,
                        element.surface_material, element.corner_style, element.font_size, percent, label,
                    );
                    continue;
                }
                if element.role == InstallerTemplateRole::LiveDetails as u8 {
                    if let Some(text) = live_details {
                        self.template_element(InstallerTemplateElement { text, ..element }, None, navigation);
                    }
                    continue;
                }
                let image = if element.kind == 2 {
                    template.asset(element.image_asset)
                } else {
                    None
                };
                if let Some((value,part))=date_time {
                    if self.installer_date_time_element(element,image,navigation,value,part) {continue;}
                }
                if configuration
                    && matches!(element.kind, 1 | 4 | 5)
                {
                    let progress=(progress_index,screen.saturating_sub(1) as usize);
                    if element.role==InstallerTemplateRole::ProgressSegment as u8 {progress_index+=1;}
                    if configuration_state.is_some() && (2..=5).contains(&screen) && element.role == InstallerTemplateRole::PrimaryButton as u8 {
                        self.access_template_control_with_focus(element,navigation,progress,Some(navigation.is_some_and(|(focus,_,_)| focus == 3)));
                    } else { self.access_template_control(element, navigation, progress); }
                } else if configuration
                    && element.kind == 3
                {
                    self.configuration_template_text_layer(element);
                } else {
                    self.template_element(element, image, navigation);
                }
                if element.role==InstallerTemplateRole::Content as u8 {
                    if let Some(state)=configuration_state {
                        if let Some(network)=state.network {
                            let frames=core::array::from_fn(|index|
                                crate::ui::installer_layout::configuration_network_row_rect_in(&template,index,self.width,self.height));
                            self.onboarding_network_rows_from_state((0,0,0),frames,
                                navigation.map(|(focus,_,_)|focus).unwrap_or(0),state.validation_error,network);
                        }
                    }
                }
            }
        }
        if configuration_state.is_some() {
            self.configuration_circuits(&template,screen);
        }
        true
    }

    // ------------------------=
    // FUNC: configuration_template_text_layer
    // DESC: Uses the authored Inter typography and fits only single-line-height titles so responsive aspect ratios cannot hide their final words.
    // ------------------=
    fn configuration_template_text_layer(&mut self, element: InstallerTemplateElement<'_>) {
        self.with_template_typography(element, |display| display.configuration_template_text_layer_styled(element));
    }

    // ------------------------=
    // FUNC: configuration_template_text_layer_styled
    // DESC: Measures and paints configured text using its scoped native typography.
    // ------------------=
    fn configuration_template_text_layer_styled(&mut self, element: InstallerTemplateElement<'_>) {
        let rect = scale_template_rect(element.frame, self.width, self.height);
        let strong = element.role == InstallerTemplateRole::Title as u8;
        let mut pixels = (element.font_size as usize * self.height / 1000).max(6);
        let line_height = FontSize::new(INSTALLER_FONT_NATIVE_SIZE_PX, pixels)
            .scale_usize(INSTALLER_FONT_CELL_HEIGHT);
        let line_advance = FontSize::new(INSTALLER_FONT_NATIVE_SIZE_PX, pixels)
            .scale_usize(INSTALLER_FONT_CELL_HEIGHT + 4);
        if strong && !element.text.contains(&b'\n') && rect.height < line_height + line_advance {
            while pixels > 6 && self.access_text_width(element.text, pixels, strong) > rect.width {
                pixels -= 1;
            }
        }
        let previous_clip = self.render_clip;
        self.intersect_render_clip(rect.left, rect.top, rect.width, rect.height);
        self.access_text_wrapped(rect.left, rect.top, rect.width, element.text,
            element.fill[0], element.fill[1], element.fill[2],
            (element.fill[3] as u16 * element.opacity as u16 / 100) as u8, pixels, strong);
        self.render_clip = previous_clip;
    }

    // ------------------------=
    // FUNC: access_template_control
    // DESC: Renders saved configuration controls with the approved Access gradient, focus easing and subpixel edges.
    // ------------------=
    pub(super) fn access_template_control(&mut self, element: InstallerTemplateElement<'_>,
        navigation: Option<(usize, bool, Option<(i32, i32, bool)>)>, progress:(usize,usize)) {
        self.access_template_control_with_focus(element, navigation, progress, None);
    }

    // ------------------------=
    // FUNC: access_template_control_with_focus
    // DESC: Shares the native control painter while allowing authentication's typed action focus without changing button styles.
    // ------------------=
    pub(super) fn access_template_control_with_focus(&mut self, element: InstallerTemplateElement<'_>,
        navigation: Option<(usize, bool, Option<(i32, i32, bool)>)>, progress:(usize,usize), focus_override: Option<bool>) {
        self.with_template_typography(element, |display| display.access_template_control_styled(element, navigation, progress, focus_override));
    }

    // ------------------------=
    // FUNC: access_template_control_styled
    // DESC: Paints an access control with the selected caption typography scoped to this layer.
    // ------------------=
    fn access_template_control_styled(&mut self, element: InstallerTemplateElement<'_>,
        navigation: Option<(usize, bool, Option<(i32, i32, bool)>)>, progress:(usize,usize), focus_override: Option<bool>) {
        use super::access_style as palette;
        use crate::ui::panel_recipe::Surface;
        let rect=scale_template_rect(element.frame,self.width,self.height);
        let focused=focus_override.unwrap_or_else(|| navigation.is_some_and(|(focus,_,_)|
            (element.role==InstallerTemplateRole::BackButton as u8 && focus==0)
            || (element.role==InstallerTemplateRole::PrimaryButton as u8 && focus==1)
            || (element.role==InstallerTemplateRole::Input as u8 && focus==1)));
        let fill=(element.fill[0],element.fill[1],element.fill[2]);
        let border=(element.border[0],element.border[1],element.border[2]);
        let opacity=(element.fill[3] as u16*element.opacity as u16/100) as u8;
        let border_opacity=(element.border[3] as u16*element.opacity as u16/100) as u8;
        let text_opacity=(u16::from(element.caption_color[3])*u16::from(element.opacity)/100) as u8;
        if element.role==InstallerTemplateRole::ProgressSegment as u8 {
            let current=progress.0<=progress.1;
            let kind=if current {Surface::Current}else{Surface::Inactive};
            let style=crate::ui::panel_recipe::template_style(kind,element.surface_material,element.corner_style,element.corner_radius);
            // Authored circular artwork is aspect-fit; explicit geometry consumes
            // the complete saved box instead of forcing a square silhouette.
            let (left,width,height)=if style.corners==0 {
                let size=rect.height.min(rect.width);
                (rect.left+(rect.width-size)/2,size,size)
            }else{(rect.left,rect.width,rect.height)};
            self.precision_surface_styled(crate::ui::geometry::Rect{x:left as i32,y:rect.top as i32,
                width:width as u32,height:height as u32},kind,crate::ui::panel_recipe::Material{
                    fill,edge:border,opacity,edge_opacity:border_opacity,focus:0,pressed:false,scale:self.ui_scale()},style);
            if progress.0<progress.1 {self.access_glyph(left+width/2,rect.top+height/2,15,width.min(height)*3/4,false);}
            return;
        }
        let kind=if element.kind==5 {
            if element.role==InstallerTemplateRole::PrimaryButton as u8 {Surface::Primary}else{Surface::Secondary}
        } else if element.role==InstallerTemplateRole::Input as u8 {Surface::Field}else{Surface::Panel};
        let style=crate::ui::panel_recipe::template_style(kind,element.surface_material,element.corner_style,element.corner_radius);
        let (opacity,border_opacity)=if element.kind==5 {
            crate::ui::panel_recipe::button_opacity(style,element.fill[3],element.border[3],element.opacity)
        }else{(opacity,border_opacity)};
        if element.role==InstallerTemplateRole::Console as u8 {
            self.access_frost_panel_styled(rect.left,rect.top,rect.width,rect.height,fill,border,opacity,border_opacity,style);
        } else if kind==Surface::Field {
            self.app_input_surface(crate::ui::geometry::Rect{x:rect.left as i32,y:rect.top as i32,width:rect.width as u32,height:rect.height as u32},focused,self.ui_scale());
        } else {
            self.precision_surface_styled(crate::ui::geometry::Rect{x:rect.left as i32,y:rect.top as i32,
                width:rect.width as u32,height:rect.height as u32},kind,crate::ui::panel_recipe::Material{
                    fill,edge:border,opacity,edge_opacity:border_opacity,
                    focus:if focused {palette::focus_amount()}else{0},
                    pressed:focused && palette::pressed(),scale:self.ui_scale()},style);
        }
        if element.kind==5 {
            let font=(element.font_size as usize*self.height/1000).max(6);
            let width=self.access_text_width(element.text,font,true);
            let previous=self.render_clip;
            self.intersect_render_clip(rect.left,rect.top,rect.width,rect.height);
            let caption=crate::ui::panel_recipe::button_caption(style,(element.caption_color[0],element.caption_color[1],element.caption_color[2]));
            let mut label_left = rect.left + rect.width.saturating_sub(width) / 2;
            if element.role == InstallerTemplateRole::LoginAccount as u8 && !element.text.is_empty() {
                let icon = (font * 3 / 2).min(rect.height / 2).min(rect.width / 4);
                let gap = font / 2;
                let left = rect.left + (rect.width.saturating_sub(icon + gap + width) / 2).max(gap);
                self.access_glyph(left + icon / 2, rect.top + rect.height / 2, 4, icon, focused);
                label_left = left + icon + gap;
            }
            self.access_text(label_left,
                rect.top+rect.height.saturating_sub(font*7/6)/2,
                element.text,caption.0,caption.1,caption.2,text_opacity,font,true);
            self.render_clip=previous;
        }
    }

    // ------------------------=
    // FUNC: template_element
    // DESC: Converts one saved layer into framebuffer pixels using its authored geometry and appearance.
    // ------------------=
    fn template_element(
        &mut self,
        element: InstallerTemplateElement<'_>,
        image: Option<&[u8]>,
        navigation: Option<(usize, bool, Option<(i32, i32, bool)>)>,
    ) {
        if element.role == InstallerTemplateRole::PrimaryButton as u8
            && navigation.is_some_and(|(_, available, _)| !available)
        {
            return;
        }
        let rect = scale_template_rect(element.frame, self.width, self.height);
        self.template_element_in_rect(element, image, navigation, rect);
    }

    // ------------------------=
    // FUNC: boot_template_scene
    // DESC: Composes editable boot layers with the same reveal timing, artwork, typography and progress in Studio and both native boot paths.
    // ------------------=
    pub(crate) fn boot_template_scene(&mut self, bytes: &[u8], screen: u8, percent: usize,
        label: &[u8], phase: usize) -> bool {
        let Ok(template) = InstallerTemplate::parse_boot(bytes) else { return false; };
        let Some(count) = template.element_count(screen) else { return false; };
        self.fill_rect(0,0,self.width,self.height,0,0,0);
        for index in 0..count {
            let Some(element) = template.layer_at(screen,index) else { return false; };
            if element.hidden || element.opacity == 0 { continue; }
            let rect=scale_template_rect(element.frame,self.width,self.height);
            if element.kind == 6 {
                self.template_progress_control(rect,element.fill,element.border,element.opacity,
                    element.corner_radius,element.surface_material,element.corner_style,element.font_size,
                    percent,if label.is_empty(){element.text}else{label});
            } else if element.role == InstallerTemplateRole::Masthead as u8 && element.kind == 2 && phase < 2400 {
                let saved=self.render_clip;
                for x in 0..rect.width {
                    self.render_clip=saved;
                    self.intersect_render_clip(rect.left+x,rect.top,1,rect.height);
                    let alpha=i64::from(boot_reveal::opacity(x,rect.width,phase,2400));
                    if alpha == 0 { continue; }
                    self.template_element_in_rect(InstallerTemplateElement{opacity:(i64::from(element.opacity)*alpha/255) as u8,..element},
                        template.asset(element.image_asset),None,rect);
                }
                self.render_clip=saved;
            } else {
                self.template_element_in_rect(element,template.asset(element.image_asset),None,rect);
            }
        }
        true
    }

    // ------------------------=
    // FUNC: template_element_in_rect
    // DESC: Paints an authored layer inside an explicitly mapped runtime rectangle.
    // ------------------=
    pub(crate) fn template_element_in_rect(
        &mut self,
        element: InstallerTemplateElement<'_>,
        image: Option<&[u8]>,
        navigation: Option<(usize, bool, Option<(i32, i32, bool)>)>,
        rect: crate::ui::installer_layout::InstallerRect,
    ) {
        self.with_template_typography(element, |display| display.template_element_in_rect_styled(element, image, navigation, rect));
    }

    // ------------------------=
    // FUNC: template_element_in_rect_styled
    // DESC: Composes a mapped element with native typography already scoped by its caller.
    // ------------------=
    fn template_element_in_rect_styled(&mut self, element: InstallerTemplateElement<'_>, image: Option<&[u8]>,
        navigation: Option<(usize, bool, Option<(i32, i32, bool)>)>, rect: crate::ui::installer_layout::InstallerRect) {
        let opacity = element.opacity as u16;
        let fill_alpha = (element.fill[3] as u16 * opacity / 100) as u8;
        let border_alpha = (element.border[3] as u16 * opacity / 100) as u8;
        let radius = (element.corner_radius as usize * self.height / 1000).max(1);
        match element.kind {
            1 | 4 => self.template_surface_layer(
                element,
                rect,
                radius,
                fill_alpha,
                border_alpha,
                navigation,
            ),
            2 => self.template_image(
                element.image_asset,
                image,
                rect,
                element.crop,
                (255u16 * element.opacity as u16 / 100) as u8,
                match element.image_fit {
                    1 => false,
                    2 => true,
                    _ => template_image_uses_aspect_fill(element.role),
                },
            ),
            3 => self.template_text_layer(element, rect),
            5 => self.template_button_layer(element, rect, navigation),
            6 => self.template_progress_control(
                rect,
                element.fill,
                element.border,
                element.opacity,
                element.corner_radius,
                element.surface_material,
                element.corner_style,
                element.font_size,
                42,
                element.text,
            ),
            _ => {}
        }
    }

    // ------------------------=
    // FUNC: template_surface_layer
    // DESC: Paints UIKit glass depth for panels, consoles, fields, selectors, and badges from authored colors.
    // ------------------=
    fn template_surface_layer(
        &mut self,
        element: InstallerTemplateElement<'_>,
        rect: crate::ui::installer_layout::InstallerRect,
        radius: usize,
        fill_alpha: u8,
        border_alpha: u8,
        navigation: Option<(usize, bool, Option<(i32, i32, bool)>)>,
    ) {
        if element.role == InstallerTemplateRole::ProgressSegment as u8 {
            if element.surface_material!=0 || element.corner_style!=0 {
                let kind=crate::ui::panel_recipe::Surface::Panel;
                self.precision_surface_styled(crate::ui::geometry::Rect{x:rect.left as i32,y:rect.top as i32,
                    width:rect.width as u32,height:rect.height as u32},kind,crate::ui::panel_recipe::Material{
                        fill:(element.fill[0],element.fill[1],element.fill[2]),
                        edge:(element.border[0],element.border[1],element.border[2]),
                        opacity:fill_alpha,edge_opacity:border_alpha,focus:0,pressed:false,scale:self.ui_scale()},
                    crate::ui::panel_recipe::template_style(kind,element.surface_material,element.corner_style,element.corner_radius));
                return;
            }
            let bar_height = (4 * self.height / 1000).max(2).min(rect.height);
            self.fill_rounded_rect_alpha(
                rect.left,
                rect.top + rect.height.saturating_sub(bar_height) / 2,
                rect.width,
                bar_height,
                radius.min(bar_height / 2),
                element.fill[0],
                element.fill[1],
                element.fill[2],
                fill_alpha,
            );
            return;
        }
        let focused = navigation.is_some_and(|(focus, _, _)| {
            element.role == InstallerTemplateRole::Input as u8 && focus >= 2
                || element.role == InstallerTemplateRole::DateField as u8 && focus==2
                || element.role == InstallerTemplateRole::TimeField as u8 && focus==3
                || element.role == InstallerTemplateRole::TimeZoneSelector as u8 && focus==4
        });
        let is_control = element.role == InstallerTemplateRole::Input as u8
            || element.role == InstallerTemplateRole::DateField as u8
            || element.role == InstallerTemplateRole::TimeField as u8
            || element.role == InstallerTemplateRole::TimeZoneSelector as u8
            || element.role == InstallerTemplateRole::OffsetBadge as u8;
        let kind=if is_control {crate::ui::panel_recipe::Surface::Field}else{crate::ui::panel_recipe::Surface::Panel};
        let style=crate::ui::panel_recipe::template_style(kind,element.surface_material,element.corner_style,element.corner_radius);
        if element.role==InstallerTemplateRole::Console as u8 {
            self.access_frost_panel_styled(rect.left,rect.top,rect.width,rect.height,
                (element.fill[0],element.fill[1],element.fill[2]),
                (element.border[0],element.border[1],element.border[2]),fill_alpha,border_alpha,style);
            return;
        }
        if element.role==InstallerTemplateRole::Input as u8 {
            self.app_input_surface(crate::ui::geometry::Rect{x:rect.left as i32,y:rect.top as i32,width:rect.width as u32,height:rect.height as u32},focused,self.ui_scale());
        }else{self.precision_surface_styled(crate::ui::geometry::Rect{x:rect.left as i32,y:rect.top as i32,
            width:rect.width as u32,height:rect.height as u32},
            kind,
            crate::ui::panel_recipe::Material{fill:(element.fill[0],element.fill[1],element.fill[2]),
                edge:(element.border[0],element.border[1],element.border[2]),opacity:fill_alpha,
                edge_opacity:border_alpha,focus:if focused {255}else{0},pressed:false,scale:self.ui_scale()},style);}
        if is_control && !element.text.is_empty() {
            let font_px = (element.font_size as usize * self.height / 1000).max(6);
            let text_height = (font_px * 7 / 6).max(1);
            self.template_text(
                rect.left + 16 * self.ui_scale().max(1),
                rect.top + rect.height.saturating_sub(text_height) / 2,
                element.text,
                if element.role == InstallerTemplateRole::Input as u8 {
                    119
                } else {
                    241
                },
                if element.role == InstallerTemplateRole::Input as u8 {
                    133
                } else {
                    245
                },
                if element.role == InstallerTemplateRole::Input as u8 {
                    149
                } else {
                    250
                },
                255,
                font_px,
                false,
            );
        }
    }

    // ------------------------=
    // FUNC: template_image
    // DESC: Resolves packaged editor image assets and paints them into their authored frame.
    // ------------------=
    pub(super) fn template_image(
        &mut self,
        name: &[u8],
        packaged: Option<&[u8]>,
        rect: crate::ui::installer_layout::InstallerRect,
        crop: [u8; 4],
        opacity: u8,
        aspect_fill: bool,
    ) {
        self.template_image_sampling(name,packaged,rect,crop,opacity,aspect_fill,false);
    }

    // ------------------------=
    // FUNC: template_image_sampling
    // DESC: Resolves the existing authored image and opts into dock-only smooth magnification.
    // ------------------=
    pub(crate) fn template_image_sampling(
        &mut self,
        name: &[u8],
        packaged: Option<&[u8]>,
        rect: crate::ui::installer_layout::InstallerRect,
        crop: [u8; 4],
        opacity: u8,
        aspect_fill: bool,
        magnify: bool,
    ) {
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        {
            #[cfg(studio_native_preview)]
            let packaged=crate::studio_native_render::asset_override(name).or(packaged);
            let bitmap = if let Some(bitmap) = packaged {
                bitmap
            } else if name.ends_with(b"infinity-installer-background-v2.png") {
                #[cfg(any(feature = "installer", studio_native_preview))]
                { include_bytes!("../../../assets/boot/infinity-installer-background-v2.bmp") }
                #[cfg(not(any(feature = "installer", studio_native_preview)))]
                { &[] }
            } else if name.ends_with(b"infinity-installer-masthead-v2.png") {
                INSTALLER_MASTHEAD_BMP
            } else if name.ends_with(b"infinity-installer-masthead-v1.png") {
                INSTALLER_WELCOME_MASTHEAD_BMP
            } else if name.ends_with(b"infinity-onboarding-wallpaper-v1.png") {
                include_bytes!("../../../assets/desktop/infinity-onboarding-wallpaper-v1.bmp")
            } else if name.ends_with(b"eclipse-access-wallpaper-v1.png") {
                ONBOARDING_BMP
            } else if name.ends_with(b"infinity-eclipse-header-v1.bmp") {
                super::bootstrap::SPLASH_BMP
            } else if name.ends_with(b"infinity-time-zone-map-v1.png") {
                super::installer::DATE_TIME_WORLD_BMP
            } else if name.ends_with(b"infinity-installer-progress-hero-v1.png") {
                INSTALLER_PROGRESS_HERO_BMP
            } else {
                &[]
            };
            if !bitmap.is_empty() {
                self.paint_bitmap_template_rect_sampling(
                    bitmap,
                    rect.left,
                    rect.top,
                    rect.width,
                    rect.height,
                    crop,
                    opacity,
                    aspect_fill,
                    magnify,
                );
            }
        }
    }

    // ------------------------=
    // FUNC: template_progress_control
    // DESC: Draws an authored UIKit progress control with a live label and percentage.
    // ------------------=
    pub(super) fn template_progress_control(
        &mut self,
        rect: crate::ui::installer_layout::InstallerRect,
        fill: [u8; 4],
        border: [u8; 4],
        opacity: u8,
        corner_radius: u8,
        surface_material: u8,
        corner_style: u8,
        font_size: u16,
        percent: usize,
        label: &[u8],
    ) {
        let previous_clip = self.render_clip;
        self.intersect_render_clip(rect.left, rect.top, rect.width, rect.height);
        let alpha = |value: u8| (value as u16 * opacity as u16 / 100) as u8;
        let inset = (18 * self.height / 1000).max(1).min(rect.width / 4);
        let pixels = (usize::from(font_size) * self.height / 1000).max(6);
        let gap = 14 * self.height / 1000;
        let track_height = (16 * self.height / 1000).max(1);
        let line_height = pixels * 28 / 24;
        let group_height = line_height + gap + track_height;
        let top = rect.top + rect.height.saturating_sub(group_height) / 2;
        let track_top = top + line_height + gap;
        let track_width = rect.width.saturating_sub(inset * 2);
        use crate::ui::{geometry::Rect, panel_recipe::{Material,Surface}};
        let material=Material{fill:super::access_style::SURFACE,edge:(border[0],border[1],border[2]),
            opacity:alpha(240),edge_opacity:alpha(border[3]),focus:0,pressed:false,scale:self.ui_scale()};
        self.precision_surface_styled(Rect{x:rect.left as i32,y:rect.top as i32,
            width:rect.width as u32,height:rect.height as u32},Surface::Panel,material,
            crate::ui::panel_recipe::template_style(Surface::Panel,surface_material,corner_style,corner_radius));
        let mut percent_text = [b'0'; 4];
        let value = percent.min(100);
        let digits = if value == 100 {
            percent_text[..3].copy_from_slice(b"100");
            3
        } else if value >= 10 {
            percent_text[0] += (value / 10) as u8;
            percent_text[1] += (value % 10) as u8;
            2
        } else {
            percent_text[0] += value as u8;
            1
        };
        percent_text[digits] = b'%';
        let percent_slice = &percent_text[..digits + 1];
        let percent_width = self.template_text_width(percent_slice, pixels, true);
        self.template_text(rect.left + rect.width.saturating_sub(inset + percent_width), top,
            percent_slice, fill[0], fill[1], fill[2], alpha(fill[3]), pixels, true);
        self.intersect_render_clip(rect.left + inset, top,
            track_width.saturating_sub(percent_width + inset), line_height);
        self.template_text(rect.left + inset, top, label, 241, 245, 250, alpha(255), pixels, true);
        self.render_clip = previous_clip;
        self.intersect_render_clip(rect.left, rect.top, rect.width, rect.height);
        let track=Rect{x:(rect.left+inset) as i32,y:track_top as i32,
            width:track_width as u32,height:track_height as u32};
        self.precision_surface_styled(track,Surface::Field,
            Material{fill:super::access_style::BACKGROUND,opacity:alpha(199),..material},
            crate::ui::panel_recipe::template_style(Surface::Field,surface_material,corner_style,corner_radius));
        self.precision_surface_styled(Rect{width:(track_width*value/100) as u32,..track},Surface::Primary,
            Material{fill:(fill[0],fill[1],fill[2]),opacity:alpha(fill[3]),..material},
            crate::ui::panel_recipe::template_style(Surface::Primary,surface_material,corner_style,corner_radius));
        self.render_clip = previous_clip;
    }

    // ------------------------=
    // FUNC: template_text_layer
    // DESC: Paints authored text, color, size, opacity, wrapping, and clipping within its saved frame.
    // ------------------=
    fn template_text_layer(
        &mut self,
        element: InstallerTemplateElement<'_>,
        rect: crate::ui::installer_layout::InstallerRect,
    ) {
        let alpha = (element.fill[3] as u16 * element.opacity as u16 / 100) as u8;
        let previous_clip = self.render_clip;
        self.intersect_render_clip(rect.left, rect.top, rect.width, rect.height);
        self.template_text_wrapped(
            rect.left,
            rect.top,
            rect.width,
            element.text,
            element.fill[0],
            element.fill[1],
            element.fill[2],
            alpha,
            element.font_size as usize * self.height / 1000,
            element.role == InstallerTemplateRole::Title as u8,
        );
        self.render_clip = previous_clip;
    }

    // ------------------------=
    // FUNC: template_button_layer
    // DESC: Paints an authored button and overlays its live focus state without changing saved styling.
    // ------------------=
    fn template_button_layer(
        &mut self,
        element: InstallerTemplateElement<'_>,
        rect: crate::ui::installer_layout::InstallerRect,
        navigation: Option<(usize, bool, Option<(i32, i32, bool)>)>,
    ) {
        let focused = navigation.is_some_and(|(focus, _, _)| {
            (element.role == InstallerTemplateRole::BackButton as u8 && focus == 0)
                || (element.role == InstallerTemplateRole::PrimaryButton as u8 && focus == 1)
        });
        let pointer = navigation.and_then(|(_, _, pointer)| pointer);
        let hovered = pointer.is_some_and(|(x, y, _)| {
            x >= element.frame.x as i32
                && x <= (element.frame.x + element.frame.width) as i32
                && y >= element.frame.y as i32
                && y <= (element.frame.y + element.frame.height) as i32
        });
        let depressed = pointer.is_some_and(|(_, _, is_pressed)| is_pressed) && hovered;
        let primary = element.role == InstallerTemplateRole::PrimaryButton as u8;
        self.paint_template_button_state(element, crate::ui::geometry::Rect {
            x: rect.left as i32, y: rect.top as i32,
            width: rect.width as u32, height: rect.height as u32,
        }, primary, focused || hovered, depressed);
    }

    // ------------------------=
    // FUNC: paint_template_button_state
    // DESC: Paints authored buttons through the same image-backed surface and native text renderer in screen and Settings contexts.
    // ------------------=
    pub(crate) fn paint_template_button_state(
        &mut self, element: InstallerTemplateElement<'_>, rect: crate::ui::geometry::Rect,
        primary: bool, focused: bool, depressed: bool,
    ) {
        self.with_template_typography(element, |display| display.paint_template_button_state_styled(element, rect, primary, focused, depressed));
    }

    // ------------------------=
    // FUNC: paint_template_button_state_styled
    // DESC: Paints the native button and centered caption with its authored font and coverage effects.
    // ------------------=
    fn paint_template_button_state_styled(&mut self, element: InstallerTemplateElement<'_>, rect: crate::ui::geometry::Rect,
        primary: bool, focused: bool, depressed: bool) {
        if element.hidden || element.opacity == 0 || rect.width == 0 || rect.height == 0 { return; }
        let previous_clip = self.render_clip;
        let visible = rect.intersection(crate::ui::geometry::Rect {
            x: 0, y: 0, width: self.width as u32, height: self.height as u32,
        });
        if visible.width == 0 || visible.height == 0 { return; }
        self.intersect_render_clip(visible.x as usize, visible.y as usize, visible.width as usize, visible.height as usize);
        let opacity = element.opacity as u16;
        use crate::ui::{geometry::Rect,panel_recipe::{Material,Surface}};
        let kind=if primary {Surface::Primary}else{Surface::Secondary};
        let style=crate::ui::panel_recipe::template_style(kind,element.surface_material,element.corner_style,element.corner_radius);
        let (button_fill,button_edge)=crate::ui::panel_recipe::button_opacity(style,element.fill[3],element.border[3],element.opacity);
        self.precision_surface_styled(Rect{..rect},
            kind,Material{
                fill:(element.fill[0],element.fill[1],element.fill[2]),
                edge:(element.border[0],element.border[1],element.border[2]),
                opacity:button_fill,edge_opacity:button_edge,
                focus:if focused {
                    if element.role==InstallerTemplateRole::SettingsRowAction as u8 {255}
                    else {super::access_style::focus_amount()}
                }else{0},
                pressed:depressed,scale:self.ui_scale()},style);
        let font_px = (element.font_size as usize * self.height / 1000).max(6);
        let text_width = self.template_text_width(element.text, font_px, true);
        let text_height = (font_px * 7 / 6).max(1);
        let text_left = i64::from(rect.x) + (rect.width as usize).saturating_sub(text_width) as i64 / 2;
        let text_top = i64::from(rect.y) + (rect.height as usize).saturating_sub(text_height) as i64 / 2
                + if depressed {
                    (2 * self.ui_scale().max(1)) as i64
                } else {
                    0
                };
        let caption=crate::ui::panel_recipe::button_caption(style,(element.caption_color[0],element.caption_color[1],element.caption_color[2]));
        // The text renderer takes unsigned origins; crop the left/top glyph runs through its signed-origin adapter.
        self.template_text_signed(
            text_left as i32,
            text_top as i32,
            element.text,
            caption.0, caption.1, caption.2,
            (u16::from(element.caption_color[3]) * opacity / 100) as u8,
            font_px,
            true,
        );
        self.render_clip = previous_clip;
    }
}

const ARC_POINTS:[(i16,i16);51]=[(0,-1024),(128,-1016),(255,-992),(377,-952),(493,-897),(602,-828),(701,-746),(789,-653),(865,-549),(927,-436),(974,-316),(1006,-192),(1022,-64),(1022,64),(1006,192),(974,316),(927,436),(865,549),(789,653),(701,746),(602,828),(493,897),(377,952),(255,992),(128,1016),(0,1024),(-128,1016),(-255,992),(-377,952),(-493,897),(-602,828),(-701,746),(-789,653),(-865,549),(-927,436),(-974,316),(-1006,192),(-1022,64),(-1022,-64),(-1006,-192),(-974,-316),(-927,-436),(-865,-549),(-789,-653),(-701,-746),(-602,-828),(-493,-897),(-377,-952),(-255,-992),(-128,-1016),(0,-1024)];
