//! Native browser chrome and retained viewport. Servo never owns desktop drawing.
use super::DisplayDevice;
use super::browser_start_view::browser_text_width;
use infinity_browser_core::{layout::Layout,skin,Viewport,frames::Frame};
use crate::ui::system_layout::DesktopAppWindowState;
static mut REVISION:Option<u64>=None;
static mut PAGE_KEY:Option<infinity_browser_core::damage::PageKey>=None;
static mut FRAME:Option<Frame<'static,16384000>>=None;

// ------------------------=
// FUNC: rgb
// DESC: Unpacks the shared sapphire design recipe without allocating.
// ------------------=
fn rgb(value:u32)->(u8,u8,u8) {((value>>16) as u8,(value>>8) as u8,value as u8)}

impl DisplayDevice {
    // ------------------------=
    // FUNC: browser_window
    // DESC: Composes native controls and an owned engine surface in a dedicated retained window slot.
    // ------------------=
    pub(super) fn browser_window(&mut self,state:DesktopAppWindowState) {
        let window=crate::ui::system_layout::SystemLayout::new(self.width,self.height)
            .desktop_app_window_geometry(state.x,state.y,state.width,state.height,state.maximized).window;
        let view=crate::runtime::browser::presentation();
        let scale=self.ui_scale().max(1).min((window.width as usize/760).max(1));
        let tab_count=if view.welcome_open {1}else{view.tab_count};
        let Some(layout)=Layout::new(window.width,window.height,scale as u32).map(|layout|layout.with_tab_count(tab_count).with_favorites(view.settings.favorites).with_download_list(if view.download_state==5{view.downloads_count}else{0})) else {return;};
        if !super::retained_windows::application_paint_active(self.recording_surface) {
            unsafe {
                if REVISION!=Some(view.revision) && infinity_browser_core::damage::chrome_only(PAGE_KEY,view.page_key()) {
                    super::retained_windows::invalidate_region(12,super::PresentRegion {
                        left:window.x.max(0) as usize,top:window.y.max(0) as usize,
                        right:window.right().max(0) as usize,bottom:(window.y+layout.content.y).max(0) as usize});
                    REVISION=Some(view.revision);
                } else {super::retained_windows::invalidate_revision(12,&mut *(&raw mut REVISION),Some(view.revision));}
                PAGE_KEY=Some(view.page_key());
            }
            self.retained_application_window(12,(window.x,window.y,
                window.width as usize,window.height as usize),
                crate::ui::desktop_stack::current().active==5,|display|display.browser_window(
                    DesktopAppWindowState{x:state.x.max(0),..state}));
            return;
        }
        let left=window.x.max(0) as usize;let top=window.y.max(0) as usize;
        let [r,g,b]=infinity_browser_core::tab_style::toolbar_color(self.active_primary_rgb());
        // Outer geometry belongs to the desktop compositor. Client chrome must
        // not leave a second rounded outline beneath its rectangular frame.
        self.window_substrate(window,crate::ui::panel_recipe::Material {
            fill:(r/2,g/2,b/2),edge:(r/2,g/2,b/2),opacity:255,
            edge_opacity:0,focus:0,pressed:false,scale },0);
        let offset=|r:Viewport|Viewport{x:r.x+window.x,y:r.y+window.y,..r};
        self.fill_rect(left+1,top+48*scale,window.width as usize-2,layout.content.y as usize-48*scale,r,g,b);
        self.fill_rect(left+1,top+80*scale,window.width as usize-2,scale,r+14,g+14,b+14);
        for (index,r) in [layout.minimize,layout.maximize,layout.close].into_iter().enumerate() {
            let r=offset(r);
            let size=(26*scale).min(r.width as usize).min(r.height as usize);
            let hit=crate::ui::geometry::Rect{x:r.x,y:r.y,width:r.width,height:r.height};
            let x=r.x+(r.width as i32-size as i32)/2;let y=r.y+(r.height as i32-size as i32)/2;
            if x>=0 && y>=0 {self.window_control_state(x as usize,y as usize,size,index,state.maximized,
                crate::ui::app_launcher::window_controls::state(hit));}
        }
        for index in 0..tab_count {
            let Some((tab,close))=layout.tab(index,tab_count) else {continue;};
            let tab=offset(tab);let close=offset(close);let entry=&view.tabs[index];
            self.browser_tab(tab,view.welcome_open || entry.id==view.active_tab,entry.id==view.hovered_tab);
            if tab.width>=112*scale as u32 {
                self.browser_glyph(Viewport{x:tab.x+20*scale as i32,y:tab.y+10*scale as i32,width:16*scale as u32,height:16*scale as u32},10,true,scale);
            }
            self.browser_label(Viewport{x:tab.x+44*scale as i32,y:tab.y+10*scale as i32,
                width:tab.width.saturating_sub(92*scale as u32),height:20*scale as u32},
                if view.welcome_open {b"Welcome"}else if entry.length==0 {b"New tab"}else{&entry.title[..entry.length]},14*scale,false);
            if view.hovered_tab==entry.id && view.hovered_close {
                let (r,g,b)=rgb(self.active_accent_rgb());
                self.fill_rounded_rect_alpha(close.x as usize,close.y as usize,close.width as usize,close.height as usize,6*scale,r,g,b,48);
            }
            self.browser_glyph(close,9,true,scale);
        }
        let new_tab=offset(layout.new_tab);
        self.browser_glyph(new_tab,11,true,scale);
        for (r,name,id) in [(layout.file_menu,b"File" as &[u8],1),(layout.settings_menu,b"Settings" as &[u8],2),(layout.edit_menu,b"Edit" as &[u8],3),(layout.view_menu,b"View" as &[u8],4)] {
            let r=offset(r);
            if view.chrome_menu==id {self.browser_surface(r,skin::button(false,skin::Interaction::Hovered));}
            self.browser_label(Viewport{y:r.y+9*scale as i32,..r},name,14*scale,true);
        }
        for (rect,glyph,enabled) in [(layout.back,0,view.history&1!=0),(layout.forward,1,view.history&2!=0),
            (layout.reload,2,true),(layout.downloads,4,true),(layout.menu,13,true)] {
            let r=offset(rect);
            self.browser_glyph(r,glyph,enabled,scale);
        }
        let address=offset(layout.address);
        self.browser_address_surface(address,view.address_focused);
        self.browser_glyph(Viewport{x:address.x+8*scale as i32,y:address.y+4*scale as i32,width:24*scale as u32,height:24*scale as u32},if view.welcome_open {14}else{5},true,scale);
        let text=if view.address_focused {&view.edit[..view.edit_length]}else{&view.address[..view.address_length]};
        let available=(address.width as usize).saturating_sub(48*scale);
        let caret=view.caret.min(text.len());
        let mut start=0;
        if view.address_focused {
            let mut end=caret;
            while !view.address_selected && start<end {
                let middle=(start+end)/2;
                if browser_text_width(&text[middle..caret],14*scale)>available.saturating_sub(3) {start=middle+1;}
                else {end=middle;}
            }
        }
        if view.address_focused && view.address_selected {
            let width=browser_text_width(text,14*scale).min(available);
            self.fill_rect(address.x as usize+40*scale,address.y as usize+7*scale,width,18*scale,18,91,132);
        }
        self.browser_label(Viewport{x:address.x+40*scale as i32,y:address.y+9*scale as i32,
            width:available as u32,height:20*scale as u32},if view.welcome_open && text.is_empty() && !view.address_focused {b"Search or enter an address"}else{&text[start..]},14*scale,false);
        if view.address_focused && view.caret_visible && !view.address_selected {
            let x=browser_text_width(&text[start..caret],14*scale);
            self.fill_rect(address.x as usize+40*scale+x,address.y as usize+7*scale,scale,18*scale,134,158,255);
        }
        if view.settings.favorites {
        let star=offset(layout.favorite);
        if view.favorite_saved {self.browser_surface(star,skin::button(true,skin::Interaction::Normal));}
        self.browser_glyph(star,12,true,scale);
        if view.favorite_count==0 {
            self.browser_label(Viewport{x:star.x+36*scale as i32,y:star.y+7*scale as i32,
                width:layout.favorites.width-160*scale as u32,height:20*scale as u32},b"Save a favorite with the star or Ctrl+D",14*scale,false);
        }
        for slot in 0..layout.favorite_slots() {
            let index=view.favorite_offset+slot;if index>=view.favorite_count {break;}
            let r=offset(layout.favorite_item(slot).unwrap());let favorite=&view.favorites[index];
            if view.hovered_favorite==index {self.browser_surface(r,skin::button(false,skin::Interaction::Hovered));}
            self.browser_label(Viewport{x:r.x+8*scale as i32,y:r.y+7*scale as i32,width:r.width-16*scale as u32,..r},
                &favorite.title[..favorite.length],14*scale,false);
        }
        if view.favorite_count>layout.favorite_slots() || view.favorite_offset>0 {
            self.browser_glyph(offset(layout.favorites_previous),0,view.favorite_offset>0,scale);
            self.browser_glyph(offset(layout.favorites_next),1,view.favorite_offset+layout.favorite_slots()<view.favorite_count,scale);
        }
        }
        self.fill_rect(left,top+layout.content.y as usize-1,window.width as usize,1,33,58,82);
        let content=offset(layout.content);
        let chrome_clip=self.render_clip;
        if self.clipped_render_region(content.x.max(0) as usize,content.y.max(0) as usize,
            content.width as usize,(window.bottom()-(content.y)).max(0) as usize).is_none() {return;}
        self.fill_rect(content.x as usize,content.y as usize,content.width as usize,content.height as usize,247,248,250);
        if view.settings_open {
            self.fill_rect(content.x as usize,content.y as usize,content.width as usize,content.height as usize,9,20,33);
            let visible=content;
            let content=Viewport{y:content.y-view.settings_scroll as i32,..content};
            let label=|x:u32,y:u32,w:u32|Viewport{x:content.x+(x*scale as u32) as i32,y:content.y+(y*scale as u32) as i32,width:w*scale as u32,height:20*scale as u32};
            for (y,text) in [(20,b"Browser settings" as &[u8]),(56,b"Search engine for the address bar"),
                (152,b"Show favorites bar"),(208,b"Saved favorites")] {
                let r=label(24,y,if y<100 {440}else{288});
                if r.y>=visible.y && r.y+r.height as i32<=visible.y+visible.height as i32 {self.browser_label(r,text,14*scale,false);}
            }
            for index in 0..8 {
                let text:&[u8]=match index {0=>b"Fast Search",1=>b"DuckDuckGo",2=>b"Bing",
                    3=>if view.settings.favorites {b"On"}else{b"Off"},
                    4=>if view.settings_confirm {b"Confirm clear"}else{b"Clear favorites"},5=>b"Restore defaults",7=>b"Google",_=>b"Back to page"};
                let r=infinity_browser_core::settings::control(content,scale as u32,index);
                if r.y<visible.y || r.y+r.height as i32>visible.y+visible.height as i32 {continue;}
                self.browser_surface(r,skin::button((index<3 && index==view.settings.search as usize) || (index==7 && view.settings.search==3) || index==3&&view.settings.favorites,skin::Interaction::Normal));
                self.browser_label(Viewport{y:r.y+9*scale as i32,..r},text,14*scale,true);
                if index==view.settings_focus {self.outline_rounded_rect(r.x.max(0) as usize,r.y.max(0) as usize,r.width as usize,r.height as usize,8,34,211,238);}
            }
            let note:&[u8]=match view.settings_notice {1=>b"Saved to your profile.",2=>b"Could not load or save preferences. Check storage and retry.",
                _=>if view.settings_confirm {b"Click Confirm clear to permanently remove your favorites."}else{b"Changes save automatically. Downloads always require your approval."}};
            let r=label(24,240,690);
            if r.y>=visible.y && r.y+r.height as i32<=visible.y+visible.height as i32 {self.browser_label(r,note,14*scale,false);}
        } else if view.welcome_open {
            self.browser_welcome(content,scale,view.welcome_focus,view.welcome_scroll);
        } else if view.error!=0 {
            use infinity_browser_core::startup::Error;
            let detail:&[u8]=match view.error {
                infinity_browser_core::page_status::ENGINE_MEMORY=>b"This page exceeded the browser memory budget. Reload or enter another address to start a fresh engine.",
                infinity_browser_core::page_status::ENGINE_STOPPED=>b"The browser engine stopped. Reload or enter another address to start a fresh engine.",
                value if value==Error::Entropy as u32=>b"Secure randomness unavailable. Enable firmware RNG or TPM 2.0, then restart InfinityOS.",
                value if value==Error::Clock as u32=>b"Trusted firmware time unavailable. Check the firmware clock, then retry.",
                value if value==Error::Viewport as u32=>b"This viewport is unsupported. Restore the browser window, then reload.",
                value if value==Error::Worker as u32=>b"Browser worker unavailable. Restart InfinityOS, then retry.",
                _=>b"Check network permission and connection, then reload or enter another address.",
            };
            self.ui_text_elided_strong(content.x as usize+32*scale,content.y as usize+32*scale,
                content.width as usize-64*scale,b"This page could not be opened",22,45,66);
            self.ui_text_elided_strong(content.x as usize+32*scale,content.y as usize+68*scale,
                content.width as usize-64*scale,detail,53,79,101);
        } else { unsafe {
            let generation=crate::runtime::browser::frame_generation();
            let current=&mut *(&raw mut FRAME);
            if current.as_ref().is_some_and(|frame|frame.generation()!=generation) {*current=None;}
            if let Some(frame)=crate::runtime::browser::FRAMES.acquire(generation) {*current=Some(frame);}
            if let Some(frame)=current.as_ref() {
                let (width,height)=frame.size();
                if (width,height)==(content.width,content.height) {
                    self.browser_pixels(content,frame.bytes());
                }
            }
        }}
        if !view.settings_open && view.permission!=0 {
            let card=offset(layout.download_card);
            self.glass_panel(card.x as usize,card.y as usize,card.width as usize,card.height as usize,true);
            self.ui_text_elided_strong(card.x as usize+16*scale,card.y as usize+10*scale,
                card.width as usize-244*scale,b"Browser network access unavailable",231,242,250);
            self.ui_text_elided_strong(card.x as usize+16*scale,card.y as usize+38*scale,
                card.width as usize-244*scale,b"Check your session and Network Settings.",168,196,216);
            self.browser_download_button(offset(layout.download_save),b"Retry",true,scale);
            self.browser_download_button(offset(layout.download_discard),b"Cancel",false,scale);
        } else if !view.settings_open && view.download_state!=0 {
            let card=offset(layout.download_card);
            self.glass_panel(card.x as usize,card.y as usize,card.width as usize,card.height as usize,true);
            let title:&[u8]=match view.download_state {2=>b"Saved to your Downloads",3=>b"Download failed",4=>b"Downloading image...",5=>b"Downloads",6=>b"Cancelling download...",_=>b"Ready to save download"};
            self.ui_text_elided_strong(card.x as usize+16*scale,card.y as usize+10*scale,
                card.width as usize-244*scale,title,231,242,250);
            if view.download_state!=5 && view.download_state!=4 {self.ui_text_elided_strong(card.x as usize+16*scale,card.y as usize+38*scale,
                card.width as usize-244*scale,&view.download_name[..view.download_length],168,196,216);}
            if view.download_state==4 {
                let mut digits=[0;20];let number=super::editor_view::decimal(view.download_received as usize,&mut digits);
                let mut label=[0;48];label[..number.len()].copy_from_slice(number);label[number.len()..number.len()+15].copy_from_slice(b" bytes received");
                self.ui_text_elided_strong(card.x as usize+16*scale,card.y as usize+38*scale,card.width as usize-244*scale,&label[..number.len()+15],168,196,216);
            }
            if view.download_state==5 {
                if view.downloads_count==0 {self.ui_text_elided_strong(card.x as usize+16*scale,card.y as usize+38*scale,card.width as usize-244*scale,b"No saved downloads yet",168,196,216);}
                let rows=((card.height as usize/scale).saturating_sub(72)/28).min(view.downloads_count);
                for index in 0..rows {
                    let item=&view.downloads[index];let y=card.y as usize+(38+28*index)*scale;
                    self.ui_text_elided_strong(card.x as usize+16*scale,y,card.width as usize-160*scale,&item.name[..item.length],231,242,250);
                    let mut digits=[0;20];let number=super::editor_view::decimal(item.bytes as usize,&mut digits);
                    let mut value=[0;32];value[..number.len()].copy_from_slice(number);value[number.len()..number.len()+6].copy_from_slice(b" bytes");
                    self.ui_text_elided_strong(card.x as usize+card.width as usize-136*scale,y,120*scale,&value[..number.len()+6],168,196,216);
                }
            }
            if !matches!(view.download_state,4|6) {self.browser_download_button(offset(layout.download_save),if matches!(view.download_state,2|5){b"Open folder"}else if view.download_state==3{b"Retry"}else{b"Save"},true,scale);}
            if view.download_state!=6{self.browser_download_button(offset(layout.download_discard),if matches!(view.download_state,2|5){b"Done"}else{b"Cancel"},false,scale);}
        }
        let status=offset(layout.status);
        let mut message=[0u8;2304];
        let footer=view.footer_status();let prefix=if view.settings_open {b"Browser settings - private to your profile" as &[u8]}else if view.welcome_open {b"Welcome - ready to browse"}else{footer.label()};
        message[..prefix.len()].copy_from_slice(prefix);let mut length=prefix.len();
        if !view.settings_open && footer==infinity_browser_core::page_status::Status::Loading {
            message[length..length+view.address_length].copy_from_slice(&view.address[..view.address_length]);length+=view.address_length;
        }
        self.fill_rect(status.x as usize,status.y as usize,status.width as usize,status.height as usize,9,20,33);
        self.fill_rect(status.x as usize,status.y as usize,status.width as usize,1,33,58,82);
        let color=if view.error!=0 || view.favorite_error!=0 || view.permission!=0 {(245,165,95)}else if view.loading {(34,211,238)}else{(112,162,180)};
        self.fill_rounded_rect_alpha(status.x as usize+16*scale,status.y as usize+9*scale,6*scale,6*scale,3*scale,color.0,color.1,color.2,255);
        self.browser_label(Viewport{x:status.x+30*scale as i32,y:status.y+5*scale as i32,
            width:status.width-46*scale as u32,..status},&message[..length],14*scale,false);
        self.render_clip=chrome_clip;
        if view.find_open {
            let r=offset(layout.find_control(0));
            self.browser_surface(Viewport{x:content.x,y:content.y,width:content.width,height:40*scale as u32},skin::button(false,skin::Interaction::Normal));
            self.browser_surface(r,skin::button(false,skin::Interaction::Hovered));
            let text=view.find_editor.text();
            let available=(r.width as usize).saturating_sub(150*scale);
            let caret=view.find_editor.caret();
            let mut start=0;
            while start<caret && browser_text_width(&text[start..caret],14*scale)>available.saturating_sub(3) {start+=1;}
            let (a,b)=view.find_editor.selection();
            let left=browser_text_width(&text[start..a.max(start)],14*scale).min(available);
            let right=browser_text_width(&text[start..b.max(start)],14*scale).min(available);
            if a!=b {self.fill_rect(r.x as usize+12*scale+left,r.y as usize+7*scale,right.saturating_sub(left),18*scale,18,91,132);}
            self.browser_label(Viewport{x:r.x+12*scale as i32,y:r.y+9*scale as i32,width:available as u32,..r},
                if text.is_empty() {b"Find on page..."}else{&text[start..]},14*scale,false);
            if a==b {let x=browser_text_width(&text[start..caret],14*scale).min(available);
                self.fill_rect(r.x as usize+12*scale+x,r.y as usize+7*scale,scale,18*scale,134,158,255);}
            let mut count=[0u8;32];let mut n=0;
            if view.find_result==u32::MAX {count[..12].copy_from_slice(b"Search error");n=12;}
            else {for (i,value) in [view.find_result>>16,view.find_result&65535].iter().enumerate() {
                if i==1 {count[n]=b'/';n+=1;}
                let mut digits=[0u8;10];let mut used=0;let mut v=*value;
                loop {digits[used]=b'0'+(v%10) as u8;used+=1;v/=10;if v==0 {break;}}
                for d in digits[..used].iter().rev() {count[n]=*d;n+=1;}
            }}
            self.browser_label(Viewport{x:r.x+r.width as i32-100*scale as i32,y:r.y+9*scale as i32,width:96*scale as u32,..r},&count[..n],14*scale,false);
            for (i,glyph) in [(1,0),(2,1),(3,9)] {let r=offset(layout.find_control(i));
                self.browser_surface(r,skin::button(false,skin::Interaction::Normal));self.browser_glyph(r,glyph,true,scale);}
        }
        let menu_count=if view.chrome_menu==4 {tab_count}else if matches!(view.chrome_menu,2|3){1}else if view.chrome_menu==1{3}else{0};
        if menu_count>0 {
            let first=offset(layout.menu_item(view.chrome_menu,0).unwrap());
            let last=offset(layout.menu_item(view.chrome_menu,menu_count-1).unwrap());
            self.app_dropdown_panel(crate::ui::geometry::Rect{x:first.x-(4*scale)as i32,
                y:first.y-(infinity_browser_core::layout::MENU_PADDING*scale as u32)as i32,
                width:first.width+8*scale as u32,
                height:(last.y+last.height as i32-first.y
                    +(infinity_browser_core::layout::MENU_PADDING*2*scale as u32)as i32)as u32},scale);
        }
        for index in 0..menu_count {
            let Some(r)=layout.menu_item(view.chrome_menu,index) else {continue;};let r=offset(r);
            if index==view.menu_focus {self.app_dropdown_row(crate::ui::geometry::Rect{x:r.x,y:r.y,width:r.width,height:r.height},true,scale);}
            let name:&[u8]=match view.chrome_menu {2=>b"Browser settings",3=>b"Find on page    Ctrl+F",4=>{
                let tab=&view.tabs[index];if view.welcome_open {b"Welcome"}else if tab.length==0 {b"New tab"}else{&tab.title[..tab.length]}
            },_=>match index {0=>b"New tab     Ctrl+T",1=>b"Close tab   Ctrl+W",_=>b"Close window"}};
            if view.chrome_menu==4 && view.tabs[index].id==view.active_tab {self.fill_rect(r.x as usize+3*scale,r.y as usize+10*scale,3*scale,12*scale,34,211,238);}
            self.browser_label(Viewport{x:r.x+12*scale as i32,y:r.y+(r.height.saturating_sub(14*scale as u32)/2) as i32,width:r.width-24*scale as u32,..r},name,14*scale,false);
        }
    }
    // ------------------------=
    // FUNC: browser_label
    // DESC: Measures and elides authored-size chrome typography without inheriting oversized desktop labels.
    // ------------------=
    fn browser_label(&mut self,r:Viewport,text:&[u8],pixels:usize,center:bool) {
        self.browser_label_color(r,text,pixels,center,(222,228,246));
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
    // ------------------------=
    // FUNC: browser_address_surface
    // DESC: Uses the same Node Name input recipe as the rest of the desktop.
    // ------------------=
    fn browser_address_surface(&mut self,r:Viewport,focused:bool) {
        self.app_input_surface(crate::ui::geometry::Rect{x:r.x,y:r.y,width:r.width,height:r.height},focused,self.ui_scale());
    }
        // ------------------------=
    // FUNC: browser_download_button
    // DESC: Reuses the browser kit surface with centered native save controls and no decorative action glyph.
    // ------------------=
    fn browser_download_button(&mut self,r:Viewport,label:&[u8],primary:bool,scale:usize) {
        self.browser_surface(r,skin::button(primary,skin::Interaction::Normal));
        let width=self.ui_text_width_weighted(label,1,true);
        self.ui_text_elided_strong(r.x as usize+(r.width as usize).saturating_sub(width)/2,r.y as usize+9*scale,
            r.width as usize,label,231,242,250);
    }
}
