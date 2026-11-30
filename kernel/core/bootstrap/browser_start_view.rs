//! Shared native browser start page, text and artwork painter.
use super::DisplayDevice;
use infinity_browser_core::{Viewport, skin};
#[path = "../../ui/browser_glyphs.rs"]
mod glyph_artwork;
// ------------------------=
// FUNC: browser_font
// DESC: Selects an authored Inter atlas at native device size, avoiding rescaled installer glyphs.
// ------------------=
fn browser_font(pixels:usize)->(&'static [u8],&'static [u8],&'static [u8],usize) {
    macro_rules! face {($size:literal,$pixels:expr)=>{(
        include_bytes!(concat!("../../../assets/fonts/InfinityBrowser-Regular-",$size,".atlas")).as_slice(),
        include_bytes!(concat!("../../../assets/fonts/InfinityBrowser-Regular-",$size,".metrics")).as_slice(),
        include_bytes!(concat!("../../../assets/fonts/InfinityBrowser-Regular-",$size,".kern")).as_slice(),$pixels)}}
    match (pixels/14).clamp(1,4) {1=>face!("14",14),2=>face!("28",28),3=>face!("42",42),_=>face!("56",56)}
}

// ------------------------=
// FUNC: browser_text_width
// DESC: Measures the exact native Inter advances and kerning used by browser chrome painting.
// ------------------=
pub(super) fn browser_text_width(text:&[u8],pixels:usize)->usize {
    let (_,metrics,kern,_)=browser_font(pixels);let mut width=0usize;let mut previous=None;
    for &byte in text {if !(32..=126).contains(&byte) {previous=None;continue;}
        let index=(byte-32) as usize;
        if let Some(left)=previous {width=width.saturating_add_signed(kern[left*95+index] as isize-128);}
        width+=metrics[index] as usize;previous=Some(index);
    }width
}

impl DisplayDevice {
    // ------------------------=
    // FUNC: browser_authored_button
    // DESC: Paints optional Studio appearance using the control's live geometry and interaction state.
    // ------------------=
    fn browser_authored_button(&mut self, key: &[u8], r: Viewport, default_text: &[u8],
        default_surface: Option<bool>, hovered: bool, scale: usize) -> bool {
        let Some(style) = crate::ui::app_scene::appearance(key) else { return false };
        if r.x < 0 || r.y < 0 { return true; }
        let surface = match style.surface { 1 => Some(true), 2 => Some(false), _ => default_surface };
        if surface.is_some() || hovered {
            let state = if hovered { skin::Interaction::Hovered } else { skin::Interaction::Normal };
            self.browser_surface(r, skin::button(surface.unwrap_or(false), state));
        }
        let bounds = crate::ui::geometry::Rect { x:r.x, y:r.y, width:r.width, height:r.height };
        let color = if surface == Some(true) { (3,27,44) } else { (231,242,250) };
        self.authored_caption(bounds, &style, default_text, color, 14, scale, true);
        true
    }
    // ------------------------=
    // FUNC: browser_label_color
    // DESC: Uses the same authored Inter metrics for semantic welcome typography colors.
    // ------------------=
    pub(super) fn browser_label_color(&mut self,r:Viewport,text:&[u8],pixels:usize,center:bool,color:(u8,u8,u8)) {
        let mut label=[0u8;2048];
        let length=text.len().min(label.len()-3);
        label[..length].copy_from_slice(&text[..length]);
        let mut end=length;
        if browser_text_width(&label[..end],pixels)>r.width as usize {
            let dots=browser_text_width(b"...",pixels);
            if dots>r.width as usize {return;}
            let mut low=0;let mut high=end;
            while low<high {
                let middle=(low+high+1)/2;
                if browser_text_width(&label[..middle],pixels)+dots<=r.width as usize {low=middle;}else{high=middle-1;}
            }
            end=low;label[end..end+3].copy_from_slice(b"...");end+=3;
        }
        let width=browser_text_width(&label[..end],pixels);
        let mut x=r.x.max(0) as usize+if center {(r.width as usize).saturating_sub(width)/2}else{0};
        let (atlas,metrics,kern,size)=browser_font(pixels);let mut previous=None;
        for &byte in &label[..end] {if !(32..=126).contains(&byte) {previous=None;continue;}
            let index=(byte-32) as usize;
            if let Some(left)=previous {x=x.saturating_add_signed(kern[left*95+index] as isize-128);}
            for gy in 0..size+6 {for gx in 0..size {
                let alpha=atlas[gy*size*95+index*size+gx];
                if alpha!=0 {self.blend_color((x+gx) as i32,r.y+gy as i32,color.0,color.1,color.2,alpha);}
            }}
            x+=metrics[index] as usize;previous=Some(index);
        }
    }
    // ------------------------=
    // FUNC: browser_welcome
    // DESC: Renders the approved charcoal composition with real native controls and transparent hero artwork.
    // ------------------=
    pub(super) fn browser_welcome(&mut self,content:Viewport,scale:usize,focus:usize,scroll:u32) {
        let old_clip=self.render_clip;
        // A bounded scanline gradient keeps the native text crisp without a full-page bitmap.
        for y in 0..content.height {
            let shade=(y.min(520*scale as u32)*10/(520*scale as u32)) as u8;
            self.fill_rect(content.x as usize,content.y as usize+y as usize,content.width as usize,1,18-shade/2,31-shade/2,51-shade);
        }
        let Some(clip)=self.clipped_render_region(content.x.max(0) as usize,content.y.max(0) as usize,content.width as usize,content.height as usize) else {return;};
        self.render_clip=Some(clip);
        use crate::ui::browser_start::Element;
        let l=infinity_browser_core::welcome::Layout::new(content,scale as u32,scroll);
        for (index,(text,color)) in [(b"InfinityOS" as &[u8],(183,199,237)),
            (b"A more human",(241,245,255)),(b"browsing experience.",(223,232,255)),
            (b"Explore. Create. Stay in flow.",(160,181,220))].into_iter().enumerate() {
            let size=l.copy(index).1;
            let r=[Element::Brand,Element::Headline,Element::Continuation,Element::Description][index].placement(&l);
            if r.y>=content.y && r.y+r.height as i32<=content.y+content.height as i32 {self.browser_label_color(r,text,size*scale,false,color);}
        }
        let hero=Element::Hero.placement(&l);
        if let Some(bitmap)=crate::ui::bitmap::RuntimeBitmap::parse_authored_bgra(infinity_browser_core::welcome::HERO) {
            if let Some(placement)=bitmap.placement(hero.width as usize,hero.height as usize,[0;4],false) {
                let left=hero.x+placement.destination_left as i32;
                let top=hero.y+placement.destination_top as i32;
                // Sample only visible artwork, with the same premultiplied coverage
                // used by the reusable bitmap renderer and the pixel proof.
                let x0=(clip.left as i32-left).max(0) as usize;
                let y0=(clip.top as i32-top).max(0) as usize;
                let x1=(clip.right as i32-left).max(0) as usize;
                let y1=(clip.bottom as i32-top).max(0) as usize;
                for y in y0..y1.min(placement.destination_height) {
                    for x in x0..x1.min(placement.destination_width) {
                        let [r,g,b,a]=bitmap.filtered_rgba(placement,x,y);
                        if a!=0 {self.blend_color_unchecked((left+x as i32) as usize,(top+y as i32) as usize,r,g,b,a);}
                    }
                }
            }
        }
        for index in 0..2 {
            let r=[Element::Browse,Element::Settings][index].placement(&l);if r.y<content.y || r.y+r.height as i32>content.y+content.height as i32 {continue;}
            let key: &[u8] = if index == 0 { b"browser.start.browse" } else { b"browser.start.settings" };
            let label: &[u8] = if index == 0 { b"Start browsing" } else { b"Browser settings" };
            if !self.browser_authored_button(key, r, label, Some(index == 0), index == focus, scale) {
                self.browser_surface(r,skin::button(index==0,if index==focus {skin::Interaction::Hovered}else{skin::Interaction::Normal}));
                self.browser_label_color(Viewport{y:r.y+10*scale as i32,..r},if index==0 {b"Start browsing"}else{b"Browser settings"},14*scale,true,if index==0 {(3,27,44)}else{(231,242,250)});
            }
            if index==focus {self.outline_rounded_rect(r.x as usize,r.y as usize,r.width as usize,r.height as usize,8*scale,34,211,238);}
        }
        for (index,(title,detail)) in [(b"Continue browsing" as &[u8],b"Find open tabs in View." as &[u8]),
            (b"Your bookmarks",b"Save favorites with the star."),(b"Explore InfinityOS",b"Make it yours in Settings.")].into_iter().enumerate() {
            let r=Element::Card(index).placement(&l);if r.y<content.y || r.y+r.height as i32>content.y+content.height as i32 {continue;}
            self.fill_rounded_rect_alpha(r.x as usize,r.y as usize,r.width as usize,r.height as usize,12*scale,28,42,62,230);
            self.outline_rounded_rect(r.x as usize,r.y as usize,r.width as usize,r.height as usize,12*scale,57,77,106);
            let inset=if l.narrow {56}else{20}*scale as i32;
            let title_y=if l.narrow {14}else{66}*scale as i32;
            let text=Viewport{x:r.x+inset,y:r.y+title_y,width:r.width.saturating_sub(inset as u32+12*scale as u32),height:20*scale as u32};
            self.browser_label_color(text,title,14*scale,false,(241,245,255));
            self.browser_label_color(Viewport{y:text.y+24*scale as i32,..text},detail,14*scale,false,(166,186,222));
            let icon=Viewport{x:r.x+20*scale as i32,y:r.y+18*scale as i32,width:24*scale as u32,height:24*scale as u32};
            self.browser_glyph(icon,if index==0 {15}else if index==1 {16}else{10},true,scale);
        }
        let r=Element::Footer.placement(&l);
        if r.y>=content.y && r.y+r.height as i32<=content.y+content.height as i32 {
            self.browser_label_color(r,b"Infinity AI is one click away on the side of your window.",14*scale,false,(164,172,182));
        }
        self.render_clip=old_clip;
    }
    // ------------------------=
    // FUNC: browser_glyph
    // DESC: Paints the generated reusable browser glyph family with clipped alpha and no paint-time allocation.
    // ------------------=
    pub(super) fn browser_glyph(&mut self,r:Viewport,glyph:usize,enabled:bool,scale:usize) {
        let (left,top,size)=glyph_artwork::bounds(r.x,r.y,r.width,r.height,glyph,scale);
        for y in 0..size {for x in 0..size {
            let (red,green,blue,alpha)=glyph_artwork::pixel(glyph,size,x,y,enabled);
            let px=left+x as i32;let py=top+y as i32;
            if alpha!=0 && px>=0 && py>=0 {
                self.blend_color(px,py,red,green,blue,alpha);
            }
        }}
    }
    // ------------------------=
    // FUNC: browser_surface
    // DESC: Paints the shared gradient and soft border recipe at exact chrome geometry.
    // ------------------=
    pub(super) fn browser_surface(&mut self,r:Viewport,surface:skin::Surface) {
        let scale=(r.height/36).max(1);
        for y in 0..r.height {for x in 0..r.width {
            let (red,green,blue,alpha)=skin::surface_pixel(r.width,r.height,x,y,10*scale,surface);
            if alpha!=0 {self.blend_color(r.x+x as i32,r.y+y as i32,red,green,blue,alpha);}
        }}
    }
}

impl DisplayDevice {
    // ------------------------=
    // FUNC: browser_preferences
    // DESC: Draws the live preferences and their Studio preview with the same native controls.
    // ------------------=
    pub(super) fn browser_preferences(&mut self, content: Viewport, scale: usize, scroll: u32,
        settings: infinity_browser_core::settings::Settings, confirm: bool, focus: usize, notice: u8) {
            self.fill_rect(content.x as usize,content.y as usize,content.width as usize,content.height as usize,9,20,33);
            let visible=content;
            let content=Viewport{y:content.y-scroll as i32,..content};
            for (index,text) in [b"Browser settings" as &[u8], b"Search engine for the address bar",
                b"Show favorites bar", b"Saved favorites"].into_iter().enumerate() {
                let r=crate::ui::browser_settings::label(content,scale as u32,index);
                if r.y>=visible.y && r.y+r.height as i32<=visible.y+visible.height as i32 {self.browser_label_color(r,text,14*scale,false,(222,228,246));}
            }
            for index in 0..8 {
                let text:&[u8]=match index {0=>b"Fast Search",1=>b"DuckDuckGo",2=>b"Bing",
                    3=>if settings.favorites {b"On"}else{b"Off"},
                    4=>if confirm {b"Confirm clear"}else{b"Clear favorites"},5=>b"Restore defaults",7=>b"Google",_=>b"Back to page"};
                let r=crate::ui::browser_settings::control(content,scale as u32,index);
                if r.y<visible.y || r.y+r.height as i32>visible.y+visible.height as i32 {continue;}
                self.browser_surface(r,skin::button((index<3 && index==settings.search as usize) || (index==7 && settings.search==3) || index==3&&settings.favorites,skin::Interaction::Normal));
                self.browser_label_color(Viewport{y:r.y+9*scale as i32,..r},text,14*scale,true,(222,228,246));
                if index==focus {self.outline_rounded_rect(r.x.max(0) as usize,r.y.max(0) as usize,r.width as usize,r.height as usize,8,34,211,238);}
            }
            let note:&[u8]=match notice {1=>b"Saved to your profile.",2=>b"Could not load or save preferences. Check storage and retry.",
                _=>if confirm {b"Click Confirm clear to permanently remove your favorites."}else{b"Changes save automatically. Downloads always require your approval."}};
            let r=crate::ui::browser_settings::label(content,scale as u32,4);
            if r.y>=visible.y && r.y+r.height as i32<=visible.y+visible.height as i32 {self.browser_label_color(r,note,14*scale,false,(222,228,246));}
    }
}

impl DisplayDevice {
    // ------------------------=
    // FUNC: browser_navigation
    // DESC: Draws the live browser navigation controls and their Studio preview with shared geometry.
    // ------------------=
    pub(super) fn browser_navigation(&mut self,layout:&infinity_browser_core::layout::Layout,x:i32,y:i32,scale:usize,
        chrome_menu:u8,history:u32,welcome_open:bool,address_focused:bool,address_selected:bool,caret_visible:bool,
        text:&[u8],caret:usize) {
        let offset=|r:Viewport|Viewport{x:r.x+x,y:r.y+y,..r};
        for (r,name,id) in [(layout.file_menu,b"File" as &[u8],1),(layout.settings_menu,b"Settings" as &[u8],2),(layout.edit_menu,b"Edit" as &[u8],3),(layout.view_menu,b"View" as &[u8],4)] {
            let r=offset(r);
            let key: &[u8] = match id { 1 => b"browser.navigation.file_menu", 2 => b"browser.navigation.settings_menu",
                3 => b"browser.navigation.edit_menu", _ => b"browser.navigation.view_menu" };
            if self.browser_authored_button(key, r, name, None, chrome_menu == id, scale) { continue; }
            if chrome_menu==id {self.browser_surface(r,skin::button(false,skin::Interaction::Hovered));}
            self.browser_label(Viewport{y:r.y+9*scale as i32,..r},name,14*scale,true);
        }
        for (rect,glyph,enabled) in [(layout.back,0,history&1!=0),(layout.forward,1,history&2!=0),
            (layout.reload,2,true),(layout.downloads,4,true),(layout.menu,13,true)] {
            let r=offset(rect);
            self.browser_glyph(r,glyph,enabled,scale);
        }
        let address=offset(layout.address);
        self.browser_address_surface(address,address_focused);
        self.browser_glyph(Viewport{x:address.x+8*scale as i32,y:address.y+4*scale as i32,width:24*scale as u32,height:24*scale as u32},if welcome_open {14}else{5},true,scale);
        let available=(address.width as usize).saturating_sub(48*scale);
        let caret=caret.min(text.len());
        let mut start=0;
        if address_focused {
            let mut end=caret;
            while !address_selected && start<end {
                let middle=(start+end)/2;
                if browser_text_width(&text[middle..caret],14*scale)>available.saturating_sub(3) {start=middle+1;}
                else {end=middle;}
            }
        }
        if address_focused && address_selected {
            let width=browser_text_width(text,14*scale).min(available);
            self.fill_rect(address.x as usize+40*scale,address.y as usize+7*scale,width,18*scale,18,91,132);
        }
        self.browser_label(Viewport{x:address.x+40*scale as i32,y:address.y+9*scale as i32,
            width:available as u32,height:20*scale as u32},if welcome_open && text.is_empty() && !address_focused {b"Search or enter an address"}else{&text[start..]},14*scale,false);
        if address_focused && caret_visible && !address_selected {
            let x=browser_text_width(&text[start..caret],14*scale);
            self.fill_rect(address.x as usize+40*scale+x,address.y as usize+7*scale,scale,18*scale,134,158,255);
        }
    }
    // ------------------------=
    // FUNC: browser_address_surface
    // DESC: Uses the same Node Name input recipe as the rest of the desktop.
    // ------------------=
    pub(super) fn browser_address_surface(&mut self,r:Viewport,focused:bool) {
        self.app_input_surface(crate::ui::geometry::Rect{x:r.x,y:r.y,width:r.width,height:r.height},focused,self.ui_scale());
    }
    // ------------------------=
    // FUNC: browser_label
    // DESC: Measures and elides authored-size chrome typography without inheriting oversized desktop labels.
    // ------------------=
    pub(super) fn browser_label(&mut self,r:Viewport,text:&[u8],pixels:usize,center:bool) {
        self.browser_label_color(r,text,pixels,center,(222,228,246));
    }
}

impl DisplayDevice {
    // ------------------------=
    // FUNC: browser_named_tab
    // DESC: Composes the same themed tab, title and close control in Studio and the desktop.
    // ------------------=
    pub(super) fn browser_named_tab(&mut self,tab:Viewport,close:Viewport,title:&[u8],active:bool,hover:bool,hovered_close:bool,scale:usize) {
            self.browser_tab(tab,active,hover);
            if tab.width>=112*scale as u32 {
                self.browser_glyph(Viewport{x:tab.x+20*scale as i32,y:tab.y+10*scale as i32,width:16*scale as u32,height:16*scale as u32},10,true,scale);
            }
            self.browser_label(Viewport{x:tab.x+44*scale as i32,y:tab.y+10*scale as i32,
                width:tab.width.saturating_sub(92*scale as u32),height:20*scale as u32},
                title,14*scale,false);
            if hover && hovered_close {
                let (r,g,b)={let c=self.active_accent_rgb();((c>>16)as u8,(c>>8)as u8,c as u8)};
                self.fill_rounded_rect_alpha(close.x as usize,close.y as usize,close.width as usize,close.height as usize,6*scale,r,g,b,48);
            }
            self.browser_glyph(close,9,true,scale);
    }
        // ------------------------=
    // FUNC: browser_tab
    // DESC: Paints soft sloping tabs using the current OS Primary and Accent colors.
    // ------------------=
    fn browser_tab(&mut self,r:Viewport,active:bool,hover:bool) {
        let primary=self.active_primary_rgb();let accent=self.active_accent_rgb();
        for y in 0..r.height {for x in 0..r.width {
            let (red,green,blue,alpha)=infinity_browser_core::tab_style::themed_pixel(r.width,r.height,x,y,active,hover,primary,accent);
            if alpha!=0 {self.blend_color(r.x+x as i32,r.y+y as i32,red,green,blue,alpha);}
        }}
    }
}
