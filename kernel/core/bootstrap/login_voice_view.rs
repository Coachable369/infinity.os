//! Shared login-only microphone feedback inside the authored biometric button.
use super::DisplayDevice;
use crate::ui::{geometry::Rect, installer_template::InstallerTemplateElement,
    installer_layout::scale_template_rect, login_voice_feedback::{self as feedback,Frame,Stage}};

const CACHE_WIDTH: usize = 1536;
const CACHE_HEIGHT: usize = 256;
struct ButtonCache {
    pixels: [u32;CACHE_WIDTH*CACHE_HEIGHT], rect: Rect, valid: bool, frame: Frame,
    color: (u8,u8,u8), alpha: u8,
}
static mut BUTTON: ButtonCache = ButtonCache {pixels:[0;CACHE_WIDTH*CACHE_HEIGHT],
    rect:Rect{x:0,y:0,width:0,height:0},valid:false,
    frame:Frame{stage:Stage::Idle,level:0,time_ms:0,reduced:false},color:(0,0,0),alpha:0};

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
        let r=scale_template_rect(element.frame,self.width,self.height);
        let rect=Rect{x:r.left as i32,y:r.top as i32,width:r.width as u32,height:r.height as u32};
        element.text=b"";
        self.access_template_control_with_focus(element,None,(0,0),Some(focused));
        let style=crate::ui::panel_recipe::template_style(crate::ui::panel_recipe::Surface::Secondary,
            element.surface_material,element.corner_style,element.corner_radius);
        let color=crate::ui::panel_recipe::button_caption(style,
            (element.caption_color[0],element.caption_color[1],element.caption_color[2]));
        let alpha=(u16::from(element.caption_color[3])*u16::from(element.opacity)/100)as u8;
        if retain && self.render_clip.is_none() && r.width<=CACHE_WIDTH && r.height<=CACHE_HEIGHT
            && r.left+r.width<=self.width && r.top+r.height<=self.height {
            unsafe {let cache=&mut *core::ptr::addr_of_mut!(BUTTON);
                for y in 0..r.height {core::ptr::copy_nonoverlapping(self.buffer.add((r.top+y)*self.stride+r.left),
                    cache.pixels.as_mut_ptr().add(y*CACHE_WIDTH),r.width);}
                cache.rect=rect;cache.valid=true;cache.frame=frame;
                cache.color=color;cache.alpha=alpha;
            }
        }
        self.login_voice_content(rect,frame,color,alpha);
        true
    }

    // ------------------------=
    // FUNC: login_voice_content
    // DESC: Draws rounded waveform bars for microphone input and distinct verification glyphs.
    // ------------------=
    fn login_voice_content(&mut self, rect: Rect, frame: Frame, color:(u8,u8,u8), alpha:u8) {
        let lane = feedback::indicator(rect);
        if lane.width < 4 || lane.height < 4 { return; }
        let old = self.render_clip;
        self.intersect_render_clip(lane.x.max(0) as usize, lane.y.max(0) as usize,
            lane.width as usize, lane.height as usize);
        let center = (lane.x + lane.width as i32 / 2, lane.y + lane.height as i32 / 2);
        let radius = lane.height.min(lane.width) as i32 / 2;
        if matches!(frame.stage, Stage::Verified | Stage::Failed) {
            let points = if frame.stage == Stage::Verified {
                &[(-9,0),(-3,6),(9,-7)][..]
            } else {
                &[(7,-5),(3,-8),(-3,-8),(-7,-5),(-9,0),(-7,5),(-3,8),(3,8),(7,5)][..]
            };
            for pair in points.windows(2) {
                let (x,y) = pair[0];
                let (dx,dy) = (pair[1].0-x,pair[1].1-y);
                let steps = radius.max(1);
                for i in 0..=steps {
                    let px = center.0 + (x*steps+dx*i)/10;
                    let py = center.1 + (y*steps+dy*i)/10;
                    self.fill_rect_alpha(px.max(0) as usize,py.max(0) as usize,2,2,color.0,color.1,color.2,alpha);
                }
            }
        } else {
            let count = 33u32.min(lane.width / 2);
            let pitch = lane.width / count;
            let bar = (pitch / 2).max(1);
            for i in 0..count {
                let sample = crate::ui::voice_indicator::sample(i as usize*3,frame.phase(),3000).unsigned_abs();
                let envelope = count - (2*i+1).abs_diff(count);
                let level = if frame.stage.processing() { 560 } else { u32::from(frame.level) };
                let peak = (lane.height - bar.min(lane.height)) * sample * envelope / (7 * count);
                let h = bar.min(lane.height) + peak * level / 1000;
                let x = center.0 - ((count-1)*pitch+bar) as i32/2 + (i*pitch) as i32;
                let y = center.1 - h as i32/2;
                for row in 0..h {
                    let inset = if bar >= 3 && (row==0 || row+1==h) {1} else {0};
                    self.fill_rect_alpha((x+inset as i32) as usize,(y+row as i32) as usize,
                        (bar-2*inset) as usize,1,color.0,color.1,color.2,alpha);
                }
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
            if !cache.valid
                || frame.visual_key()==cache.frame.visual_key() {return false;}
            let r=cache.rect;
            if r.right()>self.width as i32 || r.bottom()>self.height as i32 {cache.valid=false;return false;}
            for y in 0..r.height as usize {core::ptr::copy_nonoverlapping(cache.pixels.as_ptr().add(y*CACHE_WIDTH),
                self.buffer.add((r.y as usize+y)*self.stride+r.x as usize),r.width as usize);}
            self.login_voice_content(r,frame,cache.color,cache.alpha);
            self.mark_dirty_rect(r.x as usize,r.y as usize,r.width as usize,r.height as usize);
            cache.frame=frame;
        }
        true
    }
}
