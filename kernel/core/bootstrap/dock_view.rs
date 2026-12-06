//! The shared production dock surface: borderless frost and independently animated packaged icons.
use super::*;
use crate::ui::{desktop_template as layout,desktop_polish as polish,app_launcher::{self,shortcuts},geometry::Rect};
static mut FROST:crate::ui::dock_material::Backdrop=crate::ui::dock_material::Backdrop::new();
static mut GLASS:crate::ui::dock_material::SurfaceCache=crate::ui::dock_material::SurfaceCache::new();
impl DisplayDevice {
    // ------------------------=
    // FUNC: native_dock
    // DESC: Paints the approved borderless dock using the same compact slots as input and persistent customization.
    // ------------------=
    pub(crate) fn native_dock(&mut self,scale:usize,launcher_open:bool) {
        let panel=layout::dock_frame(self.width,self.height);
        let (x,y,w,h)=(panel.x.max(0) as usize,panel.y.max(0) as usize,panel.width as usize,panel.height as usize);
        if let Some(clip)=self.clipped_render_region(x,y,w,h) {
            let (opacity,blur)=self.active_background_effects();
            let material=crate::ui::dock_material::Material{primary:0x092a60,accent:0,opacity:opacity.min(82),blur:blur.max(16),scale,bgr:self.format!=0};
            let style=crate::ui::panel_recipe::SurfaceStyle{material:0,corners:2,radius:((h*32/100)/scale.max(1)).clamp(18,48) as u8,fill:None,border:None};
            let key=[x,y,w,h,material.opacity as usize,material.blur as usize,scale,self.format as usize];
            let full=clip.left==x&&clip.top==y&&clip.right==x+w&&clip.bottom==y+h;
            let cached=full && unsafe {(&mut *(&raw mut GLASS)).restore(
                core::slice::from_raw_parts_mut(self.buffer,self.stride*self.height),self.stride,key)};
            if !cached {
                unsafe {(&mut *(&raw mut FROST)).paint_styled_with_edge_opacity(
                    core::slice::from_raw_parts_mut(self.buffer,self.stride*self.height),self.stride,(x,y,w,h),
                    (clip.left,clip.top,clip.right,clip.bottom),material,0,style);}
                for py in clip.top..clip.bottom {for px in clip.left..clip.right {
                    let (r,g,b,a)=crate::ui::dock_material::frost_highlight(px-x,py-y,w,h,usize::from(style.radius)*scale);
                    let a=(u16::from(a)*u16::from(material.opacity)/82) as u8;
                    if a>0 {self.blend_color_unchecked(px,py,r,g,b,a);}
                }}
                if full {unsafe {(&mut *(&raw mut GLASS)).retain(
                    core::slice::from_raw_parts(self.buffer,self.stride*self.height),self.stride,key);}}
            }
            self.mark_dirty_rect(clip.left,clip.top,clip.right-clip.left,clip.bottom-clip.top);
        }
        let state=shortcuts::current();let (slots,n)=state.slots();
        let hovered=match polish::current(){polish::HoverTarget::Dock(i)=>Some(i),_=>None};
        let stack=crate::ui::desktop_stack::current();let widgets=crate::ui::desktop_widgets::current();
        for &slot in &slots[..n] {
            let Some(base)=layout::dock_item_bounds(slot,self.width,self.height) else{continue;};
            let r=polish::dock_icon_rect(slot,base);
            let pin=state.pinned(slot);
            if let Some(entry)=pin {
                self.launcher_icon((r.x+r.width as i32/2).max(0) as usize,(r.y+r.height as i32/2).max(0) as usize,entry.icon_role,r.width as usize);
            } else if let Some((e,t))=layout::dock_scene().and_then(|s|layout::element(s,73+slot as u8)).zip(layout::template()) {
                let rect=crate::ui::installer_layout::InstallerRect{left:r.x.max(0) as usize,top:r.y.max(0) as usize,width:r.width as usize,height:r.height as usize};
                if e.kind==2 {self.template_image_sampling(e.image_asset,t.asset(e.image_asset),rect,e.crop,
                    (255u16*e.opacity as u16/100) as u8,match e.image_fit {1=>false,2=>true,_=>crate::ui::installer_template::template_image_uses_aspect_fill(e.role)},true);}
                else {self.template_element_in_rect(e,t.asset(e.image_asset),None,rect);}
            } else if let Some(entry)=app_launcher::DESKTOP_DOCK_ENTRIES.get(slot) {
                let role=[25usize,2,26,28,23,27,17,10,19,57].get(entry.icon_kind).copied().unwrap_or(25);
                self.launcher_icon((r.x+r.width as i32/2).max(0) as usize,(r.y+r.height as i32/2).max(0) as usize,role,r.width as usize);
            }
            let active=slot==0 && launcher_open || pin.is_none() && polish::dock_running(slot,launcher_open,stack.visible,stack.settings_section,widgets.visible&2!=0);
            if active || hovered==Some(slot) || polish::pin_light(slot)>0 {
                let light=if hovered==Some(slot){170}else{100};
                self.fill_rounded_rect_alpha((base.x+base.width as i32/2-5*scale as i32).max(0) as usize,
                    (panel.bottom()-7*scale as i32).max(0) as usize,10*scale,2*scale,scale,133,213,255,light);
            }
            if hovered==Some(slot) {
                let label=pin.as_ref().map(|e|e.label()).unwrap_or(polish::dock_label(slot));
                let width=(self.ui_text_width(label,1)+16*scale).min(self.width);
                let x=(r.x.max(0) as usize+r.width as usize/2).saturating_sub(width/2).min(self.width.saturating_sub(width));
                let y=(panel.y.min(r.y).max(0) as usize).saturating_sub(32*scale);
                self.fill_rounded_rect_alpha(x,y,width,26*scale,8*scale,10,26,48,240);
                self.ui_text_centered_strong(x,width,y+4*scale,label,220,238,255,1);
            }
        }
    }
}
