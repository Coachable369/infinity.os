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
