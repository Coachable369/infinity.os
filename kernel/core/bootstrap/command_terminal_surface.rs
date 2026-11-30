//! Shared production terminal surface and fixed search controls.
use super::DisplayDevice;
use crate::ui::{command_terminal::{State,Layout},command_terminal_paint::{self as paint,Canvas},geometry::Rect,editor_tools::preferences::Preferences};
pub(super) struct Surface<'a>{pub(super) display:&'a mut DisplayDevice,pub(super) body:Rect,pub(super) opacity:u8}
impl Canvas for Surface<'_> {
    // ------------------------=
    // FUNC: fill
    // DESC: Blends only the terminal background; text and interaction feedback retain full contrast.
    // ------------------=
    fn fill(&mut self,r:Rect,c:(u8,u8,u8)) {
        if r==self.body&&self.display.recording_surface {
            if let Some(region)=self.display.clipped_render_region(r.x.max(0)as usize,r.y.max(0)as usize,r.width as usize,r.height as usize){
                for y in region.top..region.bottom{unsafe{core::ptr::write_bytes(self.display.buffer.add(y*self.display.stride+region.left),0,region.right-region.left);}}
            }
        }
        self.display.fill_rect_alpha(r.x.max(0)as usize,r.y.max(0)as usize,r.width as usize,r.height as usize,c.0,c.1,c.2,if r==self.body{self.opacity}else{255});}
    // ------------------------=
    // FUNC: rail
    // DESC: Uses the same rounded rail treatment as Settings.
    // ------------------=
    fn rail(&mut self,r:Rect,c:(u8,u8,u8)){self.display.fill_rounded_rect_alpha(r.x.max(0) as usize,r.y.max(0) as usize,r.width as usize,r.height as usize,r.width as usize/2,c.0,c.1,c.2,235);}
    // ------------------------=
    // FUNC: glyph
    // DESC: Draws packaged monospace raster pixels at their measured grid advance.
    // ------------------=
    fn glyph(&mut self,x:i32,y:i32,b:u8,scale:usize,p:Preferences,c:(u8,u8,u8)) {paint::raster_glyph(p,b,scale,|dx,dy,a|self.display.blend_color(x+dx as i32,y+dy as i32,c.0,c.1,c.2,a));}
}
impl DisplayDevice {
    // ------------------------=
    // FUNC: command_terminal_preferences
    // DESC: Renders saved preference controls from the same geometry used by native pointer dispatch.
    // ------------------=
    pub(super) fn command_terminal_preferences(&mut self,g:Layout,s:&State) {
            use core::fmt::Write;
            if s.menu!=crate::ui::command_terminal::Menu::None {
                let scale=g.scale;let (rect,_)=g.menu_rect(s);self.app_dropdown_panel(rect,scale);
                for i in 0..crate::ui::command_terminal::PREFERENCE_ROWS {let r=g.preference_row(s,i);
                    self.app_dropdown_row(r,i==s.menu_row,scale);
                    let mut b=StatusText{bytes:[0;128],len:0};
                    match i {
                        0=>{b.append(b"Font: ");b.append(crate::ui::editor_tools::preferences::FONTS[s.appearance.font as usize]);},
                        1=>{b.append(b"Size: ");b.append(crate::ui::editor_tools::preferences::SIZE_NAMES[s.appearance.size as usize]);},
                        2=>{b.append(b"Scheme: ");b.append(crate::ui::editor_tools::preferences::NAMES[s.appearance.scheme as usize]);},
                        3=>{if s.setting_edit&&s.menu_row==3{let _=write!(b,"Rows: [{}] Enter",s.setting_value);}else if s.row_override==0{b.append(b"Rows: Auto");}else{let _=write!(b,"Rows: {}",s.row_override);}},
                        4=>{if s.setting_edit&&s.menu_row==4{let _=write!(b,"Columns: [{}] Enter",s.setting_value);}else if s.column_override==0{b.append(b"Columns: Auto");}else{let _=write!(b,"Columns: {}",s.column_override);}},
                        5=>{let _=write!(b,"Opacity: {}%",(s.opacity as usize*100+127)/255);},
                        6=>{b.append(b"Background: ");b.append(crate::ui::command_terminal::BACKGROUNDS[s.background as usize].0);},
                        _=>b.append(b"Restore defaults"),
                    }self.app_menu_label(Rect{x:r.x+6*scale as i32,width:r.width.saturating_sub(12*scale as u32),..r},b.bytes(),(235,242,250),scale);
                }
            }
    }
    // ------------------------=
    // FUNC: command_terminal_search
    // DESC: Paints a persistent UIKit transcript search row using the pointer controller's exact targets.
    // ------------------=
    pub(super) fn command_terminal_search(&mut self,g:Layout,s:&State) {
        self.app_card(g.field,(9,21,34),(74,99,143),g.scale);
        let label=Rect{x:g.field.x+12*g.scale as i32,width:g.field.width.saturating_sub(24*g.scale as u32),..g.field};
        let clip=self.render_clip;
        self.intersect_render_clip(label.x.max(0)as usize,label.y.max(0)as usize,label.width as usize,label.height as usize);
        self.app_label(label,if s.query_length>0{&s.query[..s.query_length]}else{b"Find in transcript..."},
            if s.search{(242,246,252)}else{(153,179,204)},false,g.scale);
        if s.search {
            self.text_field_caret(label.x.max(0)as usize,label.y.max(0)as usize,label.height as usize,
                &s.query[..s.query_length],true,g.scale);
        }
        self.render_clip=clip;
        for (rect,text) in [(g.previous,b"<".as_slice()),(g.next,b">"),(g.close,b"x")] {
            self.app_button(rect,text,false,g.scale);
        }
    }
}

struct StatusText { bytes:[u8;128],len:usize }
impl StatusText {
    // ------------------------=
    // FUNC: append
    // DESC: Copies a bounded native preference label without allocation.
    // ------------------=
    fn append(&mut self,value:&[u8]) {let n=value.len().min(self.bytes.len()-self.len);self.bytes[self.len..self.len+n].copy_from_slice(&value[..n]);self.len+=n;}
    // ------------------------=
    // FUNC: bytes
    // DESC: Returns initialized label bytes only.
    // ------------------=
    fn bytes(&self)->&[u8] {&self.bytes[..self.len]}
}
impl core::fmt::Write for StatusText {
    // ------------------------=
    // FUNC: write_str
    // DESC: Appends the visible portion of a status message to its fixed buffer.
    // ------------------=
    fn write_str(&mut self,text:&str)->core::fmt::Result {
        let n=text.len().min(self.bytes.len()-self.len);
        self.bytes[self.len..self.len+n].copy_from_slice(&text.as_bytes()[..n]);self.len+=n;Ok(())
    }
}
impl DisplayDevice {
    // ------------------------=
    // FUNC: command_terminal_status
    // DESC: Shares actual grid and session status painting between Studio and the installed command window.
    // ------------------=
    pub(super) fn command_terminal_status(&mut self,g:Layout,s:&State) {
        use core::fmt::Write;
        let mut text=StatusText{bytes:[0;128],len:0};
        let _=write!(text,"{} columns x {} rows  |  {}",s.columns,s.rows,if s.remote{"SSH  Ctrl+] disconnect"}else{"Ctrl+, preferences"});
        if !s.notice.is_empty(){let _=write!(text," | {}",core::str::from_utf8(s.notice).unwrap_or(""));}
        let (r,gc,b)=s.background_color();
        self.fill_rect(g.status.x.max(0)as usize,g.status.y.max(0)as usize,g.status.width as usize,g.status.height as usize,r.saturating_add(20),gc.saturating_add(20),b.saturating_add(20));
        self.app_label(g.status,&text.bytes[..text.len],s.appearance.color(8),false,g.scale);
    }
}
