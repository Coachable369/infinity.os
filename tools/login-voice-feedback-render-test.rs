use super::display;
use crate::ui::{login_voice_feedback::{self as feedback,Frame,Stage},installer_layout,
    installer_template::{InstallerTemplate,InstallerTemplateRole as Role},geometry::{Rect,Point}};

// ------------------------=
// FUNC: unchanged_outside
// DESC: Verifies exact framebuffer equality outside the authored biometric control, including live masked credentials.
// ------------------=
fn unchanged_outside(before:&[u32],after:&[u32],width:usize,rect:Rect) {
    for (i,(a,b)) in before.iter().zip(after).enumerate() {
        if !rect.contains(Point{x:(i%width)as i32,y:(i/width)as i32}) {assert_eq!(a,b,"outside button pixel {i}");}
    }
}

// ------------------------=
// FUNC: render
// DESC: Captures the production authored login scene with explicit non-secret simulation data.
// ------------------=
fn render(target:&mut super::DisplayDevice,bytes:&[u8],frame:Frame) {
    feedback::publish(frame);
    assert!(target.login_template_scene(bytes,b"Alex Morgan",b"masked-test-input",1));
}

// ------------------------=
// FUNC: verify
// DESC: Checks truthful microphone levels, distinct busy activity, reduced motion, retained repaint equality and authored control bounds through production pixels.
// ------------------=
pub(crate) fn verify() {
    feedback::set_biometrics_available(true);
    let quiet=Frame::from_peak(Stage::Listening,0,200,false);
    let loud=Frame::from_peak(Stage::Listening,3000,200,false);
    assert_eq!(quiet.level,0);assert_eq!(loud.level,1000);
    let release = loud.advance(Some((Stage::Listening,0)),216,false).level;
    assert!(release > 0 && release < loud.level);
    let mut decaying = loud;
    for time in (216..4000).step_by(16) {
        decaying = decaying.advance(Some((Stage::Listening, 0)), time, false);
    }
    assert_eq!(decaying.level, 0);
    assert_eq!(loud.advance(None,216,false).stage,Stage::Idle);
    assert_eq!(loud.advance(None,216,false).level,0);
    for stage in [Stage::Preparing,Stage::CheckingPhrase,Stage::VerifyingVoice,Stage::CheckingFace,Stage::Verified,Stage::Failed] {
        assert_eq!(Frame::from_peak(stage,32767,200,false).level,0);
        assert_eq!(loud.advance(Some((stage,32767)),216,false).level,0);
    }
    let mut settled=Frame::default();
    for time in (16..=2000).step_by(16) {settled=settled.advance(Some((Stage::Listening,1600)),time,false);}
    assert!(settled.level.abs_diff(Frame::from_peak(Stage::Listening,1600,2000,false).level)<=2);
    assert_eq!(quiet.visual_key(),Frame{time_ms:900,..quiet}.visual_key());
    let bytes=installer_layout::LOGIN_TEMPLATE_BYTES;
    let template=InstallerTemplate::parse_login(bytes).unwrap();
    let element=template.element(1,Role::LoginSecurityKey).unwrap();
    std::fs::create_dir_all("builds/validation/login-voice-feedback").unwrap();
    for (width,height) in [(1024,768),(1920,1080)] {
        let rect=installer_layout::scale_template_rect(element.frame,width,height);
        let rect=Rect{x:rect.left as i32,y:rect.top as i32,width:rect.width as u32,height:rect.height as u32};
        let mut pixels=vec![0;width*height];let mut target=display(&mut pixels,width,height);
        crate::ui::login_waves::publish(crate::ui::login_waves::Frame::default());
        render(&mut target,bytes,Frame::default());let idle=pixels.clone();
        render(&mut target,bytes,quiet);let silent=pixels.clone();
        render(&mut target,bytes,Frame{time_ms:900,..quiet});assert_eq!(pixels,silent);
        for stage in [Stage::Failed, Stage::Verified] {
            render(&mut target, bytes, Frame::from_peak(stage, 0, 200, false));
            assert_eq!(pixels, silent);
        }
        render(&mut target,bytes,loud);let speaking=pixels.clone();
        assert_ne!(silent,speaking);unchanged_outside(&idle,&speaking,width,rect);
        super::write_ppm(&format!("builds/validation/login-voice-feedback/{width}-listening.ppm"),&pixels,width,height);
        render(&mut target,bytes,quiet);
        feedback::publish(loud);
        assert!(target.animate_login_voice_feedback());
        assert_eq!(pixels,speaking);unchanged_outside(&silent,&pixels,width,rect);
        assert!(!target.animate_login_voice_feedback());
        feedback::publish(quiet);assert!(target.animate_login_voice_feedback());assert_eq!(pixels,silent);
        for stage in [Stage::Preparing,Stage::CheckingPhrase,Stage::VerifyingVoice,Stage::CheckingFace] {
            let frame=Frame::from_peak(stage,0,200,false);
            render(&mut target,bytes,frame);let processing=pixels.clone();
            assert_ne!(processing,speaking);unchanged_outside(&idle,&processing,width,rect);
            render(&mut target,bytes,Frame{time_ms:500,..frame});assert_ne!(pixels,processing);
            super::write_ppm(&format!("builds/validation/login-voice-feedback/{width}-stage-{}.ppm",stage as u8),&pixels,width,height);
            render(&mut target,bytes,Frame{reduced:true,..frame});let reduced=pixels.clone();
            render(&mut target,bytes,Frame{time_ms:900,reduced:true,..frame});assert_eq!(pixels,reduced);
        }
        render(&mut target,bytes,Frame{reduced:true,..loud});let reduced=pixels.clone();
        render(&mut target,bytes,Frame{time_ms:900,reduced:true,..loud});assert_eq!(pixels,reduced);
        feedback::publish(Frame::from_peak(Stage::Failed,32767,1000,false));
        assert!(target.animate_login_voice_feedback());
        // Explicit authored appearance and geometry retain the exact shared edge pixels.
        let mut authored=element;authored.frame.x=420;authored.frame.y=620;
        authored.surface_material=2;authored.corner_style=1;authored.corner_radius=14;authored.opacity=70;authored.text=b"";
        pixels.fill(0x0026180b);
        target.access_template_control_with_focus(authored,None,(0,0),Some(true));let surface=pixels.clone();
        pixels.fill(0x0026180b);
        assert!(target.login_voice_button(authored,true,loud,false));
        let r=installer_layout::scale_template_rect(authored.frame,width,height);
        let r=Rect{x:r.left as i32,y:r.top as i32,width:r.width as u32,height:r.height as u32};
        let lane=feedback::indicator(r);
        for (i,(a,b)) in surface.iter().zip(&pixels).enumerate() {
            let p=Point{x:(i%width)as i32,y:(i/width)as i32};
            if !lane.contains(p) {assert_eq!(a,b);}
        }
        unchanged_outside(&surface,&pixels,width,r);
    }
    feedback::set_biometrics_available(false);
    let (width,height)=(1024,768);
    let mut pixels=vec![0;width*height];let mut target=display(&mut pixels,width,height);
    render(&mut target,bytes,quiet);let quiet_pixels=pixels.clone();
    render(&mut target,bytes,loud);assert_ne!(pixels,quiet_pixels);
    let r=installer_layout::scale_template_rect(element.frame,width,height);
    unchanged_outside(&quiet_pixels,&pixels,width,Rect{x:r.left as i32,y:r.top as i32,width:r.width as u32,height:r.height as u32});
    super::write_ppm("builds/validation/login-voice-feedback/unavailable-listening.ppm",&pixels,width,height);
    feedback::publish(quiet);assert!(target.animate_login_voice_feedback());assert_eq!(pixels,quiet_pixels);
    feedback::set_biometrics_available(true);assert!(target.animate_login_voice_feedback());assert_ne!(pixels,quiet_pixels);
    feedback::publish(Frame::default());
}
