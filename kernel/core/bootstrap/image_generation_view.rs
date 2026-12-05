//! Reusable assistant card composition for native image-job feedback.
use super::DisplayDevice;
use crate::ui::{geometry::Rect,image_generation::{self as image,Action,Geometry}};
impl DisplayDevice {
    // ------------------------=
    // FUNC: ai_widget_image_result
    // DESC: Renders typed image progress and result actions inside the existing assistant transcript surface.
    // ------------------=
    pub(super) fn ai_widget_image_result(&mut self,viewport:Rect,scale:usize) {
        let view=image::current();if !view.visible{return;}
        let focus=image::focus();
        let geometry=Geometry::new(viewport,scale);let saved=self.render_clip;
        self.intersect_render_clip(geometry.card.x.max(0)as usize,geometry.card.y.max(0)as usize,
            geometry.card.width as usize,geometry.card.height as usize);
        self.app_card_alpha(geometry.card,(16,27,58),(134,199,255),255,scale);
        self.app_label(geometry.title,image::TITLE,(237,245,255),true,scale);
        let mut message=[0;256];let length=image::message(view,&mut message);
        let (ends,lines)=self.ai_widget_notice_wrap(&message[..length],geometry.message.width as usize,scale);
        let mut start=0;
        for (row,end) in ends[..lines].iter().copied().enumerate() {
            let top=geometry.message.y+(row*20*scale) as i32;
            if top+20*scale as i32>geometry.message.bottom(){break;}
            while message.get(start)==Some(&b' ') {start+=1;}
            self.app_menu_label(Rect{y:top,height:(20*scale) as u32,..geometry.message},&message[start..end],(224,235,243),scale);
            start=end;
        }
        if let Some(action)=view.primary() {
            self.image_result_button(geometry.primary,if action==Action::Open {b"Open image"}else{b"Cancel"},action==Action::Open,focus==7,scale);
        }
        self.image_result_button(geometry.dismiss,b"Dismiss",false,focus==8,scale);
        self.render_clip=saved;
    }
    // ------------------------=
    // FUNC: image_result_button
    // DESC: Composes the shared UIKit button surface and caption with native keyboard focus.
    // ------------------=
    fn image_result_button(&mut self,bounds:Rect,label:&[u8],primary:bool,focused:bool,scale:usize) {
        self.app_button_surface(bounds,primary,if focused{255}else{0},false,scale);
        let width=self.app_text_width(label,true,scale);
        let color=crate::ui::panel_recipe::button_caption(crate::ui::panel_recipe::surface_style(
            if primary {crate::ui::panel_recipe::Surface::Primary}else{crate::ui::panel_recipe::Surface::Secondary}),(240,246,255));
        self.app_label(Rect{x:bounds.x+(bounds.width as usize).saturating_sub(width) as i32/2,width:width as u32,..bounds},label,color,true,scale);
    }
}
