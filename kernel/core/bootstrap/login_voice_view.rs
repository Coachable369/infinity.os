//! Shared login-only microphone feedback inside the authored biometric button.
use super::DisplayDevice;
use crate::ui::{geometry::Rect, installer_template::InstallerTemplateElement,
    installer_layout::scale_template_rect, login_voice_feedback::{self as feedback,Frame,Stage}};

const CACHE_WIDTH: usize = 1536;
const CACHE_HEIGHT: usize = 256;
struct ButtonCache {
    pixels: [u32;CACHE_WIDTH*CACHE_HEIGHT], rect: Rect, valid: bool, frame: Frame,
    font: usize, color: (u8,u8,u8), alpha: u8, typography: [u8;3],
}
static mut BUTTON: ButtonCache = ButtonCache {pixels:[0;CACHE_WIDTH*CACHE_HEIGHT],
    rect:Rect{x:0,y:0,width:0,height:0},valid:false,
    frame:Frame{stage:Stage::Idle,level:0,time_ms:0,reduced:false},font:0,color:(0,0,0),alpha:0,typography:[0;3]};

// ------------------------=
// FUNC: refresh
// DESC: Copies only authorized login presentation; Studio uses explicitly simulated feedback and never accesses a microphone.
// ------------------=
pub(super) fn refresh() -> Frame {
    #[cfg(all(feature="native-face",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
    {
        let frame=feedback::current().advance(crate::runtime::voice_identity_host::login_feedback(),
            (crate::ui::performance::monotonic_ns().unwrap_or(0)/1_000_000)as u32,crate::console::reduced_motion());
        feedback::publish(frame);
    }
    feedback::current()
}

// ------------------------=
// FUNC: invalidate
// DESC: Discards the previous scene's button surface when its action is hidden, removed or overlapped.
// ------------------=
pub(super) fn invalidate() {unsafe {(*core::ptr::addr_of_mut!(BUTTON)).valid=false;}}

impl DisplayDevice {
    // ------------------------=
    // FUNC: login_voice_button
    // DESC: Adds kit waveform feedback without changing the authored button surface, hit rectangle or typography.
    // ------------------=
    pub(super) fn login_voice_button(&mut self, mut element: InstallerTemplateElement<'_>,
        focused: bool, frame: Frame, retain: bool) -> bool {
        if frame.stage!=Stage::Listening && !frame.stage.processing() {return false;}
        let r=scale_template_rect(element.frame,self.width,self.height);
        let rect=Rect{x:r.left as i32,y:r.top as i32,width:r.width as u32,height:r.height as u32};
        element.text=b"";
        self.access_template_control_with_focus(element,None,(0,0),Some(focused));
        let style=crate::ui::panel_recipe::template_style(crate::ui::panel_recipe::Surface::Secondary,
            element.surface_material,element.corner_style,element.corner_radius);
        let color=crate::ui::panel_recipe::button_caption(style,
            (element.caption_color[0],element.caption_color[1],element.caption_color[2]));
        let alpha=(u16::from(element.caption_color[3])*u16::from(element.opacity)/100)as u8;
        let font=(element.font_size as usize*self.height/1000).max(6);
        let typography=[element.font_family,element.text_sharpness,element.text_glow];
        if retain && self.render_clip.is_none() && r.width<=CACHE_WIDTH && r.height<=CACHE_HEIGHT
            && r.left+r.width<=self.width && r.top+r.height<=self.height {
            unsafe {let cache=&mut *core::ptr::addr_of_mut!(BUTTON);
                for y in 0..r.height {core::ptr::copy_nonoverlapping(self.buffer.add((r.top+y)*self.stride+r.left),
                    cache.pixels.as_mut_ptr().add(y*CACHE_WIDTH),r.width);}
                cache.rect=rect;cache.valid=true;cache.frame=frame;cache.font=font;
                cache.color=color;cache.alpha=alpha;cache.typography=typography;
            }
        }
        self.login_voice_content(rect,frame,font,color,alpha,typography);
        true
    }

    // ------------------------=
    // FUNC: login_voice_content
    // DESC: Paints measured listening amplitude or the existing eight-segment activity motif in separate bounded lanes.
    // ------------------=
    fn login_voice_content(&mut self, rect: Rect, frame: Frame, mut font: usize,
        color:(u8,u8,u8),alpha:u8,typography:[u8;3]) {
        let (lane,label)=feedback::lanes(rect);
        if lane.width==0 || lane.height==0 {return;}
        let old=self.render_clip;
        self.intersect_render_clip(rect.x.max(0)as usize,rect.y.max(0)as usize,rect.width as usize,rect.height as usize);
        let previous_typography=self.template_typography;self.template_typography=typography;
        let caption=frame.stage.caption().unwrap_or(b"");
        while font>8 && self.access_text_width(caption,font,true)>label.width as usize {font-=1;}
        let width=self.access_text_width(caption,font,true);
        self.access_text(label.x.max(0)as usize+(label.width as usize).saturating_sub(width)/2,
            label.y.max(0)as usize+(label.height as usize).saturating_sub(font*7/6)/2,
            caption,color.0,color.1,color.2,alpha,font,true);
        self.template_typography=previous_typography;
        let mut segment=|x0:i32,y0:i32,x1:i32,y1:i32,strength:u8| {
            let steps=(x1-x0).unsigned_abs().max((y1-y0).unsigned_abs()).max(1);
            for step in 0..=steps {
                let x=x0+(x1-x0)*step as i32/steps as i32;
                let y=y0+(y1-y0)*step as i32/steps as i32;
                if x>=lane.x && y>=lane.y && x<lane.right() && y<lane.bottom() {
                    self.fill_rect_alpha(x as usize,y as usize,1,1,color.0,color.1,color.2,
                        (u16::from(alpha)*u16::from(strength)/255)as u8);
                }
            }
        };
        if frame.stage==Stage::Listening {
            let center=lane.y+lane.height as i32/2;
            let height=lane.height.saturating_sub(2)as i32;
            let mut previous=(lane.x,center);
            for x in 0..lane.width {
                let offset=crate::ui::voice_indicator::sample(x as usize*48/lane.width as usize,
                    frame.phase(),frame.level*3)*height/14;
                let point=(lane.x+x as i32,center+offset);
                if x>0 {segment(previous.0,previous.1,point.0,point.1,255);}
                previous=point;
            }
        }else{
            let center=(lane.x+lane.width as i32/2,lane.y+lane.height as i32/2);
            let radius=(lane.width.min(lane.height).saturating_sub(4)/2)as i32;
            let points=[(-22,0),(-16,-16),(0,-22),(16,-16),(22,0),(16,16),(0,22),(-16,16)];
            for i in 0..8 {let next=(i+1)%8;
                segment(center.0+points[i].0*radius/22,center.1+points[i].1*radius/22,
                    center.0+points[next].0*radius/22,center.1+points[next].1*radius/22,
                    if i==frame.phase() || next==frame.phase(){255}else{72});
            }
        }
        self.render_clip=old;
    }

    // ------------------------=
    // FUNC: animate_login_voice_feedback
    // DESC: Restores only the retained clean button surface and never touches credential pixels or changes input handling.
    // ------------------=
    pub(super) fn animate_login_voice_feedback(&mut self) -> bool {
        let frame=refresh();
        unsafe {let cache=&mut *core::ptr::addr_of_mut!(BUTTON);
            if !cache.valid || (frame.stage!=Stage::Listening && !frame.stage.processing())
                || frame.visual_key()==cache.frame.visual_key() {return false;}
            let r=cache.rect;
            if r.right()>self.width as i32 || r.bottom()>self.height as i32 {cache.valid=false;return false;}
            for y in 0..r.height as usize {core::ptr::copy_nonoverlapping(cache.pixels.as_ptr().add(y*CACHE_WIDTH),
                self.buffer.add((r.y as usize+y)*self.stride+r.x as usize),r.width as usize);}
            self.login_voice_content(r,frame,cache.font,cache.color,cache.alpha,cache.typography);
            self.mark_dirty_rect(r.x as usize,r.y as usize,r.width as usize,r.height as usize);
            cache.frame=frame;
        }
        true
    }
}
