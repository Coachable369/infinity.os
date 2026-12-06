//! Transient desktop layers are composed only over a reconstructed scene region.
use super::*;
impl DisplayDevice {
    // ------------------------=
    // FUNC: overlay_intersects
    // DESC: Skips invisible transient layers before expensive artwork or content traversal.
    // ------------------=
    pub(super) fn overlay_intersects(&self, rect: crate::ui::geometry::Rect) -> bool {
        let left=rect.x.max(0) as usize;
        let top=rect.y.max(0) as usize;
        let right=rect.right().max(0) as usize;
        let bottom=rect.bottom().max(0) as usize;
        self.clipped_render_region(left,top,right.saturating_sub(left),bottom.saturating_sub(top)).is_some()
    }

    // ------------------------=
    // FUNC: desktop_transient_damage
    // DESC: Restores the full preview blur source only when real scene damage intersects its translucent sheet.
    // ------------------=
    pub(super) fn desktop_transient_damage(&self, damage: crate::ui::geometry::Rect) -> crate::ui::geometry::Rect {
        let preview=crate::ui::file_preview::current();
        let (opacity,blur)=self.active_background_effects();
        if preview.open && !preview.menu && !self.fast_motion_frame && opacity<100 && blur>=2
            && crate::ui::panel_recipe::surface_style(crate::ui::panel_recipe::Surface::WindowFill).material<2 {
            let overlap=preview.rect.intersection(damage);
            if overlap.width!=0 && overlap.height!=0 {return damage.union(preview.rect);}
        }
        damage
    }
    // ------------------------=
    // FUNC: desktop_transient_overlays_visible
    // DESC: Keeps saved-menu restoration from reusing pixels captured beneath a changed transient layer.
    // ------------------=
    pub(super) fn desktop_transient_overlays_visible(&self) -> bool {
        crate::ui::app_launcher::shortcuts::current().drag.is_some()
            || crate::ui::desktop_drag::current().is_some()
            || crate::ui::drop_compass::current().center.is_some()
            || crate::console::clipboard_menu::current().open
            || crate::ui::file_preview::current().open
    }
    // ------------------------=
    // FUNC: desktop_transient_overlays
    // DESC: Composes transient layers once in their established order under the scene's current damage clip.
    // ------------------=
    pub(super) fn desktop_transient_overlays(&mut self) {
        let shortcuts=crate::ui::app_launcher::shortcuts::current();
        if let Some((id,_,_,true))=shortcuts.drag {
            self.desktop_app_shortcut(id,
                self.width*shortcuts.drag_position()[0].clamp(0,1000) as usize/1000,
                self.height*shortcuts.drag_position()[1].clamp(0,1000) as usize/1000,
                shortcuts.positions[id]==[0,0]);
        }
        self.desktop_drag_overlay();
        self.drop_compass_overlay();
        self.clipboard_overlay();
        self.file_preview_overlay();
    }
    // ------------------------=
    // FUNC: clipboard_overlay
    // DESC: Paints native clipboard actions and bounded paged text using the shared menu surface.
    // ------------------=
    pub(super) fn clipboard_overlay(&mut self) {
        let menu=crate::console::clipboard_menu::current();if !menu.open {return;}
        if !self.overlay_intersects(menu.rect) {return;}
        let s=menu.scale;let x=menu.rect.x.max(0) as usize;let y=menu.rect.y.max(0) as usize;
        let w=menu.rect.width as usize;
        self.app_card_alpha(menu.rect,(5,18,31),(73,180,229),250,s);
        if !menu.viewer {
            for (row,label) in menu.labels().iter().enumerate() {
                let label=if row==6 && menu.target==crate::console::clipboard_menu::Target::Browser {b"Save image to Downloads" as &[u8]}else{*label};
                let top=y+(6+row*30)*s;
                if row==menu.row {self.fill_rounded_rect_alpha(x+5*s,top,w-10*s,30*s,4*s,20,66,91,255);}
                self.app_text(x+14*s,top+3*s,label,
                    if row==6 && !matches!(menu.target,crate::console::clipboard_menu::Target::Editor|crate::console::clipboard_menu::Target::Browser) {(83,111,132)}else{(215,231,241)},false,s);
            }
            return;
        }
        self.app_text(x+16*s,y+12*s,b"Visual Clipboard",(231,239,245),true,s);
        self.app_text(x+w.saturating_sub(58*s),y+12*s,b"Close",(100,215,245),false,s);
        self.fill_rounded_rect_alpha(x+16*s,y+48*s,w.saturating_sub(32*s),36*s,8*s,3,16,28,255);
        self.outline_rounded_rect(x+16*s,y+48*s,w.saturating_sub(32*s),36*s,8*s,54,204,237);
        self.app_label(crate::ui::geometry::Rect{x:(x+26*s) as i32,y:(y+54*s) as i32,width:w.saturating_sub(52*s) as u32,height:(24*s) as u32},
            if menu.query_length==0 {b"Type to search retained copies..."}else{&menu.query[..menu.query_length]},(190,214,230),false,s);
        for slot in 0..3 {
            let index=menu.row/3*3+slot;
            let Some(entry)=menu.entries.get(index).filter(|e|e.id!=0) else {continue;};
            let top=y+(100+slot*64)*s;
            self.app_card_alpha(crate::ui::geometry::Rect{x:(x+16*s) as i32,y:top as i32,
                width:(184*s) as u32,height:(56*s) as u32},(12,37,54),
                if index==menu.row {(54,204,237)}else{(39,71,89)},245,s);
            let mut label=entry.bytes;for c in &mut label {if c.is_ascii_control(){*c=b' ';}}
            self.app_label(crate::ui::geometry::Rect{x:(x+26*s) as i32,y:(top+6*s) as i32,width:(164*s) as u32,height:(24*s) as u32},&label[..entry.length],(223,237,245),false,s);
            self.app_text(x+26*s,top+30*s,b"Text  /  this session",(147,182,200),false,s);
        }
        self.app_text(x+220*s,y+100*s,if menu.selected_id==0 {b"No retained copies"}else{b"Text preview"},(223,237,245),true,s);
        let start=(menu.page*192).min(menu.length);let end=(start+192).min(menu.length);
        for (row,line) in menu.bytes[start..end].chunks(32).enumerate() {
            let mut label=[b' ';32];for (n,&c) in line.iter().enumerate() {label[n]=if c.is_ascii_control(){b' '}else{c};}
            self.app_label(crate::ui::geometry::Rect{x:(x+220*s) as i32,y:(y+(128+row*24)*s) as i32,width:w.saturating_sub(236*s) as u32,height:(24*s) as u32},&label[..line.len()],(190,214,230),false,s);
        }
        self.app_text(x+220*s,y+280*s,b"Left / Right: preview pages",(147,182,200),false,s);
        for (i,label) in [b"Previous".as_slice(),b"Next",b"Copy",b"Paste",b"Remove",b"Clear all"].iter().enumerate() {
            let left=x+(16+i*80)*s;
            self.fill_rounded_rect_alpha(left,y+308*s,74*s,32*s,6*s,12,37,54,255);
            self.app_label(crate::ui::geometry::Rect{x:(left+4*s) as i32,y:(y+312*s) as i32,width:(66*s) as u32,height:(24*s) as u32},label,
                if i==3 && !menu.can_paste {(83,111,132)}else{(190,230,244)},false,s);
        }
    }
}
