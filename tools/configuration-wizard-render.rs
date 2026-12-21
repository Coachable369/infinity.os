//! Host framebuffer proof of the actual authored first-boot compositor and native Inter painters.
use super::{DisplayDevice, Region};
#[cfg(studio_native_preview)]
#[path="../kernel/ui/installer_glass.rs"] mod installer_glass;
#[path="login-waves-render-test.rs"] pub(super) mod login_wave_tests;
#[path="login-voice-feedback-render-test.rs"] pub(super) mod login_voice_tests;
use super::primitives::FontSize;
use crate::ui::{geometry::Rect, installer_layout::{CONFIGURATION_TEMPLATE_BYTES, scale_template_rect},
    installer_template::{InstallerTemplate, InstallerTemplateRole as Role},
    panel_recipe::{Material, Surface}};

#[path="../kernel/core/bootstrap/access_style.rs"] mod access_style;
#[path="../kernel/core/bootstrap/configuration_circuits.rs"] mod configuration_circuits;
#[path="../kernel/core/bootstrap/access_view.rs"] mod access_view;
#[path="../kernel/core/bootstrap/access_input_view.rs"] mod access_input_view;
#[path="../kernel/core/bootstrap/face_setup_view.rs"] mod face_setup_view;
#[path="../kernel/core/bootstrap/voice_setup_view.rs"] mod voice_setup_view;
#[path="../kernel/core/bootstrap/login_voice_view.rs"] mod login_voice_view;
#[path="../kernel/core/bootstrap/face_scan_view.rs"] mod face_scan_view;
#[cfg(studio_native_preview)]
#[path="../kernel/core/bootstrap/access_scale.rs"] mod access_scale;
#[cfg(studio_native_preview)]
#[path="../kernel/core/bootstrap/access_panel.rs"] mod access_panel;
#[path="../kernel/core/bootstrap/onboarding_network_view.rs"] mod onboarding_network_view;
#[path="../kernel/core/bootstrap/template_font.rs"] mod template_font;
#[path="../kernel/core/bootstrap/template_text_view.rs"] mod template_text_view;
#[path="../kernel/core/bootstrap/template_compositor.rs"] mod template_compositor;
#[path="../kernel/core/bootstrap/installer_datetime_view.rs"] mod installer_datetime_view;
#[path="../kernel/core/bootstrap/installer_confirmation_view.rs"] mod installer_confirmation_view;

mod bootstrap {
    pub const SPLASH_BMP: &[u8] = include_bytes!("../assets/boot/infinity-eclipse-header-v1.bmp");
}
mod desktop {
    pub const ONBOARDING_BMP: &[u8] = include_bytes!("../assets/ui-design-kit/default/eclipse-access-wallpaper-v1.bmp");
}
mod installer {
    pub(super) use super::super::installer_text_view::*;
    pub const DATE_TIME_WORLD_BMP: &[u8] = include_bytes!("../assets/boot/infinity-time-zone-map-v1.bmp");
    pub const INSTALLER_MASTHEAD_BMP: &[u8] = include_bytes!("../assets/boot/infinity-installer-masthead-v2.bmp");
    pub const INSTALLER_WELCOME_MASTHEAD_BMP: &[u8] = include_bytes!("../assets/boot/infinity-installer-masthead-v1.bmp");
    pub const INSTALLER_PROGRESS_HERO_BMP: &[u8] = include_bytes!("../assets/boot/infinity-installer-progress-hero-v1.bmp");
}

// ------------------------=
// FUNC: display
// DESC: Supplies only a memory framebuffer transport to unchanged production display methods.
// ------------------=
fn display(pixels: &mut [u32], width: usize, height: usize) -> DisplayDevice {
    DisplayDevice {buffer:pixels.as_mut_ptr(),width,height,stride:width,format:0,render_clip:None,
        fast_motion_frame:false,submissions:0,template_typography: [0; 3], recording_surface: false}
}

// ------------------------=
// FUNC: verify_face
// DESC: Exercises actual authored enrollment pixels, rigid poses, transparent scan material, bounded restoration and reduced motion.
// ------------------=
pub(super) fn verify_face() {
    use crate::ui::face_scan_motion::{Frame,Pose,VisualState as V};
    verify_face_capture_feedback();
    face_scan_view::verify_rigid_geometry();
    std::fs::create_dir_all("builds/validation/face-enrollment-v3/rotation").unwrap();
    for (width,height) in [(1280,800),(1672,941),(1920,1080)] {
        let mut pixels=vec![0x00090f26;width*height];
        let mut d=display(&mut pixels,width,height);
        d.face_mask_hide();
        let mut state=crate::runtime::face_setup::Setup::new();
        state.begin(1,2,[3;32],"Everyday",100).unwrap();
        state.accept(crate::runtime::face_setup::wire::Report::new(state.control().command_id,
            crate::runtime::face_setup::wire::READY,0,0,0),101).unwrap();
        d.paint_bitmap_cover_rect(desktop::ONBOARDING_BMP,0,0,width,height);
        d.face_setup_frame_state(b"Everyday",1,false,&state,true);
        let mask=crate::ui::face_setup_layout::Layout::new(width,height).mask;
        let baseline=pixels.clone();
        for (name,visual,time) in [("front",V::Photo(Pose::Front),650),
            ("left",V::Photo(Pose::SubjectLeft),1300),("right",V::Photo(Pose::SubjectRight),1900),
            ("quarter",V::Verifying,1200),("reverse",V::Verifying,2400),
            ("three-quarter",V::Verifying,3600),("complete",V::Complete,0),
            ("retry",V::Retry(Pose::SubjectLeft),0),("failed",V::Failed,0)] {
            d.face_mask_frame(mask,Frame::at(visual,time,false));
            assert_face_damage(&baseline,&pixels,width,mask);
            write_ppm(&format!("builds/validation/face-enrollment-v3/native-{width}-{name}.ppm"),&pixels,width,height);
        }
        let front=Frame::at(V::Photo(Pose::Front),900,false);
        d.face_mask_frame(mask,front);let a=pixels.clone();
        d.face_mask_frame(mask,Frame::at(V::Verifying,3600,false));
        d.face_mask_frame(mask,front);assert_eq!(pixels,a,"repeated frame accumulated old mesh or scan pixels");
        let mut quiet=front;quiet.scanning=false;
        d.face_mask_frame(mask,quiet);assert_ne!(pixels,a,"traveling scan did not illuminate the face");
        for visual in [V::Photo(Pose::Front),V::Photo(Pose::SubjectLeft),V::Photo(Pose::SubjectRight),V::Verifying] {
            d.face_mask_frame(mask,Frame::at(visual,0,true));let reduced=pixels.clone();
            d.face_mask_frame(mask,Frame::at(visual,3600,true));assert_eq!(pixels,reduced);
        }
        // Camera and status repaints retain the last drawn pose until the next motion tick.
        for time in [0,1200,2400,3600] {
            d.face_mask_frame(mask,Frame::at(V::Verifying,time,false));let expected=pixels.clone();
            d.paint_bitmap_cover_rect(desktop::ONBOARDING_BMP,0,0,width,height);
            d.face_setup_frame_state(b"Everyday",1,false,&state,true);
            assert_eq!(pixels,expected,"full scene repaint reset the cached pose");
        }
        if width==1672 {
            let start=std::time::Instant::now();
            for index in 0..60 {
                d.face_mask_frame(mask,Frame::at(V::Verifying,index*80,false));
                let crop=face_crop(&pixels,width,mask);
                write_ppm(&format!("builds/validation/face-enrollment-v3/rotation/{index:03}.ppm"),
                    &crop,mask.width as usize,mask.height as usize);
            }
            println!("60 production mask frames: {:?}",start.elapsed());
        }
        // Hidden components and a stale cached rectangle after viewport shrink never write.
        let before=pixels.clone();d.width=mask.x as usize+1;
        d.face_mask_frame(mask,front);assert_eq!(pixels,before);d.width=width;
        d.face_mask_frame(mask,front);assert_eq!(pixels,before);
        d.face_mask_hide();d.face_mask_frame(mask,front);assert_eq!(pixels,before);
    }
    verify_face_material();
}

// ------------------------=
// FUNC: assert_face_damage
// DESC: Requires pixel changes to remain within the actual authored mask rectangle.
// ------------------=
fn assert_face_damage(before:&[u32],after:&[u32],width:usize,mask:Rect) {
    for (index,(&old,&new)) in before.iter().zip(after).enumerate() {
        if old!=new {assert!(mask.contains(crate::ui::geometry::Point{x:(index%width) as i32,y:(index/width) as i32}));}
    }
}

// ------------------------=
// FUNC: face_crop
// DESC: Extracts unchanged production pixels for a compact full-turn evidence sequence.
// ------------------=
fn face_crop(pixels:&[u32],width:usize,mask:Rect)->Vec<u32> {
    let mut crop=Vec::with_capacity(mask.width as usize*mask.height as usize);
    for y in mask.y as usize..mask.bottom() as usize {
        crop.extend_from_slice(&pixels[y*width+mask.x as usize..y*width+mask.right() as usize]);
    }
    crop
}

// ------------------------=
// FUNC: verify_face_material
// DESC: Verifies transparent interiors, authored opacity and clip preservation through the production painter.
// ------------------=
fn verify_face_material() {
    use crate::ui::face_scan_motion::{Frame,Pose,VisualState as V};
    let (width,height)=(600,700);let mask=Rect{x:30,y:30,width:540,height:640};
    let mut pixels=vec![0x00382614;width*height];let backdrop=pixels.clone();
    let mut d=display(&mut pixels,width,height);d.face_mask_hide();
    d.face_mask_base(mask,V::Review,255);
    let solid=pixels.clone();
    let center=Rect{x:180,y:220,width:240,height:220};
    let mut untouched=0;
    for y in center.y as usize..center.bottom() as usize {for x in center.x as usize..center.right() as usize {
        let p=pixels[y*width+x];if p==backdrop[y*width+x] {untouched+=1;}
    }}
    assert!(untouched>center.width as usize*center.height as usize/2,"triangle interiors became opaque");
    pixels.copy_from_slice(&backdrop);d.face_mask_base(mask,V::Review,128);
    let energy=|buffer:&[u32]|->u64 {buffer.iter().zip(&backdrop).map(|(&a,&b)| [0,8,16].into_iter()
        .map(|shift|((a>>shift)&255).abs_diff((b>>shift)&255) as u64).sum::<u64>()).sum()};
    assert!(energy(&pixels)<energy(&solid));
    pixels.copy_from_slice(&backdrop);d.face_mask_base(mask,V::Review,0);assert_eq!(pixels,backdrop);
    d.face_mask_base(mask,V::Review,255);let before=pixels.clone();
    let clip=Rect{x:210,y:250,width:160,height:140};
    d.set_render_clip(clip.x as usize,clip.y as usize,clip.width as usize,clip.height as usize);
    d.face_mask_frame(mask,Frame::at(V::Verifying,1200,false));
    assert_ne!(pixels,before);assert_face_damage(&before,&pixels,width,clip);d.render_clip=None;
    d.face_mask_frame(mask,Frame::at(V::Review,0,false));assert_eq!(pixels,solid);
    d.set_render_clip(clip.x as usize,clip.y as usize,clip.width as usize,clip.height as usize);
    for y in clip.y as usize..clip.bottom() as usize {for x in clip.x as usize..clip.right() as usize {
        pixels[y*width+x]=backdrop[y*width+x];
    }}
    d.face_mask_base(mask,V::Review,255);d.render_clip=None;
    d.face_mask_frame(mask,Frame::at(V::Review,0,false));
    assert_eq!(pixels,solid,"partial scene reconstruction contaminated the clean mask backdrop");
    write_ppm("builds/validation/face-enrollment-v3/material-quiet.ppm",&pixels,width,height);
    let mut active=Frame::at(V::Photo(Pose::Front),1200,false);
    active.scanning=false; // Isolate the connectors and node cores from the bright scan band.
    d.face_mask_frame(mask,active);
    let mut blue=0;let mut white=0;
    for y in center.y as usize..center.bottom() as usize {for x in center.x as usize..center.right() as usize {
        let p=pixels[y*width+x];let (r,g,b)=(p&255,(p>>8)&255,(p>>16)&255);
        if p!=backdrop[y*width+x] && b>r+40 && g>r+10 {blue+=1;}
        if r>45 && g>r && b>g && b-r<45 && g-r<30 {white+=1;}
    }}
    write_ppm("builds/validation/face-enrollment-v3/material-active.ppm",&pixels,width,height);
    assert!(blue>500 && white>10,
        "active material requires distinct blue edges and ice-white nodes: blue={blue}, white={white}, untouched={untouched}");
    assert!(energy(&pixels)>energy(&solid),"Review must subdue the active mask illumination");
}

// ------------------------=
// FUNC: verify_face_capture_feedback
// DESC: Checks production thumbnail pixels through capture, analysis, rejection and acceptance; synthetic RGB is not recognition evidence.
// ------------------=
fn verify_face_capture_feedback() {
    use crate::runtime::face_setup::{Setup,PhotoStatus,PREVIEW_BYTES,wire as p};
    for (width,height) in [(1280,800),(1920,1080),(3840,2160)] {
        let mut pixels=vec![0;width*height];let mut d=display(&mut pixels,width,height);
        let l=crate::ui::face_setup_layout::Layout::new(width,height);
        let template=InstallerTemplate::parse(CONFIGURATION_TEMPLATE_BYTES).unwrap();
        let slot=crate::ui::face_setup_layout::binding(&template,b"facePhoto0",width,height).unwrap();
        let center=(slot.y as usize+slot.height as usize/2)*width+slot.x as usize+slot.width as usize/2;
        use crate::ui::face_scan_motion::{Pose,VisualState};
        let mut state=Setup::new();
        assert_eq!(face_setup_view::face_visual_state(&state,true),VisualState::Idle);
        state.begin(1,2,[3;32],"Everyday",100).unwrap();
        assert_eq!(face_setup_view::face_visual_state(&state,true),VisualState::Preparing);
        state.accept(p::Report::new(state.control().command_id,p::READY,0,0,0),101).unwrap();
        assert_eq!(face_setup_view::face_visual_state(&state,true),VisualState::Photo(Pose::Front));
        assert_eq!(face_setup_view::face_visual_state(&state,false),VisualState::Unavailable(Pose::Front));
        state.capture(102).unwrap();
        d.paint_bitmap_cover_rect(desktop::ONBOARDING_BMP,0,0,width,height);
        d.face_setup_frame_state(b"Everyday",1,false,&state,true);
        assert_ne!(pixels[center],0x002a2a2a);
        for attempt in 0..2 {
            let id=state.control().command_id;
            for offset in (0..PREVIEW_BYTES).step_by(3840) {state.write_preview(id,offset,&[42;3840],103+attempt*10).unwrap();}
            assert_eq!(state.photo_status(0),PhotoStatus::Checking);
            d.paint_bitmap_cover_rect(desktop::ONBOARDING_BMP,0,0,width,height);
            d.face_setup_frame_state(b"Everyday",1,false,&state,true);
            assert_eq!(pixels[center],0x002a2a2a);
            if attempt==0 {
                state.accept(p::Report::new(id,p::REJECTED,214,0,0),104).unwrap();
                assert_eq!(face_setup_view::face_visual_state(&state,true),VisualState::Retry(Pose::Front));
                d.paint_bitmap_cover_rect(desktop::ONBOARDING_BMP,0,0,width,height);
                d.face_setup_frame_state(b"Everyday",1,false,&state,true);
                assert_ne!(pixels[center],0x002a2a2a);
                state.capture(112).unwrap();
            } else {
                state.accept(p::Report::new(id,p::READY,0,1,0),114).unwrap();
                d.paint_bitmap_cover_rect(desktop::ONBOARDING_BMP,0,0,width,height);
                d.face_setup_frame_state(b"Everyday",1,false,&state,true);
                assert_eq!(state.photo_status(0),PhotoStatus::Accepted);
                assert_eq!(pixels[center],0x002a2a2a);
            }
        }
        // Advancing to either side must retain the accepted front view; each slot
        // publishes its own camera evidence rather than an empty-state pose guide.
        for slot_index in 1..3 {
            assert_eq!(face_setup_view::face_visual_state(&state,true),VisualState::Photo(
                if slot_index==1 {Pose::SubjectLeft}else{Pose::SubjectRight}));
            state.capture(120+slot_index as u64*10).unwrap();
            let id=state.control().command_id;
            let shade=42+slot_index as u8*50;
            for offset in (0..PREVIEW_BYTES).step_by(3840) {
                state.write_preview(id,offset,&[shade;3840],121+slot_index as u64*10).unwrap();
            }
            state.accept(p::Report::new(id,if slot_index==2 {p::REVIEW}else{p::READY},0,slot_index as u32+1,0),122+slot_index as u64*10).unwrap();
            d.face_setup_frame_state(b"Everyday",1,false,&state,true);
            assert_eq!(pixels[center],0x002a2a2a);
            let id=if slot_index==1 {b"facePhoto1"}else{b"facePhoto2"};
            let r=crate::ui::face_setup_layout::binding(&template,id,width,height).unwrap();
            let pixel=(r.y as usize+r.height as usize/2)*width+r.x as usize+r.width as usize/2;
            assert_eq!(pixels[pixel],u32::from(shade)*0x010101);
        }
        use crate::ui::face_scan_motion::{Frame,VisualState as V};
        assert_eq!(face_setup_view::face_visual_state(&state,true),V::Review);
        d.face_mask_frame(l.mask,Frame::at(V::Review,0,false));let before=pixels.clone();
        d.face_mask_frame(l.mask,Frame::at(V::Review,1700,false));assert_eq!(pixels,before);
        state.verify(200).unwrap();
        for comparison in 0..3 {
            assert_eq!(face_setup_view::face_visual_state(&state,true),V::Verifying);
            if comparison<2 {state.accept(p::Report::new(state.control().command_id,
                p::VERIFYING,0,3,comparison+1),201+comparison as u64).unwrap();}
        }
        state.accept(p::Report::new(state.control().command_id,p::FAILED,104,3,2),210).unwrap();
        assert_eq!(face_setup_view::face_visual_state(&state,true),V::Failed);
        state.cancel();assert_eq!(face_setup_view::face_visual_state(&state,true),V::Cancelled);
    }
}

#[derive(Clone,Copy)]
pub(crate) struct DraftServiceState {
    pub simulated:bool,pub confirmation:bool,pub percent:u8,pub zone:u8,pub date_focus:u8,pub date_part:u8,
    pub expanded:Option<usize>,pub scroll:usize,pub control:usize,
    pub wave_time: u32, pub wave_level: u16,
    pub login_voice_stage:u8, pub login_voice_level:u16, pub login_voice_time:u32, pub login_reduced:bool,
    pub face_stage:u8, pub face_time:u32, pub face_reduced:bool,
}
impl Default for DraftServiceState {
    // ------------------------=
    // FUNC: default
    // DESC: Defines explicitly simulated service values; preview rendering never reads or changes clock, identity or installation services.
    // ------------------=
    fn default()->Self {Self{simulated:false,confirmation:false,percent:42,zone:3,date_focus:2,date_part:0,
        expanded:None,scroll:0,control:0,wave_time:0,wave_level:0,
        login_voice_stage:0,login_voice_level:0,login_voice_time:0,login_reduced:false,
        face_stage:0,face_time:0,face_reduced:false}}
}

// ------------------------=
// FUNC: dashboard_fixture
// DESC: Supplies visibly simulated immutable dashboard values without creating network or node services in the renderer.
// ------------------=
pub(crate) fn dashboard_fixture(section:usize)->Option<crate::settings_dashboard_view::DashboardSnapshot> {
    use crate::settings_dashboard_view::*;
    match section {
        6=>Some(DashboardSnapshot::Network(NetworkDashboardSnapshot{
            status:NetworkStatusSnapshot{active_profile:1,link_only:false,interfaces:1,addresses:1,routes:1,policies:2},
            active_connections:3,setup:NetworkSetupSnapshot{selected:SetupMode::Automatic,wired_available:true,wireless_available:false},
            interface:Some(NetworkInterfaceSnapshot{enabled:true,link:LinkState::Up,hardware_address:true,maximum_frame_size:1500}),
            static_address:Some(AddressSnapshot{address:Some([192,0,2,10]),prefix_length:24}),
            default_route:Some(RouteSnapshot{next_hop:Some([192,0,2,1]),metric:100,is_static:true}),
            resolver_enabled:true,resolver_primary:Some([192,0,2,53]),resolver_secondary:None,default_policy:PolicyAction::Ask})),
        7=>Some(DashboardSnapshot::Nodes(NodeDashboardSnapshot{identity_ready:true,counts:[3,2,1,1,2,1,2,4],selected:true,
            verification:Some(NodeVerificationSnapshot{code:123456,fingerprint:[0x5a;32],remaining:90,state:VerificationState::Local}),
            policy_offset:0,policy:Some([0;12])})),
        _=>None,
    }
}

// ------------------------=
// FUNC: settings_preview_window
// DESC: Derives a simulated native Settings window from the draft console and its authored row count.
// ------------------=
#[cfg(studio_native_preview)]
fn settings_preview_window(template:&InstallerTemplate<'_>,screen:u8,state:DraftServiceState)->Result<crate::ui::system_layout::SettingsWindowState,String> {
    let console=template.element(screen,Role::Console).ok_or("Settings preview requires a Console role")?;
    let rows=template.element_count(screen).unwrap_or(0);
    let row_count=(0..rows).filter(|index|template.element_at(screen,*index)
        .is_some_and(|element|element.role==Role::SettingsRowLabel as u8)).count();
    Ok(crate::ui::system_layout::SettingsWindowState{x:i32::from(console.frame.x),y:i32::from(console.frame.y),
        width:i32::from(console.frame.width),height:i32::from(console.frame.height),maximized:false,
        expanded_row:state.expanded,scroll_offset:state.scroll,control_focus:state.control,row_count})
}

// ------------------------=
// FUNC: draft_geometry
// DESC: Exports production-computed Settings layer bounds so Studio selections cannot drift from remapped native controls.
// ------------------=
#[cfg(studio_native_preview)]
pub(crate) fn draft_geometry(bytes:&[u8],kind:u8,screen:u8,width:usize,height:usize,state:DraftServiceState)->Result<String,String> {
    if kind!=2 || !state.simulated || !(crate::settings_view::supports_basic_section(usize::from(screen-1)) || matches!(screen,2|3|7|8|9)) {
        return Ok("[]".into());
    }
    let template=InstallerTemplate::parse_settings(bytes).map_err(|_|"Invalid Settings template")?;
    let window=settings_preview_window(&template,screen,state)?;
    let layout=crate::ui::system_layout::SystemLayout::new(width,height);
    let mut result=String::from("[");
    for index in 0..template.element_count(screen).unwrap_or(0) {
        let element=template.element_at(screen,index).ok_or("Invalid Settings layer")?;
        let Some(r)=layout.settings_element_geometry(window,usize::from(screen-1),element.id) else{continue;};
        if result.len()>1 {result.push(',');}
        let id=element.id.iter().enumerate().map(|(index,byte)|format!("{}{:02x}",
            if [4,6,8,10].contains(&index){"-"}else{""},byte)).collect::<String>();
        result.push_str(&format!("{{\"id\":\"{id}\",\"x\":{},\"y\":{},\"width\":{},\"height\":{}",r.x,r.y,r.width,r.height));
        if crate::ui::installer_template::settings_row_child_role(element.role) {
            if let Some((_,row))=crate::ui::settings_template::element_identity(usize::from(screen-1),element.parent_id) {
                let section=usize::from(screen-1);
                let parent=if element.role==Role::SettingsRowAction as u8 {
                    layout.settings_action_geometry(window,section,row).map(|action|action.parent)
                }else{
                    let role=match element.role{34=>Role::SettingsSummaryDescription,35=>Role::SettingsDetailDescription,
                        36=>Role::SettingsDetailSurface,37=>Role::SettingsSliderTrack,_=>Role::SettingsSliderThumb};
                    layout.settings_row_child_geometry(window,section,row,role,14,119).map(|child|child.parent)
                };
                if let Some(parent)=parent {
                    result.push_str(&format!(",\"parentBounds\":{{\"x\":{},\"y\":{},\"width\":{},\"height\":{}}}",parent.x,parent.y,parent.width,parent.height));
                    let geometry=layout.settings_window_geometry_for_section(window,section);
                    let viewport=geometry.viewport;
                    result.push_str(&format!(",\"viewportBounds\":{{\"x\":{},\"y\":{},\"width\":{},\"height\":{}}},\"revealScroll\":{},\"maximumScroll\":{}",
                        viewport.x,viewport.y,viewport.width,viewport.height,
                        layout.settings_reveal_scroll(window,section),geometry.maximum_scroll));
                }
            }
        }
        result.push('}');
    }
    result.push(']');Ok(result)
}

// ------------------------=
// FUNC: render_draft
// DESC: Produces an unsaved editor frame through the same production template, image, native font and surface painters used at boot.
// ------------------=
#[cfg(studio_native_preview)]
pub(super) fn render_draft(bytes:&[u8],kind:u8,screen:u8,width:usize,height:usize,
    background:&[u8],focus:usize,pressed:bool,phase:Option<u64>,state:DraftServiceState)->Result<Vec<u8>,String> {
    let template=if kind==5 {InstallerTemplate::parse_desktop(bytes)}else if kind==4 {InstallerTemplate::parse_login(bytes)}else if kind==3 {InstallerTemplate::parse_boot(bytes)}else if kind==2 {InstallerTemplate::parse_settings(bytes)}else{InstallerTemplate::parse(bytes)}
        .map_err(|error|format!("Invalid native template: {error:?}"))?;
    if template.element_count(screen).is_none() {return Err("Unknown template screen".into());}
    if kind==0 {
        template_compositor::INSTALL_PHASE.store(phase.map_or(0,|ms|1+(ms/50%2400) as usize),std::sync::atomic::Ordering::Relaxed);
        template_compositor::INSTALL_DETAILS.store(state.expanded.is_some(),std::sync::atomic::Ordering::Relaxed);
    }
    let motion_key=(u32::from(screen)<<8)|focus as u32;
    access_style::animate(motion_key,0,pressed,phase.is_none());
    access_style::animate(motion_key,phase.unwrap_or(1000),pressed,phase.is_none());
    let mut pixels=vec![0u32;width*height];
    let mut target=display(&mut pixels,width,height);
    target.paint_bitmap_cover_rect(background,0,0,width,height);
    let pointer=template.element(screen,Role::PrimaryButton)
        .map(|element|(i32::from(element.frame.x)+1,i32::from(element.frame.y)+1,pressed));
    let navigation=Some((focus,true,if pressed {pointer}else{None}));
    let live_details=template.element(screen,Role::LiveDetails).map(|element|element.text);
    let offsets=[0,-480,-420,-360,-300,-240,0,60,330,480,540,600];
    let date_time=if kind==0 && screen==5 && state.simulated {
        Some((crate::storage::DateTimeConfiguration{year:2026,month:10,day:21,hour:14,minute:30,second:0,
            time_zone_id:u16::from(state.zone),utc_offset_minutes:offsets[usize::from(state.zone)]},usize::from(state.date_part)))
    }else{None};
    let navigation=if date_time.is_some() {Some((usize::from(state.date_focus),true,None))}else{navigation};
    let mut settings_rendered=false;
    if kind==2 && state.simulated && matches!(screen,2|9) {
        let section=usize::from(screen-1);
        let window=settings_preview_window(&template,screen,state)?;
        let scale=target.ui_scale();
        let chrome=target.paint_settings_chrome(section,window,scale);
        let viewport=chrome.geometry.viewport;
        let old=target.render_clip;
        target.intersect_render_clip(viewport.x.max(0)as usize,viewport.y.max(0)as usize,viewport.width as usize,viewport.height as usize);
        if screen==2 {target.paint_settings_worldshift(window,scale);}
        for row in 0..window.row_count {
            let label=crate::ui::settings_template::role_at(section,Role::SettingsRowLabel,row).map_or(&[][..],|e|e.text);
            let value=crate::ui::settings_template::role_at(section,Role::SettingsRowValue,row).map_or(&[][..],|e|e.text);
            let geometry=target.paint_settings_row_summary(section,row,label,value,window,scale,chrome);
            if screen==9 && row>=5 {
                let bounds=crate::ui::system_layout::SystemLayout::new(width,height).settings_row_element_geometry(window,section,row,Role::SettingsDisclosure).unwrap_or(geometry.summary);
                target.precision_radio(crate::ui::geometry::Rect{height:bounds.width,..bounds},false,false,Material{fill:chrome.primary,edge:chrome.outline,opacity:255,edge_opacity:255,focus:0,pressed:false,scale});
            }
            if window.expanded_row==Some(row) {
                if section==1 && matches!(row,2|3) { target.settings_color_picker(window,scale,row==2); }
                else { target.paint_settings_detail_description(section,row,geometry.detail,scale,window); }
            }
        }
        target.render_clip=old;
        target.render_settings_overflow_chrome(chrome.geometry,window,scale,chrome.outline);
        target.precision_window_frame(chrome.geometry.window,true,scale);
        settings_rendered=true;
    }
    if kind==2 && state.simulated && screen==3 {
        let window=settings_preview_window(&template,screen,state)?;
        target.render_accounts_view(window,target.ui_scale(),&crate::accounts_native_render_tests::fixture());
        let geometry=crate::ui::system_layout::SystemLayout::new(width,height).settings_window_geometry_for_section(window,2);
        target.precision_window_frame(geometry.window,true,target.ui_scale());
        settings_rendered=true;
    }
    if kind==2 && state.simulated && crate::settings_view::supports_basic_section(usize::from(screen-1)) {
        let window=settings_preview_window(&template,screen,state)?;
        let layout=crate::ui::system_layout::SystemLayout::new(width,height);
        let interaction=window.expanded_row.and_then(|row|layout.settings_action_geometry(window,usize::from(screen-1),row))
            .filter(|action|action.visible&&action.clip.intersects(action.bounds)&&focus==1)
            .map(|action|crate::ui::app_launcher::window_controls::Highlight{rect:action.bounds,pressed});
        crate::ui::app_launcher::window_controls::publish(interaction);
        let preview_value:&[u8]=if screen==5{b"15 minutes"}else if screen==6{b"1920 x 1080"}else{b"Preview machine"};
        settings_rendered=target.render_basic_settings_view(usize::from(screen-1),preview_value,window,target.ui_scale(),
            crate::settings_view::BasicSettingsSnapshot{audio_input:true,audio_output:true,local_only:true,output_voice:b"Heart (female)",face_login_enabled:true,chat_enabled:true,chat_model:b"Hermes 3 Llama 3.2 3B",
                voice_enabled:true,wake_word:b"Infinity",speech_enabled:true,
                preferences:crate::ui::input_preferences::Preferences::defaults(),timeout_minutes:15,timeout_maximum:120});
        crate::ui::app_launcher::window_controls::publish(None);
        let geometry=crate::ui::system_layout::SystemLayout::new(width,height)
            .settings_window_geometry_for_section(window,usize::from(screen-1));
        target.precision_window_frame(geometry.window,true,target.ui_scale());
    }
    if kind==2 && state.simulated {
        if let Some(snapshot)=dashboard_fixture(usize::from(screen-1)) {
            let window=settings_preview_window(&template,screen,state)?;
            settings_rendered=target.render_dashboard_settings_view(usize::from(screen-1),b"Preview",window,target.ui_scale(),snapshot);
            let geometry=crate::ui::system_layout::SystemLayout::new(width,height)
                .settings_window_geometry_for_section(window,usize::from(screen-1));
            target.precision_window_frame(geometry.window,true,target.ui_scale());
        }
    }
    if kind==5 {
        let launcher_scene = crate::ui::desktop_template::bound_scene(81)==Some(screen);
        let ai_geometry = (screen == 3).then(|| crate::ui::system_layout::SystemLayout::new(width,height).ai_chat_geometry(false));
        let offset = ai_geometry.as_ref().and_then(|g| crate::ui::desktop_template::bounds(3,2,width,height)
            .map(|base| (g.panel.x-base.x,g.panel.y-base.y)));
        if !launcher_scene && !target.desktop_template_scene(bytes,screen,&[],offset,true,if screen==3 {&[65,66,67,68,69,70,71]}else{&[]}) {
            return Err("Native desktop scene rejected the template".into());
        }
        if screen==2 {
            if let Some(panel)=crate::ui::desktop_template::bounds(2,2,width,height) {
                target.overview_charts(panel,[36,68]);
                target.widget_grip(panel.x.max(0) as usize,panel.y.max(0) as usize,target.ui_scale());
            }
        }
        if let Some(geometry) = ai_geometry {
            let scale=target.ui_scale();
            target.widget_grip(geometry.panel.x.max(0) as usize,geometry.panel.y.max(0) as usize,scale);
            target.ai_widget_header(geometry,b"Say Infinity",false,false,scale,(134,199,255));
            target.ai_widget_model(geometry.model,b"Hermes 3 Llama 3.2 3B",scale);
            target.desktop_bound_surface(67,geometry.timeline);
            target.ai_widget_empty_timeline(geometry.timeline,scale);
            target.ai_widget_composer(geometry.composer,b"",0,None,scale,(134,199,255));
            target.ai_widget_send(geometry.send,false,scale);
        }
        if launcher_scene {
            target.paint_app_launcher(target.ui_scale(),b"",0);
            target.native_dock(target.ui_scale(),false);
        }
    } else if kind==4 {
        crate::ui::login_waves::publish(crate::ui::login_waves::Frame { time_ms:state.wave_time, level:state.wave_level });
        crate::ui::login_voice_feedback::publish(crate::ui::login_voice_feedback::Frame::from_peak(
            crate::ui::login_voice_feedback::Stage::decode(state.login_voice_stage).ok_or("Invalid login feedback stage")?,
            state.login_voice_level,state.login_voice_time,state.login_reduced));
        if !target.login_template_scene_motion(bytes, b"Alex Morgan", b"", focus,
            Some(crate::ui::authentication_motion::presentation_at(phase.unwrap_or(0).min(2400) as u16))) {
            return Err("Native login scene rejected the template".into());
        }
    } else if kind==3 {
        if !target.boot_template_scene(bytes,screen,if state.simulated {usize::from(state.percent)}else{100},b"",phase.unwrap_or(2400) as usize) {
            return Err("Native boot scene rejected the template".into());
        }
    } else if kind==1 {
        if screen==10 {
            if !target.voice_template_frame(bytes,focus,crate::ui::voice_setup_layout::Stage::Ready,0,0) { return Err("Native voice enrollment rejected template".into()); }
        } else if screen==9 {
            // Only decorative presentation is simulated. Setup stays empty, so
            // the preview never invents captures, verification or saved identity.
            let visual=crate::ui::face_scan_motion::VisualState::preview(state.face_stage)
                .ok_or("Invalid face preview stage")?;
            if !target.face_template_frame_visual(bytes,b"Everyday",focus,false,
                &crate::runtime::face_setup::Setup::new(),true,visual) {
                return Err("Native facial enrollment scene rejected the template".into());
            }
            if let Some(rect)=crate::ui::face_setup_layout::binding(&template,b"faceMesh",width,height) {
                target.face_mask_frame(rect,crate::ui::face_scan_motion::Frame::at(
                    visual,u64::from(state.face_time),state.face_reduced));
            }
        } else {
        let network=if screen==7 {Some(onboarding_network_view::NetworkViewState{selected:0,connected:true,
            wired_detail:b"Connected link detected",wireless_detail:b"No wireless adapter detected"})}else{None};
        if !target.configuration_template_scene_data(bytes,usize::from(screen-1),focus,
            template_compositor::ConfigurationViewState{input:b"",masked:screen==5,validation_error:false,network}) {
            return Err("Native configuration composition rejected the scene".into());
        }
        }
    } else if !settings_rendered && !target.template_scene_data_with_date_time(bytes,screen,navigation,true,false,live_details,
        if state.simulated {Some((usize::from(state.percent),b"Simulated installation progress"))}else{None},kind==1,kind==2,date_time) {
        return Err("Native template composition rejected the scene".into());
    }
    if kind==0 && screen==7 && template.element_by_identifier(7,b"confirmEraseTitle").is_none() && state.simulated && state.confirmation {
        target.installer_confirmation_popup(focus,if pressed {700}else{-1},if pressed {568}else{-1},pressed);
    }
    if kind==1 {
        if let Some(card)=template.element(screen,Role::Console).filter(|element|!element.hidden && element.opacity>0) {
            target.access_template_panel_glow(card);
            let frame=scale_template_rect(card.frame,width,height);
            target.access_panel_entrance((frame.left,frame.top,frame.width,frame.height),true);
        }
    }
    let mut rgba=Vec::with_capacity(width*height*4);
    for pixel in pixels {rgba.extend_from_slice(&[(pixel&255)as u8,((pixel>>8)&255)as u8,((pixel>>16)&255)as u8,255]);}
    Ok(rgba)
}

// ------------------------=
// FUNC: role_pixels
// DESC: Checks actual template-control pixels against explicit semantic surfaces despite arbitrary colors and extreme aspect ratios.
// ------------------=
fn role_pixels() -> usize {
    let template=InstallerTemplate::parse(CONFIGURATION_TEMPLATE_BYTES).unwrap();
    let mut comparisons=0;
    access_style::animate(0x400,0,false,true);
    for (role,kind) in [(Role::BackButton,Surface::Secondary),(Role::PrimaryButton,Surface::Primary),
        (Role::Input,Surface::Field)] {
        for (w,h) in [(280,38),(70,100)] {
            let mut element=template.element(5,role).unwrap();
            element.frame=crate::ui::installer_template::InstallerTemplateRect{x:20,y:20,width:w,height:h};
            element.fill=[42,71,102,219];element.border=[134,199,255,255];
            element.opacity=100;element.text=b"";
            element.surface_material=1;element.corner_style=1;element.corner_radius=12;
            let rect=scale_template_rect(element.frame,400,300);
            let mut actual=vec![0x251407;400*300];
            let mut expected=actual.clone();
            display(&mut actual,400,300).access_template_control(element,None,(0,0));
            if role == Role::Input {
                display(&mut expected,400,300).app_input_surface(Rect{x:rect.left as i32,y:rect.top as i32,
                    width:rect.width as u32,height:rect.height as u32},false,1);
            } else {
            display(&mut expected,400,300).precision_surface_styled(Rect{x:rect.left as i32,y:rect.top as i32,
                width:rect.width as u32,height:rect.height as u32},kind,Material{fill:(42,71,102),
                edge:(134,199,255),opacity:219,edge_opacity:255,focus:0,pressed:false,scale:1},
                crate::ui::panel_recipe::SurfaceStyle{material:1,corners:1,radius:12,fill:None,border:None});
            }
            assert!(actual==expected,"role {} surface mismatch at {w}x{h}",role as u8);
            comparisons+=actual.len();
        }
    }
    comparisons
}

// ------------------------=
// FUNC: authored_progress_pixels
// DESC: Proves saved font, fill, rim, opacity and bounds affect real installation progress pixels rather than an unrelated preview control.
// ------------------=
fn authored_progress_pixels() {
    let template=InstallerTemplate::parse(crate::ui::installer_layout::INSTALLER_TEMPLATE_BYTES).unwrap();
    let mut element=template.element(8,Role::ProgressBar).unwrap();
    element.frame=crate::ui::installer_template::InstallerTemplateRect{x:100,y:100,width:800,height:300};
    element.font_size=18;element.fill=[62,111,255,255];element.border=[134,199,255,255];
    element.opacity=100;element.corner_style=1;element.surface_material=1;element.text=b"Preparing installation";
    let (width,height)=(640,500);
    let rect=scale_template_rect(element.frame,width,height);
    let render=|element| {
        let mut pixels=vec![0x251407;width*height];
        display(&mut pixels,width,height).template_element_in_rect(element,None,None,rect);
        pixels
    };
    let original=render(element);
    let mut large=element;large.font_size=48;
    let larger=render(large);
    let white_pixels=|pixels:&[u32]|pixels.iter().filter(|pixel|
        (**pixel&255)>220 && ((**pixel>>8)&255)>220 && ((**pixel>>16)&255)>220).count();
    assert!(white_pixels(&larger)>white_pixels(&original)+20);
    let mut colored=element;colored.fill=[229,48,65,255];
    let recolored=render(colored);
    let lower_changes=(rect.top+rect.height/2..rect.bottom()).flat_map(|y|
        (rect.left..rect.right()).map(move|x|y*width+x))
        .filter(|at|original[*at]!=recolored[*at]).count();
    assert!(lower_changes>20);
    let mut rim=element;rim.border=[238,180,37,255];
    let reoutlined=render(rim);
    let rim_changes=(rect.top..rect.bottom()).flat_map(|y|
        (rect.left..rect.right()).filter(move|x|*x<rect.left+8||*x>=rect.right()-8||y<rect.top+8||y>=rect.bottom()-8)
            .map(move|x|y*width+x)).filter(|at|original[*at]!=reoutlined[*at]).count();
    assert!(rim_changes>20);
    let mut transparent=element;transparent.opacity=0;
    assert!(render(transparent).iter().all(|pixel|*pixel==0x251407));
    for (at,pixel) in recolored.iter().enumerate() {
        let (x,y)=(at%width,at/width);
        if x<rect.left||x>=rect.right()||y<rect.top||y>=rect.bottom() {assert_eq!(*pixel,0x251407);}
    }
    write_ppm("builds/validation/eclipse-precision/wizard/progress-authored-style.ppm",&larger,width,height);
}

// ------------------------=
// FUNC: authored_progress_marker_pixels
// DESC: Verifies marker style edits reach shared native pixels, preserve authored circles and honor rectangular override bounds without exterior damage.
// ------------------=
fn authored_progress_marker_pixels() {
    let template=InstallerTemplate::parse(CONFIGURATION_TEMPLATE_BYTES).unwrap();
    let mut element=template.element(5,Role::ProgressSegment).unwrap();
    element.frame=crate::ui::installer_template::InstallerTemplateRect{x:100,y:100,width:500,height:200};
    element.fill=[62,111,255,219];element.border=[134,199,255,231];element.opacity=87;
    let (w,h)=(400,300);let rect=scale_template_rect(element.frame,w,h);
    for current in [false,true] {
        let mut renders=Vec::new();
        for (material,corners,radius) in [(0,0,0),(2,0,0),(1,1,0),(1,2,4),(2,2,28)] {
            element.surface_material=material;element.corner_style=corners;element.corner_radius=radius;
            let kind=if current{Surface::Current}else{Surface::Inactive};
            let mut actual=vec![0x251407;w*h];let mut expected=actual.clone();
            display(&mut actual,w,h).access_template_control(element,None,if current{(0,0)}else{(1,0)});
            let size=rect.width.min(rect.height);
            let frame=if corners==0 {Rect{x:(rect.left+(rect.width-size)/2)as i32,y:rect.top as i32,width:size as u32,height:size as u32}}
                else{Rect{x:rect.left as i32,y:rect.top as i32,width:rect.width as u32,height:rect.height as u32}};
            display(&mut expected,w,h).precision_surface_styled(frame,kind,Material{fill:(62,111,255),edge:(134,199,255),
                opacity:(219u16*87/100)as u8,edge_opacity:(231u16*87/100)as u8,focus:0,pressed:false,scale:1},
                crate::ui::panel_recipe::template_style(kind,material,corners,radius));
            assert_eq!(actual,expected);
            for (at,pixel) in actual.iter().enumerate() {
                let (x,y)=(at%w,at/w);
                if x<rect.left||x>=rect.right()||y<rect.top||y>=rect.bottom(){assert_eq!(*pixel,0x251407);}
            }
            renders.push(actual);
        }
        for pair in renders.windows(2) {assert_ne!(pair[0],pair[1]);}
        assert_eq!(renders[0][(rect.top+rect.height/2)*w+rect.left+8],0x251407);
        assert_ne!(renders[2][(rect.top+rect.height/2)*w+rect.left+8],0x251407);
    }
}

// ------------------------=
// FUNC: frost_pixels
// DESC: Exercises actual outer-panel composition for backdrop transmission, blur, alpha and unchanged exterior pixels.
// ------------------=
fn frost_pixels() {
    let (w,h)=(400,300);
    let mut a=vec![0x101010;w*h];let mut b=vec![0x909090;w*h];
    for pixels in [&mut a,&mut b] {
        display(pixels,w,h).access_frost_panel(20,20,360,260,(16,27,58),(134,199,255),235,255);
    }
    assert_ne!(a[150*w+200],b[150*w+200]);
    assert_eq!(a[0],0x101010);assert_eq!(b[0],0x909090);
    let mut patterned=(0..w*h).map(|at|if (at%w+at/w)%2==0 {0xffffff}else{0}).collect::<Vec<_>>();
    let original=patterned.clone();
    display(&mut patterned,w,h).access_frost_panel(20,20,360,260,(16,27,58),(134,199,255),235,255);
    assert!((patterned[150*w+200]&255).abs_diff(patterned[150*w+201]&255)<3);
    let mut clear=original.clone();
    display(&mut clear,w,h).access_frost_panel(20,20,360,260,(16,27,58),(134,199,255),0,0);
    assert_eq!(clear,original);
}

// ------------------------=
// FUNC: assert_partial_pixels
// DESC: Compares reconstructed pixels with a clean full paint and proves all preexisting exterior foreground pixels remain untouched.
// ------------------=
fn assert_partial_pixels(actual:&[u32],expected:&[u32],before:&[u32],width:usize,clip:Region) {
    for (at,pixel) in actual.iter().enumerate() {
        let (x,y)=(at%width,at/width);
        let inside=x>=clip.left && x<clip.right && y>=clip.top && y<clip.bottom;
        assert_eq!(*pixel,if inside {expected[at]}else{before[at]},"partial pixel ({x},{y})");
    }
}

// ------------------------=
// FUNC: retained_frost_pixels
// DESC: Verifies full-source blur reuse over restored damage, exterior ink preservation, and refresh after background or framebuffer geometry changes.
// ------------------=
fn retained_frost_pixels() {
    for (w,h) in [(400,300),(517,337)] {
        let mut actual=vec![0;w*h];
        for variant in 0..2usize {
            let source=(0..w*h).map(|at|{
                let (x,y)=(at%w,at/w);
                let r=((x*19+y*3+variant*97)%256) as u32;
                let g=((x/9+y/7+variant)%2*180+20) as u32;
                let b=((x*2+y*23+variant*31)%256) as u32;
                r|(g<<8)|(b<<16)
            }).collect::<Vec<_>>();
            let mut expected=source.clone();
            display(&mut expected,w,h).access_frost_panel(20,20,w-40,h-40,(16,27,58),(134,199,255),218,255);
            actual.copy_from_slice(&source);
            display(&mut actual,w,h).access_frost_panel(20,20,w-40,h-40,(16,27,58),(134,199,255),218,255);
            let clip=Region{left:31,top:35,right:w/2+13,bottom:h/3+17};
            actual[(h-29)*w+w-29]=0x00ff21;
            for _ in 0..2 {
                let before=actual.clone();
                for y in clip.top..clip.bottom {for x in clip.left..clip.right {
                    actual[y*w+x]=source[y*w+x];
                }}
                let mut target=display(&mut actual,w,h);target.render_clip=Some(clip);
                target.access_frost_panel(20,20,w-40,h-40,(16,27,58),(134,199,255),218,255);
                assert_partial_pixels(&actual,&expected,&before,w,clip);
            }
        }
    }
}

// ------------------------=
// FUNC: node_input_pixels
// DESC: Verifies field hit regions, text repaint, idle settling and independent primary-button feedback in the authored node form.
// ------------------=
pub(super) fn node_input_pixels() {
    use crate::ui::system_layout::{SystemLayout, OnboardingTarget};
    let template = InstallerTemplate::parse(CONFIGURATION_TEMPLATE_BYTES).unwrap();
    let (w,h) = (2560,1440);
    let layout = SystemLayout::new(w,h);
    let role_rect = |role| scale_template_rect(template.element(2,role).unwrap().frame,w,h);
    let field = role_rect(Role::Input);
    let button = role_rect(Role::PrimaryButton);
    for (role,target) in [(Role::Input,OnboardingTarget::Input),(Role::PrimaryButton,OnboardingTarget::Primary),
        (Role::BackButton,OnboardingTarget::Back)] {
        let r = role_rect(role);
        assert_eq!(layout.onboarding_target(1, ((r.left+r.width/2)*1000/w) as i32,
            ((r.top+r.height/2)*1000/h) as i32), Some(target));
    }
    assert_eq!(layout.onboarding_target(1,950,950),None);
    access_style::animate_form(257,0,false,false);
    access_style::animate_form(257,400,false,false);
    assert!(!access_style::animate_form(257,1800,false,false));
    let render = |text:&[u8],focus,pressed| {
        access_style::animate_form(256+focus as u32,2000,pressed,true);
        let mut pixels = vec![0;w*h];
        assert!(display(&mut pixels,w,h).configuration_template_scene_data(CONFIGURATION_TEMPLATE_BYTES,1,focus,
            template_compositor::ConfigurationViewState{input:text,masked:false,validation_error:false,network:None}));
        let crop = |r:crate::ui::installer_layout::InstallerRect| (r.top..r.bottom()).flat_map(|y|
            pixels[y*w+r.left..y*w+r.right()].iter().copied()).collect::<Vec<_>>();
        (crop(field),crop(button))
    };
    let empty = render(b"",1,false);
    let typed = render(b"Atlas",1,true);
    assert_ne!(empty.0,typed.0);
    assert_eq!(empty.1,typed.1);
    assert_ne!(typed.1,render(b"Atlas",3,true).1);
}

// ------------------------=
// FUNC: partial_scene_pixels
// DESC: Replays completed configuration field and installer progress updates against full production frames without changing pixels outside caller damage.
// ------------------=
fn partial_scene_pixels() {
    let (w,h)=(1280,800);
    let template=InstallerTemplate::parse(CONFIGURATION_TEMPLATE_BYTES).unwrap();
    for step in [1usize,4] {
        access_style::animate(((step as u32+1)<<8)|1,1000,false,true);
        let input=template.element(step as u8+1,Role::Input).unwrap();
        let r=scale_template_rect(input.frame,w,h);
        let clip=Region{left:r.left,top:r.top,right:r.left+r.width,bottom:r.top+r.height};
        let mut expected=vec![0;w*h];
        let mut target=display(&mut expected,w,h);
        assert!(target.configuration_template_scene_data(CONFIGURATION_TEMPLATE_BYTES,step,1,
            template_compositor::ConfigurationViewState{input:b"Updated account",masked:step==4,validation_error:false,network:None}));
        let mut actual=vec![0;w*h];
        let mut target=display(&mut actual,w,h);
        assert!(target.configuration_template_scene_data(CONFIGURATION_TEMPLATE_BYTES,step,1,
            template_compositor::ConfigurationViewState{input:b"Old account",masked:step==4,validation_error:false,network:None}));
        let card=scale_template_rect(template.element(step as u8+1,Role::Console).unwrap().frame,w,h);
        actual[(card.top+8)*w+card.left+8]=0x00ff21;
        let before=actual.clone();
        let mut target=display(&mut actual,w,h);target.render_clip=Some(clip);
        assert!(target.configuration_template_scene_data(CONFIGURATION_TEMPLATE_BYTES,step,1,
            template_compositor::ConfigurationViewState{input:b"Updated account",masked:step==4,validation_error:false,network:None}));
        assert_partial_pixels(&actual,&expected,&before,w,clip);
    }
    let template=InstallerTemplate::parse(crate::ui::installer_layout::INSTALLER_TEMPLATE_BYTES).unwrap();
    let r=scale_template_rect(template.element(8,Role::ProgressBar).unwrap().frame,w,h);
    let clip=Region{left:r.left,top:r.top,right:r.left+r.width,bottom:r.top+r.height};
    let wallpaper=include_bytes!("../assets/boot/infinity-installer-background-v2.bmp");
    let mut expected=vec![0;w*h];
    let mut target=display(&mut expected,w,h);
    target.paint_bitmap_cover_rect(wallpaper,0,0,w,h);
    assert!(target.installer_template_progress_screen(73,b"Verifying installation"));
    let mut actual=vec![0;w*h];
    let mut target=display(&mut actual,w,h);
    target.paint_bitmap_cover_rect(wallpaper,0,0,w,h);
    assert!(target.installer_template_progress_screen(12,b"Copying installation"));
    let card=scale_template_rect(template.element(8,Role::Console).unwrap().frame,w,h);
    actual[(card.top+8)*w+card.left+8]=0x00ff21;
    let before=actual.clone();
    let mut target=display(&mut actual,w,h);target.render_clip=Some(clip);
    target.paint_bitmap_cover_rect(wallpaper,0,0,w,h);
    assert!(target.installer_template_progress_screen(73,b"Verifying installation"));
    assert_partial_pixels(&actual,&expected,&before,w,clip);
}

// ------------------------=
// FUNC: ordered_live_layer_pixels
// DESC: Proves authored layers above live input and navigation stay above them, including damage-clipped input updates.
// ------------------=
fn ordered_live_layer_pixels() {
    let (w,h)=(1280,800);
    let template=InstallerTemplate::parse(CONFIGURATION_TEMPLATE_BYTES).unwrap();
    let cover=template.element(2,Role::Content).unwrap();
    for role in [Role::Input,Role::PrimaryButton] {
        let field=template.element(2,role).unwrap();
        let mut bytes=CONFIGURATION_TEMPLATE_BYTES.to_vec();
        let start=bytes.windows(16).position(|id|id==cover.id).unwrap();
        let kind=start+17+usize::from(bytes[start+16]);
        bytes[kind+3]=(bytes[kind+3]&1)|(2<<2)|(1<<4);
        // Version 14 added a material byte between flags and z-order.
        let z = kind + 4 + usize::from(template.version >= 14);
        if template.version >= 14 { bytes[kind+4] = 2; }
        bytes[z..z+2].copy_from_slice(&32767i16.to_le_bytes());
        for (index,value) in [field.frame.x,field.frame.y,field.frame.width,field.frame.height].iter().enumerate() {
            bytes[z+2+index*2..z+4+index*2].copy_from_slice(&value.to_le_bytes());
        }
        bytes[z+10..z+14].copy_from_slice(&[230,17,85,255]);
        bytes[z+14..z+18].fill(0);bytes[z+18]=100;bytes[z+19]=0;
        InstallerTemplate::parse(&bytes).unwrap();
        let r=scale_template_rect(field.frame,w,h);
        let clip=Region{left:r.left,top:r.top,right:r.left+r.width,bottom:r.top+r.height};
        let mut first=vec![0;w*h];let mut second=first.clone();
        for (pixels,input,focus) in [(&mut first,b"First".as_slice(),0),(&mut second,b"Updated name".as_slice(),1)] {
            assert!(display(pixels,w,h).configuration_template_scene_data(&bytes,1,focus,
                template_compositor::ConfigurationViewState{input,masked:false,validation_error:false,network:None}));
        }
        for y in r.top+4..r.bottom()-4 {for x in r.left+4..r.right()-4 {
            assert_eq!(first[y*w+x],second[y*w+x],"Later authored layer must occlude live control");
        }}
        let before=first.clone();
        let mut target=display(&mut first,w,h);target.render_clip=Some(clip);
        assert!(target.configuration_template_scene_data(&bytes,1,1,
            template_compositor::ConfigurationViewState{input:b"Updated name",masked:false,validation_error:false,network:None}));
        assert_partial_pixels(&first,&second,&before,w,clip);
        bytes[kind+3]|=2;
        let mut exposed=vec![0;w*h];
        assert!(display(&mut exposed,w,h).configuration_template_scene_data(&bytes,1,1,
            template_compositor::ConfigurationViewState{input:b"Updated name",masked:false,validation_error:false,network:None}));
        assert!((r.top+4..r.bottom()-4).any(|y|(r.left+4..r.right()-4).any(|x|exposed[y*w+x]!=second[y*w+x])));
    }
}

// ------------------------=
// FUNC: input_opacity_pixels
// DESC: Verifies native input text and caret respect authored opacity and hidden state independently of transparent field surfaces.
// ------------------=
fn input_opacity_pixels() {
    let template=InstallerTemplate::parse(CONFIGURATION_TEMPLATE_BYTES).unwrap();
    let mut element=template.element(2,Role::Input).unwrap();
    element.fill[3]=0;element.border[3]=0;
    let (w,h)=(640,480);let r=scale_template_rect(element.frame,w,h);
    crate::ui::text_input::set_presentation(true,true,2,1,false);
    let mut samples=Vec::new();
    for opacity in [100,50,0] {
        element.opacity=opacity;let mut pixels=vec![0;w*h];
        display(&mut pixels,w,h).onboarding_input_field_with_element(Some(element),r.left,r.top,r.width,r.height,
            b"Alpha",false,true,b"");
        samples.push(pixels);
    }
    assert!(samples[0].iter().any(|pixel|*pixel!=0));
    assert_ne!(samples[0],samples[1]);
    assert!(samples[2].iter().all(|pixel|*pixel==0));
    for (full,half) in samples[0].iter().zip(&samples[1]) {
        for shift in [0,8,16] {assert!(((half>>shift)&255)<=((full>>shift)&255));}
    }
    element.opacity=100;element.hidden=true;
    let mut hidden=vec![0;w*h];
    display(&mut hidden,w,h).onboarding_input_field_with_element(Some(element),r.left,r.top,r.width,r.height,
        b"Alpha",false,true,b"");
    assert!(hidden.iter().all(|pixel|*pixel==0));
    crate::ui::text_input::set_presentation(false,false,0,1,false);
}

// ------------------------=
// FUNC: network_state_pixels
// DESC: Verifies real network selection state changes pixels only inside shared authored choice bounds.
// ------------------=
fn network_state_pixels() {
    let (w,h)=(1280,800);
    let template=InstallerTemplate::parse(CONFIGURATION_TEMPLATE_BYTES).unwrap();
    let frames=core::array::from_fn(|index|crate::ui::installer_layout::configuration_network_row_rect_in(&template,index,w,h));
    let mut before=vec![0;w*h];let mut after=before.clone();
    for (pixels,selected) in [(&mut before,0),(&mut after,2)] {
        display(pixels,w,h).onboarding_network_rows_from_state((0,0,0),frames,0,false,
            onboarding_network_view::NetworkViewState{selected,connected:true,
                wired_detail:b"Connected link detected",wireless_detail:b"No wireless adapter detected"});
    }
    assert_ne!(before,after);
    for (at,(first,second)) in before.iter().zip(&after).enumerate() {
        let (x,y)=(at%w,at/w);
        if !frames.iter().flatten().any(|r|x>=r.left&&x<r.right()&&y>=r.top&&y<r.bottom()) {
            assert_eq!(first,second);
            assert_eq!(*first,0);
        }
    }
}

// ------------------------=
// FUNC: authored_button_pixels
// DESC: Verifies compiled installer and setup palettes through real rendered button interiors at each interaction state.
// ------------------=
fn authored_button_pixels(bytes:&[u8],screens:u8) {
    let template=InstallerTemplate::parse(bytes).unwrap();
    for screen in 1..=screens {
        for role in [Role::PrimaryButton,Role::BackButton] {
            let Some(mut element)=template.element(screen,role).filter(|e|!e.hidden && e.opacity>0) else{continue;};
            element.text=b"";
            for (focus,pressed) in [(2,false),(1,false),(1,true)] {
                access_style::animate(1,1000,pressed,true);
                let (w,h)=(1280,800);let mut pixels=vec![0;w*h];
                let scale=display(&mut pixels,w,h).ui_scale();
                let r=scale_template_rect(element.frame,w,h);
                display(&mut pixels,w,h).template_element_in_rect(element,None,
                    Some((focus,true,Some((element.frame.x as i32+1,element.frame.y as i32+1,pressed)))),r);
                let p=pixels[(r.top+r.height/2)*w+r.left+r.width/2];
                // Saved scenes and UIKit recipes may intentionally use any
                // palette. Verify their actual contract instead of requiring
                // every user-authored button to remain factory blue.
                use crate::ui::panel_recipe::{self,Surface,Material};
                let kind=if role==Role::PrimaryButton {Surface::Primary}else{Surface::Secondary};
                let style=panel_recipe::template_style(kind,element.surface_material,element.corner_style,element.corner_radius);
                let (red,green,blue,alpha)=panel_recipe::pixel_styled(kind,r.width,r.height,r.width/2,r.height/2,
                    Material{fill:(element.fill[0],element.fill[1],element.fill[2]),
                        edge:(element.border[0],element.border[1],element.border[2]),
                        opacity:(u16::from(if style.fill.is_some(){255}else{element.fill[3]})*u16::from(element.opacity)/100)as u8,
                        edge_opacity:(u16::from(if style.border.is_some(){255}else{element.border[3]})*u16::from(element.opacity)/100)as u8,
                        focus:255,pressed,scale},
                    panel_recipe::template_style(kind,element.surface_material,element.corner_style,element.corner_radius));
                let channel=|c:u8|u32::from(c)*u32::from(alpha)/255;
                assert_eq!(p,channel(red)|(channel(green)<<8)|(channel(blue)<<16));
            }
        }
    }
}

// ------------------------=
// FUNC: installer_scenes
// DESC: Captures every authored installation page through production rendering, including focused and pressed review actions.
// ------------------=
fn installer_scenes(output:&str) {
    use crate::ui::installer_layout::INSTALLER_TEMPLATE_BYTES;
    authored_button_pixels(INSTALLER_TEMPLATE_BYTES,11);
    let template=InstallerTemplate::parse(INSTALLER_TEMPLATE_BYTES).unwrap();
    for (w,h) in [(1280,800),(1920,1080)] {for screen in 1..=11u8 {
        for state in 0..if screen==6 {3}else{1} {
            let pressed=state==2;access_style::animate(1,1000,pressed,true);
            let mut pixels=vec![0;w*h];let mut target=display(&mut pixels,w,h);
            target.paint_bitmap_cover_rect(include_bytes!("../assets/boot/infinity-installer-background-v2.bmp"),0,0,w,h);
            if screen==5 {
                assert!(target.template_scene_data_with_date_time(
                    crate::ui::installer_layout::INSTALLER_TEMPLATE_BYTES,5,Some((2,true,None)),true,false,None,None,false,false,Some((
                    crate::storage::DateTimeConfiguration{year:2026,month:10,day:21,hour:11,minute:25,second:0,
                        time_zone_id:3,utc_offset_minutes:-360},1))));
            }
            else if screen==8 {assert!(target.installer_template_progress_screen(73,b"Verifying installation"));}
            else {assert!(target.installer_template_screen_with_details(screen,
                b"Disk: VirtualBox UEFI Virtual Disk\nCreates: EFI boot area + Infinity Container\nPool areas: System | Personal | Applications | Recovery\nLocal time: 2026-10-21 05:33\nTime zone: UTC+00:00 Universal"));}
            let element=template.element(screen,Role::PrimaryButton);
            let (x,y)=element.map(|e|(e.frame.x as i32+1,e.frame.y as i32+1)).unwrap_or((-1,-1));
            assert!(target.installer_template_navigation(screen,if state==0 {2}else{1},true,
                if state==0 {-1}else{x},if state==0 {-1}else{y},pressed));
            write_ppm(&format!("{output}/installer-{screen}-state-{state}-{w}x{h}.ppm"),&pixels,w,h);
        }
    }}
}

// ------------------------=
// FUNC: write_ppm
// DESC: Records untouched production framebuffer pixels for human visual review.
// ------------------=
fn write_ppm(path:&str,pixels:&[u32],width:usize,height:usize) {
    let mut bytes=format!("P6\n{width} {height}\n255\n").into_bytes();
    for pixel in pixels {bytes.extend_from_slice(&[(*pixel&255) as u8,((*pixel>>8)&255) as u8,((*pixel>>16)&255) as u8]);}
    std::fs::write(path,bytes).unwrap();
}

// ------------------------=
// FUNC: confirmation_text_pixels
// DESC: Checks scaled title/subtitle and footer glyph damage remains inside native control bounds at every Studio viewport.
// ------------------=
fn confirmation_text_pixels() {
    for (w,h) in [(1280,800),(1600,1000),(1920,1080),(2560,1440)] {
        for target in [crate::ui::installer_layout::InstallerConfirmationTarget::Cancel,
            crate::ui::installer_layout::InstallerConfirmationTarget::Install] {
            let frame=crate::ui::installer_layout::installer_confirmation_button_frame(target);
            let rect=crate::ui::installer_layout::InstallerRect{left:w*frame.left/1000,top:h*frame.top/1000,
                width:w*frame.width/1000,height:h*frame.height/1000};
            let mut empty=vec![0x00182739;w*h];let mut text=empty.clone();
            display(&mut empty,w,h).installer_button_rect(rect,b"",b"",false,false,-1,-1,false);
            display(&mut text,w,h).installer_button_rect(rect,b"ERASE & INSTALL",b"Keep the disk unchanged",false,false,-1,-1,false);
            let inset=(8*h/1000).max(2);let mut count=0;
            for y in 0..h {for x in 0..w {if text[y*w+x]!=empty[y*w+x] {
                assert!(x>=rect.left+inset && x<rect.right()-inset && y>=rect.top+inset && y<rect.bottom()-inset);count+=1;
            }}}
            assert!(count>100);
        }
        let mut footer=vec![0x00182739;w*h];
        display(&mut footer,w,h).installer_confirmation_footer(b"Tab / arrows: choose     Enter: confirm     Esc: cancel");
        let margin=(12*h/1000).max(4);let bottom=h*34/100+h*32/100;
        let mut count=0;
        for y in 0..h {for x in 0..w {if footer[y*w+x]!=0x00182739 {
            assert!(x>=w/4+margin && x<w*3/4-margin && y<bottom-margin && y>bottom-h/20);count+=1;
        }}}
        assert!(count>100);
    }
}

// ------------------------=
// FUNC: boot_scene_clip_pixels
// DESC: Proves clipped reveal frames match full production frames without painting outside the requested damage region.
// ------------------=
fn boot_scene_clip_pixels() {
    let bytes=include_bytes!("../assets/boot/boot-screens.iuit");
    for (w,h) in [(640,480),(1024,768)] {
        for screen in 1..=2 {
            let mut full=vec![0;w*h];
            assert!(display(&mut full,w,h).boot_template_scene(bytes,screen,50,b"",1200));
            let mut clipped=vec![0x123456;w*h];
            let (left,top,right,bottom)=(w/3,h/5,w*2/3,h*4/5);
            let mut target=display(&mut clipped,w,h);
            target.set_render_clip(left,top,right-left,bottom-top);
            assert!(target.boot_template_scene(bytes,screen,50,b"",1200));
            for y in 0..h { for x in 0..w {
                assert_eq!(clipped[y*w+x],if x>=left&&x<right&&y>=top&&y<bottom {full[y*w+x]}else{0x123456});
            }}
            assert!(display(&mut full,w,h).boot_template_scene(bytes,screen,100,b"",2400));
            clipped.fill(0x123456);
            assert!(display(&mut clipped,w,h).restore_boot_template_region(bytes,screen,left,top,right-left,bottom-top));
            for y in 0..h { for x in 0..w {
                assert_eq!(clipped[y*w+x],if x>=left&&x<right&&y>=top&&y<bottom {full[y*w+x]}else{0x123456});
            }}
        }
    }
}

// ------------------------=
// FUNC: verify
// DESC: Renders authored first-boot scenes with actual compositor, bitmap sampling, Inter, image-backed controls and semantic state assertions.
// ------------------=
pub(super) fn verify() {
    boot_scene_clip_pixels();
    let output="builds/validation/eclipse-precision/wizard";
    std::fs::create_dir_all(output).unwrap();
    let comparisons=role_pixels();
    authored_progress_pixels();
    authored_progress_marker_pixels();
    frost_pixels();
    retained_frost_pixels();
    node_input_pixels();
    partial_scene_pixels();
    ordered_live_layer_pixels();
    input_opacity_pixels();
    confirmation_text_pixels();
    network_state_pixels();
    authored_button_pixels(CONFIGURATION_TEMPLATE_BYTES,8);
    installer_scenes(output);
    let template=InstallerTemplate::parse(CONFIGURATION_TEMPLATE_BYTES).unwrap();
    let mut screen_pixels=0;
    for (width,height) in [(1280,800),(1920,1080)] {
        for step in 0usize..8 {
            access_style::animate(((step as u32+1)<<8)|1,1000,false,true);
            let mut pixels=vec![0; width*height];
            let mut target=display(&mut pixels,width,height);
            let network=if step==6 {Some(onboarding_network_view::NetworkViewState{selected:0,connected:true,
                wired_detail:b"Connected link detected",wireless_detail:b"No wireless adapter detected"})}else{None};
            assert!(target.configuration_template_scene_data(CONFIGURATION_TEMPLATE_BYTES,step,1,
                template_compositor::ConfigurationViewState{input:b"",masked:step==4,validation_error:false,network}));
            if let Some(card)=template.element(step as u8+1,Role::Console) {
                target.access_template_panel_glow(card);
            }
            assert!(pixels.iter().filter(|p|**p!=0).count()>width*height*9/10);
            write_ppm(&format!("{output}/step-{step}-{width}x{height}.ppm"),&pixels,width,height);
            screen_pixels+=pixels.len();
        }
    }
    std::fs::write(format!("{output}/evidence.json"),format!(
        "{{\"semantic_control_pixel_comparisons\":{comparisons},\"configuration_scene_pixels\":{screen_pixels},\"configuration_scenes\":16,\"installer_template_scenes\":26,\"native_compositor\":true,\"native_fonts\":true,\"installed_verified\":false,\"dynamic_network_scene_verified\":true}}\n")).unwrap();
}

// ------------------------=
// FUNC: verify_password_pair
// DESC: Verifies typing in either masked field changes pixels only inside that field.
// ------------------=
pub(super) fn verify_password_pair() {
    let out = "builds/validation/password-confirmation";
    std::fs::create_dir_all(out).unwrap();
    for (w,h) in [(1280,800),(1920,1080)] {
        let layout = crate::ui::system_layout::SystemLayout::new(w,h);
        let first = layout.onboarding_input_geometry(4).unwrap();
        let second = layout.onboarding_confirmation_geometry(4).unwrap();
        assert_eq!((first.x,first.width,first.height),(second.x,second.width,second.height));
        assert!(second.y > first.bottom());
        let render = |input: &[u8]| {
            let mut pixels = vec![0; w*h];
            assert!(display(&mut pixels,w,h).configuration_template_scene_data(CONFIGURATION_TEMPLATE_BYTES,4,1,
                template_compositor::ConfigurationViewState{input,masked:true,validation_error:false,network:None}));
            pixels
        };
        let empty = render(b"\0");
        write_ppm(&format!("{out}/password-{w}x{h}.ppm"),&empty,w,h);
        for (input,rect) in [(b"********\0".as_slice(),first),(b"\0********".as_slice(),second)] {
            let changed = render(input);
            let mut count = 0;
            for (i,(a,b)) in empty.iter().zip(&changed).enumerate() {
                if a != b {
                    let (x,y)=((i%w) as i32,(i/w) as i32);
                    assert!(x>=rect.x && x<rect.right() && y>=rect.y && y<rect.bottom());
                    count+=1;
                }
            }
            assert!(count>10);
        }
    }
}

// ------------------------=
// FUNC: verify_boot_performance
// DESC: Measures production boot restoration and checks exact clipped pixels and bounded image damage at display resolution.
// ------------------=
pub fn verify_boot_performance() {
    verify_template_bitmap_damage();
    boot_scene_clip_pixels();
    let (w,h)=(2560,1440);
    let bytes=include_bytes!("../assets/boot/boot-screens.iuit");
    let mut pixels=vec![0;w*h];
    let start=std::time::Instant::now();
    let mut d=display(&mut pixels,w,h);
    assert!(d.boot_template_scene(bytes,1,100,b"",2400));
    let scene_us=start.elapsed().as_micros();
    let submissions=d.submissions;
    assert!(submissions < 10_000, "Image damage must be submitted per rectangle, not per pixel");
    let expected=pixels.clone();
    let start=std::time::Instant::now();
    for i in 0..18 {
        let (x,y)=(500+i*65,360+(i%3)*55);
        for row in y..y+45 {pixels[row*w+x..row*w+x+45].fill(0xabcdef);}
        assert!(display(&mut pixels,w,h).restore_boot_template_region(bytes,1,x,y,45,45));
    }
    assert_eq!(pixels,expected);
    println!("{{\"scene_us\":{scene_us},\"damage_submissions\":{submissions},\"restore_18_us\":{}}}",start.elapsed().as_micros());
}

// ------------------------=
// FUNC: verify_template_bitmap_damage
// DESC: Compares batched image painting with the prior per-pixel blend path across clips, formats and opacity.
// ------------------=
fn verify_template_bitmap_damage() {
    let image=include_bytes!("../assets/boot/infinity-emblem-v2.bmp");
    let bitmap=crate::ui::bitmap::RuntimeBitmap::parse(image).unwrap();
    for format in [0,1] { for opacity in [0u8,78,255] { for clipped in [false,true] {
        let (w,h)=(96,64);
        let mut actual=vec![0x123456;w*h];let mut expected=actual.clone();
        let mut d=display(&mut actual,w,h);d.format=format;
        if clipped {d.set_render_clip(29,18,24,16);}
        d.paint_bitmap_template_rect(image,12,8,64,48,[0;4],opacity,false);
        assert!(d.submissions<=1);
        let mut reference=display(&mut expected,w,h);reference.format=format;
        if clipped {reference.set_render_clip(29,18,24,16);}
        let placement=bitmap.placement(64,48,[0;4],false).unwrap();
        for y in 0..placement.destination_height {for x in 0..placement.destination_width {
            let [r,g,b,a]=bitmap.filtered_rgba(placement,x,y);
            reference.blend_color((12+placement.destination_left+x)as i32,
                (8+placement.destination_top+y)as i32,r,g,b,(u16::from(a)*u16::from(opacity)/255)as u8);
        }}
        assert_eq!(actual,expected);
    }}}
}

// ------------------------=
// FUNC: verify_voice
// DESC: Captures production enrollment states with real template geometry and verifies progress changes native pixels.
// ------------------=
pub(super) fn verify_voice(){
    use crate::runtime::face_setup::{Setup,wire};
    let mut saved_face=Setup::new();
    saved_face.begin_login(1,[3;32],&[1;wire::ENROLLMENT_BYTES],100).unwrap();
    for n in 1..=3 {saved_face.accept(wire::Report::new(saved_face.control().command_id,
        if n==3{wire::PASSED}else{wire::VERIFYING},0,3,n),100+n as u64).unwrap();}
    saved_face.finish_save(true);
    assert!(saved_face.saved());
    let mut face_pixels=vec![0u32;1672*941];let mut face_display=display(&mut face_pixels,1672,941);
    assert!(face_display.face_template_frame(CONFIGURATION_TEMPLATE_BYTES,b"Everyday",4,false,&saved_face,true));
    std::fs::create_dir_all("builds/validation/auto-biometrics").unwrap();
    write_ppm("builds/validation/auto-biometrics/face-saved.ppm",&face_pixels,1672,941);

    let wave=crate::ui::voice_setup_layout::wave_height;
    assert_ne!(wave(100,19,0,false,0),wave(100,19,0,false,360));
    assert_ne!(wave(100,19,0,true,0),wave(100,19,0,true,360));
    assert!(wave(100,19,4000,false,0)>wave(100,19,0,false,0));
    for h in [0,1,20,200] {for b in 0..39 {assert!(wave(h,b,u16::MAX,false,900)<=h);}}

 use crate::ui::voice_setup_layout::{Stage,Failure};
 let (w,h)=(1672,941);let mut pixels=vec![0u32;w*h];let mut d=display(&mut pixels,w,h);
 std::fs::create_dir_all("builds/validation/voice-enrollment").unwrap();
 let mut previous=Vec::new();
 for (name,stage,count,level) in [("idle",Stage::Idle,0,0),("recording",Stage::Capturing,1,2000),("third-recording",Stage::Capturing,2,2000),("third-comparing",Stage::Comparing,2,0),("comparing",Stage::Comparing,1,0),("retry",Stage::Failed(Failure::Mismatch),1,0),("saved",Stage::Saved,3,0)]{
  assert!(d.voice_template_frame(CONFIGURATION_TEMPLATE_BYTES,1,stage,count,level));
  assert_ne!(pixels,previous);previous=pixels.clone();
  write_ppm(&format!("builds/validation/voice-enrollment/{name}.ppm"),&pixels,w,h);
 }
}

// ------------------------=
// FUNC: verify_button_interaction
// DESC: Verifies repeated themed navigation state repaints equal a fresh scene without accumulated alpha or stale captions.
// ------------------=
pub fn verify_button_interaction() {
    // Exercise the running OS shared button entry point, including wrappers
    // which do not explicitly pass pointer state (such as polished_button).
    let button=crate::ui::geometry::Rect{x:20,y:20,width:180,height:40};
    let mut actual=Vec::new();
    for state in 0..3 {
        crate::ui::app_launcher::window_controls::publish((state!=0).then_some(
            crate::ui::app_launcher::window_controls::Highlight{rect:button,pressed:state==2}));
        let mut pixels=vec![0xff102030;220*80];
        display(&mut pixels,220,80).app_button_surface(button,true,0,false,1);
        std::fs::create_dir_all("builds/validation/button-interactions").unwrap();
        write_ppm(&format!("builds/validation/button-interactions/app-state-{state}.ppm"),&pixels,220,80);
        actual.push(pixels);
    }
    crate::ui::app_launcher::window_controls::publish(None);
    assert_ne!(actual[0],actual[1]);
    assert_ne!(actual[1],actual[2]);
    let bytes=crate::ui::installer_layout::INSTALLER_TEMPLATE_BYTES;
    let template=InstallerTemplate::parse(bytes).unwrap();
    let screen=6; let (w,h)=(1280,800);
    let e=template.element(screen,Role::PrimaryButton).unwrap();
    let rect=crate::ui::installer_layout::scale_template_rect(e.frame,w,h);
    let point=(e.frame.x as i32+e.frame.width as i32/2,e.frame.y as i32+e.frame.height as i32/2);
    let output="builds/validation/button-interactions";
    std::fs::create_dir_all(output).unwrap();
    let mut pixels=vec![0;w*h];
    let mut target=display(&mut pixels,w,h);
    assert!(target.template_scene_data(bytes,screen,Some((2,true,Some((-1,-1,false)))),true,false,None,None,false,false));
    let mut states=Vec::new();
    for state in [0,1,2,1,0,2,0] {
        let pressed=state==2;
        let (x,y)=if state==0 {(-1,-1)}else{point};
        access_style::animate(1,1000,pressed,true);
        for _ in 0..3 {assert!(target.installer_template_navigation(screen,2,true,x,y,pressed));}
        let mut expected=vec![0;w*h];
        let mut clean=display(&mut expected,w,h);
        assert!(clean.template_scene_data(bytes,screen,Some((2,true,Some((x,y,pressed)))),true,false,None,None,false,false));
        let crop=|data:&[u32]| (rect.top..rect.bottom()).flat_map(|y|data[y*w+rect.left..y*w+rect.right()].iter().copied()).collect::<Vec<_>>();
        assert_eq!(crop(&pixels),crop(&expected),"button state {state}");
        if states.len()<3 {states.push(crop(&pixels));}
        write_ppm(&format!("{output}/state-{state}.ppm"),&pixels,w,h);
    }
    assert_ne!(states[0],states[1]); assert_ne!(states[1],states[2]); assert_ne!(states[0],states[2]);
    println!("Button idle, hover, press, release and repeated repaint pixels passed");
}

// ------------------------=
// FUNC: verify_circuits
// DESC: Check both layouts, protected panel pixels, reduced motion, timing and drift-free restoration.
// ------------------=
pub(super) fn verify_circuits() {
    use configuration_circuits::{Circuits,paint};
    let output="builds/validation/configuration-circuits";
    std::fs::create_dir_all(output).unwrap();
    let mut state=Box::new(Circuits::EMPTY);
    for (w,h) in [(1024,768),(1920,1080)] {
        for step in 0..10 {
            let card=crate::ui::installer_layout::configuration_template_rect(step,Role::Console,w,h).unwrap();
            let mut pixels=vec![0x294357;w*h];
            let mut d=display(&mut pixels,w,h);
            state.capture(&mut d,card);
            let first=pixels.clone();
            assert!(!state.refresh(&mut d,20,false));
            assert!(!state.refresh(&mut d,500,true));
            assert!(first==pixels);
            assert!(state.refresh(&mut d,830,false));
            assert!(first.iter().zip(&pixels).filter(|(a,b)|a!=b).count()>200);
            for y in card.top..card.bottom() {
                assert!(pixels[y*w+card.left..y*w+card.right()].iter().all(|&v|v==0x294357));
            }
            let mut expected=vec![0x294357;w*h];
            paint(&mut display(&mut expected,w,h),card,830,None);
            assert!(pixels==expected);
            assert!(state.refresh(&mut d,6000,false));
            assert!(pixels==first);
            configuration_circuits::PREVIEW.with(|slot|slot.replace(Some(state)));
            pixels.fill(0);
            access_style::animate(((step as u32+1)<<8)|1,1000,false,true);
            assert!(match step {
                8=>d.face_template_frame(CONFIGURATION_TEMPLATE_BYTES,b"Everyday",4,false,&crate::runtime::face_setup::Setup::new(),true),
                9=>d.voice_template_frame(CONFIGURATION_TEMPLATE_BYTES,1,crate::ui::voice_setup_layout::Stage::Ready,0,0),
                _=>d.configuration_template_scene_data(CONFIGURATION_TEMPLATE_BYTES,step,1,
                    template_compositor::ConfigurationViewState{input:b"",masked:step==4,validation_error:false,network:None})
            });
            state=configuration_circuits::PREVIEW.with(|slot|slot.take().unwrap());
            let initial=pixels.clone();
            assert!(state.refresh(&mut d,330,false));
            assert!(pixels!=initial);
            assert!(state.refresh(&mut d,6000,false));
            assert!(pixels==initial);
            if step==0 && w==1920 && std::env::var_os("CIRCUIT_PREVIEW").is_some() {
                use std::io::Write;
                let mut pipe=std::process::Command::new("ffmpeg").args(["-loglevel","error","-y","-f","rawvideo",
                    "-pixel_format","rgb0","-video_size","1920x1080","-framerate","30","-i","-","-pix_fmt",
                    "yuv420p","-crf","14","-preset","fast","-movflags","+faststart",&format!("{output}/setup.mp4")])
                    .stdin(std::process::Stdio::piped()).spawn().unwrap();
                let mut input=pipe.stdin.take().unwrap();
                for frame in 0..180 {
                    if frame>0 {assert!(state.refresh(&mut d,6000+frame*1000/30,false));}
                    let bytes=unsafe {core::slice::from_raw_parts(pixels.as_ptr().cast::<u8>(),pixels.len()*4)};
                    input.write_all(bytes).unwrap();
                }
                drop(input);
                assert!(pipe.wait().unwrap().success());
                assert!(state.refresh(&mut d,12000,false));
                assert!(pixels==initial);
            }
            if matches!(step,0|2|8|9){write_ppm(&format!("{output}/{step}-{w}.ppm"),&pixels,w,h);}
        }
    }
}

// ------------------------=
// FUNC: interaction_performance
// DESC: Times production setup geometry, shell pointer routing, camera painting and streaming frame inspection on deterministic inputs.
// ------------------=
pub(super) fn interaction_performance() {
    use std::{hint::black_box,time::Instant};
    let repeats = 1000;
    let start = Instant::now();
    for i in 0..repeats {
        assert!(black_box(crate::ui::installer_layout::configuration_template_rect(
            black_box(i % 7), Role::Console, 1920, 1080)).is_some());
    }
    println!("Wizard control lookup ns/op {}", start.elapsed().as_nanos()/repeats as u128);
    let start=Instant::now();
    for i in 0..repeats {
        black_box(crate::ui::desktop_polish::target(1920,1080,black_box((i%1000) as i32),500));
    }
    println!("Desktop pointer routing ns/op {}",start.elapsed().as_nanos()/repeats as u128);
    let template=InstallerTemplate::parse(CONFIGURATION_TEMPLATE_BYTES).unwrap();
    let start=Instant::now();
    for _ in 0..repeats {
        black_box(crate::ui::face_setup_layout::binding(black_box(&template),b"faceMesh",1920,1080).unwrap());
    }
    println!("Face screen binding ns/op {}",start.elapsed().as_nanos()/repeats as u128);
    let (sw,sh)=(crate::runtime::face_setup::PREVIEW_WIDTH,crate::runtime::face_setup::PREVIEW_HEIGHT);
    let rgb:Vec<_>=(0..sw*sh*3).map(|i|(i*37) as u8).collect();
    let mut pixels=vec![0u32;640*480];
    let mut d=display(&mut pixels,640,480);
    let start=Instant::now();
    for _ in 0..100 {
        d.face_image(0,0,640,480,black_box(&rgb),sw,sh,255);
        black_box(&pixels);
    }
    println!("Camera 640x480 frame us/op {}",start.elapsed().as_micros()/100);
    for y in 0..480 { for x in 0..640 {
        let i=((y*sh/480)*sw+x*sw/640)*3;
        assert_eq!(pixels[y*640+x],u32::from_le_bytes([rgb[i],rgb[i+1],rgb[i+2],0]));
    }}
    let valid=pixels.clone();
    for (w,h,data,sw,sh) in [(0,480,rgb.as_slice(),sw,sh),(640,480,&rgb[..1],sw,sh),
        (640,480,rgb.as_slice(),0,sh),(640,480,rgb.as_slice(),usize::MAX,sh)] {
        d.face_image(0,0,w,h,data,sw,sh,255);
        assert_eq!(pixels,valid);
    }
    for format in [0,1] {for opacity in [0,127,255] {for recording in [false,true] {
        pixels.fill(0x00302010);d.format=format;d.recording_surface=recording;
        d.render_clip=Some(Region{left:17,top:23,right:610,bottom:455});
        d.face_image(9,11,620,450,&rgb,sw,sh,opacity);
        let result=pixels.clone();pixels.fill(0x00302010);
        for y in 23..455 {for x in 17..610 {
            let i=(((y-11)*sh/450)*sw+(x-9)*sw/620)*3;
            if opacity==255 {d.write_rgb_unchecked(x,y,rgb[i],rgb[i+1],rgb[i+2]);}
            else if opacity!=0 {d.blend_color_unchecked(x,y,rgb[i],rgb[i+1],rgb[i+2],opacity);}
        }}
        assert_eq!(pixels,result);
    }}}
    let mut source=String::from("REPLACE_COMPILE\n");
    for i in 0..240 {source.push_str(&format!("value_{i} = count + {i}\n"));}
    let start=Instant::now();
    for _ in 0..12 {
        for end in (24..source.len()).step_by(4) {
            black_box(crate::ui::app_assistant::source_frame::inspect_generated(black_box(&source.as_bytes()[..end]),true).unwrap());
        }
    }
    println!("Stream parser ms per growing draft {:.2}",start.elapsed().as_secs_f64()*1000.0/12.0);
}
