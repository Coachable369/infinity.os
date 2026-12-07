//! Image-result presentation reuses the assistant transcript card and existing read-only file preview.
use crate::runtime::ai::image_service::{Actor,Artifact,Error,Phase,Snapshot};
use super::geometry::{Point,Rect};
#[path="image_generation_preview.rs"] pub mod preview;
pub const TITLE:&[u8]=b"SDXL-Lightning  Ctrl+I";
pub const COMPACT_TITLE:&[u8]=b"SDXL-Lightning";
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Action {Cancel,Open,Dismiss}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct View {pub actor:Actor,pub job:Option<Snapshot>,pub error:Option<Error>,pub visible:bool}
impl View {
    // ------------------------=
    // FUNC: empty
    // DESC: Creates no image surface or authority before an authenticated image request.
    // ------------------=
    pub const fn empty()->Self {Self{actor:Actor{owner:[0;16],session:[0;16]},job:None,error:None,visible:false}}
    // ------------------------=
    // FUNC: primary
    // DESC: Offers cancellation only for live jobs and opening only for committed images.
    // ------------------=
    pub fn primary(self)->Option<Action> {self.job.filter(|job|job.actor==self.actor).and_then(|job|if job.phase.active(){Some(Action::Cancel)}
        else if job.phase==Phase::Complete&&job.artifact.is_some(){Some(Action::Open)}else{None})}
    // ------------------------=
    // FUNC: artifact
    // DESC: Returns only a durable result, never uncommitted native RGB.
    // ------------------=
    pub fn artifact(self)->Option<Artifact> {self.job.filter(|job|job.actor==self.actor&&job.phase==Phase::Complete).and_then(|job|job.artifact)}
}
#[derive(Clone,Copy)]
pub struct Geometry {pub card:Rect,pub title:Rect,pub message:Rect,pub image:Rect,pub primary:Rect,pub dismiss:Rect,pub compact:bool}
impl Geometry {
    // ------------------------=
    // FUNC: new
    // DESC: Anchors a reusable compact result card above the authored composer without changing widget geometry.
    // ------------------=
    pub fn new(viewport:Rect,scale:usize)->Self {
        let s=scale.max(1) as u32;let height=(160*s).min(viewport.height);
        let card=Rect{y:viewport.bottom()-height as i32,height,..viewport};
        let inset=((if height<160*s {8}else{12})*s).min(card.width/8);let usable=card.width.saturating_sub(inset*2);
        let button_height=(32*s).min(height/3);let button_width=(usable.saturating_sub(8*s)/2).min(140*s);
        let bottom=card.bottom()-(inset+button_height) as i32;
        Self{card,compact:false,image:Rect::default(),title:Rect{x:card.x+inset as i32,y:card.y+inset as i32,width:usable,height:24*s},
            message:Rect{x:card.x+inset as i32,y:card.y+(inset+28*s) as i32,width:usable,
                height:height.saturating_sub(inset*2+36*s+button_height)},
            primary:Rect{x:card.x+inset as i32,y:bottom,width:button_width,height:button_height},
            dismiss:Rect{x:card.right()-(inset+button_width) as i32,y:bottom,width:button_width,height:button_height}}
    }
    // ------------------------=
    // FUNC: for_view
    // DESC: Gives a committed image the available transcript height while preserving authored chrome, composer and compact action sizes.
    // ------------------=
    pub fn for_view(viewport:Rect,scale:usize,view:View)->Self {
        if view.artifact().is_none(){return Self::new(viewport,scale);}
        let s=scale.max(1) as u32;let mut g=Self::new(viewport,scale);
        g.card=viewport;
        let inset=(8*s).min(viewport.width/8);let usable=viewport.width.saturating_sub(2*inset);
        let x=viewport.x+inset as i32;
        g.title=Rect{x,y:viewport.y+inset as i32,width:usable,height:24*s};
        if viewport.height<200*s {
            g.compact=true;
            let receipt_width=(60*s).min(usable/3);
            g.title.width=usable.saturating_sub(receipt_width+8*s);
            g.message=Rect{x:viewport.right()-(inset+receipt_width) as i32,y:g.title.y+2*s as i32,width:receipt_width,height:20*s};
            let top=g.title.bottom()+8*s as i32;
            let content_height=(viewport.bottom()-inset as i32-top).max(0) as u32;
            let button_width=(140*s).min(usable.saturating_sub(8*s+64*s));
            let button_x=viewport.right()-(inset+button_width) as i32;
            let button_top=top+(content_height.saturating_sub(72*s)/2) as i32;
            g.primary=Rect{x:button_x,y:button_top,width:button_width,height:32*s};
            g.dismiss=Rect{y:button_top+40*s as i32,..g.primary};
            g.image=Rect{x,y:top,width:usable.saturating_sub(button_width+8*s),height:content_height};
            return g;
        }
        g.message=Rect{x,y:g.title.bottom()+4*s as i32,width:usable,height:20*s};
        let button_width=(usable.saturating_sub(8*s)/2).min(140*s);
        g.primary.x=x;g.primary.width=button_width;
        g.dismiss.x=viewport.right()-(inset+button_width) as i32;g.dismiss.width=button_width;
        g.primary.y=viewport.bottom()-(inset+g.primary.height) as i32;
        g.dismiss.y=g.primary.y;
        let top=g.message.bottom()+8*s as i32;
        g.image=Rect{x,y:top,width:usable,height:(g.primary.y-8*s as i32-top).max(0) as u32};
        g
    }
    // ------------------------=
    // FUNC: hit
    // DESC: Shares native button hit targets with painting, consuming no invisible primary action.
    // ------------------=
    pub fn hit(self,view:View,point:Point)->Option<Action> {
        if self.primary.contains(point) {view.primary()}
        else if self.dismiss.contains(point){Some(Action::Dismiss)}else{None}
    }
}
static mut VIEW:View=View::empty();
static mut REVISION:u64=0;
static mut FOCUS:u8=0;
// ------------------------=
// FUNC: current
// DESC: Copies a small presentation receipt without retaining generated pixel buffers.
// ------------------=
pub fn current()->View {unsafe{VIEW}}
// ------------------------=
// FUNC: publish
// DESC: Invalidates retained widget pixels only when a typed status or visibility value changes.
// ------------------=
pub fn publish(view:View) {unsafe{if VIEW!=view{
    if VIEW.actor!=view.actor||VIEW.artifact()!=view.artifact(){preview::clear();}
    VIEW=view;REVISION=REVISION.wrapping_add(1);
}}}
// ------------------------=
// FUNC: clear
// DESC: Removes the old session's result and path from the desktop on lock or owner change.
// ------------------=
pub fn clear() {preview::clear();publish(View::empty());set_focus(0);}
// ------------------------=
// FUNC: set_focus
// DESC: Shares result-button keyboard focus with the production painter and retained damage key.
// ------------------=
pub fn set_focus(focus:u8) {unsafe{if FOCUS!=focus {FOCUS=focus;REVISION=REVISION.wrapping_add(1);}}}
// ------------------------=
// FUNC: focus
// DESC: Returns the current native keyboard focus without granting an image action.
// ------------------=
pub fn focus()->u8 {unsafe{FOCUS}}
// ------------------------=
// FUNC: revision
// DESC: Includes image progress and completion in the existing widget damage key.
// ------------------=
pub fn revision()->u64 {unsafe{REVISION}}
// ------------------------=
// FUNC: preview_changed
// DESC: Invalidates retained card pixels once a newly decoded image or preview failure is available.
// ------------------=
pub fn preview_changed() {unsafe{REVISION=REVISION.wrapping_add(1);}}
// ------------------------=
// FUNC: error_text
// DESC: Gives a concrete recoverable image failure without claiming an image was saved.
// ------------------=
pub const fn error_text(error:Error)->&'static[u8] {match error {
    Error::Denied=>b"Image generation needs your active session, AI access and permission to save Documents.",
    Error::Busy=>b"Image engine is busy. Wait, then try again.",
    Error::InvalidPrompt=>b"Describe the image using 1 to 4096 UTF-8 bytes.",
    Error::Unavailable=>b"The local image model or its dedicated worker is unavailable.",
    Error::ProcessorCapacity=>b"Local image generation needs at least 8 logical CPUs, or 9 on ARM VirtualBox. Increase this VM's CPU allocation and restart.",
    Error::Memory=>b"There is not enough reserved memory to generate this image.",
    Error::Model=>b"The local image model could not be loaded. Check the installed model package.",
    Error::Deadline=>b"Image generation reached its time limit. Try a new request.",
    Error::Engine=>b"The image engine stopped before completing an image. Try again.",
    Error::Storage=>b"The image could not be saved. Check free space and access to Documents, then retry.",
    Error::InvalidOutput=>b"The image engine returned an incomplete image. Nothing was saved.",
    Error::NotFound=>b"This session has no image result. Start with: image a quiet mountain lake",
    Error::ResultChanged=>b"The saved image was moved, changed or is unavailable. Open Documents to locate it.",
}}
// ------------------------=
// FUNC: error_brief
// DESC: Keeps actionable status readable in the existing compact authored transcript without shrinking its text.
// ------------------=
pub const fn error_brief(error:Error)->&'static[u8] {match error {
    Error::Denied=>b"Sign in with AI access and permission to save Documents.",
    Error::Busy=>b"Image engine is busy. Wait, then try again.",
    Error::InvalidPrompt=>b"Describe the image in 1 to 4096 UTF-8 bytes.",
    Error::Unavailable=>b"Image model or reserved memory unavailable.",
    Error::ProcessorCapacity=>b"Needs 8 CPUs; 9 on ARM VirtualBox. Add CPUs and restart.",
    Error::Memory=>b"Image memory unavailable. Increase RAM and restart.",
    Error::Model=>b"Image model unavailable. Check its installed package.",
    Error::Deadline=>b"Image generation timed out. Try a new request.",
    Error::Engine=>b"Image engine stopped. Nothing saved; try again.",
    Error::Storage=>b"Could not save to Documents. Check space and permissions.",
    Error::InvalidOutput=>b"Incomplete image returned. Nothing was saved.",
    Error::NotFound=>b"No image for this session. Describe one to begin.",
    Error::ResultChanged=>b"Saved image moved or changed. Find it in Documents.",
}}
// ------------------------=
// FUNC: phase_text
// DESC: Describes actual backend phases and terminal outcomes without invented timing or progress.
// ------------------=
pub const fn phase_text(phase:Phase)->&'static[u8] {match phase {
    Phase::Queued=>b"Queued: waiting for the local image worker.",Phase::Loading=>b"Preparing SDXL: loading local image weights.",
    Phase::Encoding=>b"Encoding your description for the image model.",Phase::Denoising=>b"SDXL is refining the image composition.",
    Phase::Decoding=>b"Rendering pixels from the completed composition. Not saved yet.",Phase::Saving=>b"Encoding and saving your image to Documents.",
    Phase::Cancelling=>b"Cancelling image. Waiting for the worker to stop.",
    Phase::Complete=>b"Saved to Documents.",
    Phase::Cancelled=>b"Image generation cancelled. No image was saved.",Phase::Failed=>b"Image generation failed. No image was saved.",
}}
// ------------------------=
// FUNC: message
// DESC: Formats bounded status using actual diffusion counters or the precise typed failure.
// ------------------=
pub fn message(view:View,out:&mut[u8])->usize {
    let text=view.error.or_else(||view.job.and_then(|job|job.error)).map(error_brief)
        .unwrap_or_else(||view.job.map(|job|phase_text(job.phase)).unwrap_or(b"Describe an image to generate it locally."));
    let mut n=text.len().min(out.len());out[..n].copy_from_slice(&text[..n]);
    if let Some(job)=view.job.filter(|job|job.phase==Phase::Denoising&&job.total_steps>0) {
        let suffix=[b' ',b'S',b't',b'e',b'p',b' ',b'0'+job.step.min(9),b' ',b'o',b'f',b' ',b'0'+job.total_steps.min(9),b'.'];
        if n+suffix.len()<=out.len(){out[n..n+suffix.len()].copy_from_slice(&suffix);n+=suffix.len();}
    }
    n
}
// ------------------------=
// FUNC: card_message
// DESC: Fits the committed compact card's saved indicator beside its model title while keeping full receipt text in chat and the shell.
// ------------------=
pub fn card_message(view:View,geometry:Geometry,out:&mut[u8])->usize {
    if geometry.compact {let n=out.len().min(5);out[..n].copy_from_slice(&b"Saved"[..n]);n}
    else if let Some(job)=view.job.filter(|job|job.error.is_none()&&view.error.is_none()) {
        let text=match job.phase {
            Phase::Loading=>b"Loading SDXL image weights.".as_slice(),
            Phase::Encoding=>b"Encoding image description.",
            Phase::Denoising=>b"Creating image.",
            Phase::Decoding=>b"Rendering final image pixels.",
            Phase::Saving=>b"Saving image to Documents.",
            _=>phase_text(job.phase),
        };
        let mut n=text.len().min(out.len());out[..n].copy_from_slice(&text[..n]);
        if job.phase==Phase::Denoising && job.total_steps>0 {
            let step=[b' ',b'0'+job.step.min(9),b'/',b'0'+job.total_steps.min(9),b' ',b's',b't',b'e',b'p',b's'];
            if n+step.len()<=out.len(){out[n..n+step.len()].copy_from_slice(&step);n+=step.len();}
        }
        n
    } else {message(view,out)}
}
