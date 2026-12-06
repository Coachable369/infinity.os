//! Read-only quick look, using existing native glass, Inter and bitmap recipes.
use crate::ui::file_preview::{self as preview,Kind};
impl super::DisplayDevice {
    // ------------------------=
    // FUNC: file_preview_overlay
    // DESC: Paints the authenticated quick-look sheet with clipped text, aspect-fit images and a real scroll rail.
    // ------------------=
    pub(super) fn file_preview_overlay(&mut self) {
        let v=preview::current();if !v.open || !self.overlay_intersects(v.rect){return;}
        let x=v.rect.x.max(0) as usize;let y=v.rect.y.max(0) as usize;let w=v.rect.width as usize;let h=v.rect.height as usize;let s=v.scale;
        let primary=self.active_primary_rgb();let accent=self.active_accent_rgb();
        let (r,g,b)=((primary>>16) as u8,(primary>>8) as u8,primary as u8);
        let (ar,ag,ab)=((accent>>16) as u8,(accent>>8) as u8,accent as u8);
        if v.menu {self.app_card(v.rect,(r/2,g/2,b/2),(ar,ag,ab),s);
            self.app_text(x+16*s,y+8*s,b"Preview",(222,235,245),false,s);
            if crate::ui::user_wallpaper::image_path(&v.path[..v.path_len]){self.app_text(x+16*s,y+40*s,b"Set as desktop wallpaper...",(222,235,245),false,s);}return;}
        self.glass_window_substrate(v.rect,true);
        let mut title=v.rect;title.x+=20*s as i32;title.y+=16*s as i32;title.width=title.width.saturating_sub(80*s as u32);title.height=24*s as u32;
        let title=crate::ui::app_scene::geometry(b"files.preview.title",v.rect,s,title);
        self.app_label(title,crate::runtime::object_navigation::namespace_basename(&v.path[..v.path_len]),(232,241,250),true,s);
        let c=v.close_rect();let size=(26*s).min(c.width.min(c.height) as usize);
        self.window_control_state((c.x+(c.width as i32-size as i32)/2).max(0) as usize,
            (c.y+(c.height as i32-size as i32)/2).max(0) as usize,size,2,false,
            crate::ui::app_launcher::window_controls::state(c));
        self.fill_rect(x+16*s,y+48*s,w.saturating_sub(32*s),1,ar/2,ag/2,ab/2);
        let body=v.body();
        match v.kind {
            Kind::Png=>preview::png(|p,raw|{
                let w=body.width as usize;let h=body.height as usize;
                let (dw,dh)=if w*p.height<=h*p.width{(w,(w*p.height/p.width).max(1))}else{((h*p.width/p.height).max(1),h)};
                let left=body.x as usize+(w-dw)/2;let top=body.y as usize+(h-dh)/2;
                if let Some(region)=self.clipped_render_region(left,top,dw,dh) {
                    for y in region.top..region.bottom {for x in region.left..region.right {
                        if let Some([r,g,b,a])=p.rgba(raw,(x-left)*p.width/dw,(y-top)*p.height/dh) {
                            self.blend_color(x as i32,y as i32,r,g,b,a);
                        }
                    }}
                }
            }),
            Kind::Bitmap=>preview::content(|bytes|self.paint_bitmap_template_rect(bytes,body.x as usize,body.y as usize,body.width as usize,body.height as usize,[0,0,0,0],255,false)),
            Kind::Text|Kind::Directory=>{
                preview::content(|bytes|{preview::text_rows(bytes,v.columns(),|i,line|{
                    if i>=v.scroll && i<v.scroll+v.rows() {let row=crate::ui::geometry::Rect{x:body.x,y:body.y+((i-v.scroll)*24*s) as i32,width:body.width,height:(24*s) as u32};
                        self.app_label(row,line,(211,225,237),false,s);}
                });});
                if v.lines>v.rows() {let t=v.track();let thumb=v.thumb();let th=thumb.height as usize;let top=thumb.y as usize;
                    self.fill_rounded_rect_alpha(t.x as usize,t.y as usize,t.width as usize,t.height as usize,4*s,3,16,28,255);
                    self.fill_rounded_rect_alpha(t.x as usize,top,t.width as usize,th,4*s,ar,ag,ab,230);
                }
            },
            _=>{let message=match v.kind {Kind::TooLarge=>b"This file exceeds the 8 MiB preview limit.".as_slice(),Kind::Unavailable=>b"File unavailable or access denied.",_=>b"This document format has no native preview renderer yet."};
                self.app_label(body,message,(178,201,220),false,s);}
        }
        let footer=crate::ui::geometry::Rect{x:(x+20*s) as i32,y:(y+h.saturating_sub(30*s)) as i32,width:w.saturating_sub(40*s) as u32,height:(24*s) as u32};
        let footer=crate::ui::app_scene::geometry(b"files.preview.footer",v.rect,s,footer);
        self.app_label(footer,b"Read-only preview   /   Esc to close   /   Scroll to explore",(147,180,201),false,s);
        self.precision_window_frame(v.rect,true,s);
    }
}
