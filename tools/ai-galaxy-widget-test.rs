//! Behavioral proof of shared Weather edges, galaxy artwork and custom native surfaces.
use super::*;
use ui::{geometry::Rect, installer_template::InstallerTemplateElement, widget_material as material};

// ------------------------=
// FUNC: verify
// DESC: Exercises unchanged Weather pixels, height-capped shared coverage, actual AI surface dispatch and custom recipe authority.
// ------------------=
pub fn verify() {
    weather_pixels();coverage_pixels();surface_pixels();scene_pixels();
}

// ------------------------=
// FUNC: display
// DESC: Creates the production framebuffer adapter over a bounded pixel fixture.
// ------------------=
fn display(pixels:&mut [u32],width:usize,height:usize)->DisplayDevice {
    DisplayDevice{buffer:pixels.as_mut_ptr(),width,height,stride:width,format:0,render_clip:None,
        fast_motion_frame:false,submissions:0,template_typography:[0;3],recording_surface:false}
}

// ------------------------=
// FUNC: factory
// DESC: Builds an explicit factory panel fixture without overwriting a user's saved desktop document.
// ------------------=
fn factory()->InstallerTemplateElement<'static> {
    let mut e=ui::desktop_template::element(3,2).unwrap();
    e.kind=1;e.role=2;e.surface_material=0;e.corner_style=0;e.corner_radius=10;
    e.fill=[16,27,58,230];e.border=[134,199,255,255];e.image_asset=b"";
    e.opacity=100;e.hidden=false;e.text=b"";e
}

// ------------------------=
// FUNC: blend
// DESC: Computes independent expected RGB framebuffer bytes from straight-alpha artwork.
// ------------------=
fn blend(background:u32,rgba:[u8;4])->u32 {
    let a=u32::from(rgba[3]);let mut out=0;
    for c in 0..3 {out|=((((background>>(8*c))&255)*(255-a)+u32::from(rgba[c])*a)/255)<<(8*c);}
    out
}

// ------------------------=
// FUNC: legacy_weather
// DESC: Retains the original Weather byte-sampling equation as an independent before-change pixel oracle.
// ------------------=
fn legacy_weather(width:usize,height:usize,x:usize,y:usize,day:bool,phase:u8)->[u8;4] {
    const FRAMES:[&[u8];4]=[include_bytes!("../assets/ui-design-kit/default/weather-day.bmp"),
        include_bytes!("../assets/ui-design-kit/default/weather-cloud-1.bmp"),
        include_bytes!("../assets/ui-design-kit/default/weather-cloud-2.bmp"),
        include_bytes!("../assets/ui-design-kit/default/weather-cloud-3.bmp")];
    const NIGHT:&[u8]=include_bytes!("../assets/ui-design-kit/default/weather-glass.bmp");
    let index=usize::from(phase/32);let mix=u16::from(phase%32);
    let (first,next)=(FRAMES[index],FRAMES[(index+1)%4]);
    let row=(255-y*256/height)*512;let at=54+4*(row+x*512/width);
    let channel=|c:usize|{let cloud=(u16::from(first[at+c])*(32-mix)+u16::from(next[at+c])*mix)/32;
        if day{cloud as u8}else{((u16::from(NIGHT[at+c])*7+cloud)/8)as u8}};
    [channel(2),channel(1),channel(0),first[at+3]]
}

// ------------------------=
// FUNC: weather_pixels
// DESC: Compares every production Weather pixel with the original formula at both densities, opacity stops, day/night and all frame transitions.
// ------------------=
fn weather_pixels() {
    for width in [137,280,560] {
        let height=width/2;let mut pixels=vec![0; width*height];
        let mut target=display(&mut pixels,width,height);
        for day in [false,true] {for phase in [0,31,32,63,64,95,96,127] {for opacity in [0,63,127,191,255] {
            pixels.fill(0x392713);target.weather_sky(0,0,width,height,opacity,day,phase);
            for y in 0..height {for x in 0..width {
                let mut expected=legacy_weather(width,height,x,y,day,phase);
                assert_eq!(material::weather_pixel(width,height,x,y,day,phase),expected);
                expected[3]=(u16::from(expected[3])*u16::from(opacity)/255)as u8;
                assert_eq!(pixels[y*width+x],blend(0x392713,expected));
            }}
        }}}
    }
}

// ------------------------=
// FUNC: coverage_pixels
// DESC: Compares all Weather coverage and extended top/bottom caps at matched width, including odd dimensions and full transparency.
// ------------------=
fn coverage_pixels() {
    let art=material::galaxy_art();assert_eq!((art.width(),art.height()),(512,768));
    for y in 0..art.height() {for x in 0..art.width() {assert_eq!(art.rgba(x,y).unwrap()[3],255);}}
    for width in [1,137,280,560] {
        let height=(width/2).max(1);let tall=height*3+17;let top=height/2;
        for y in 0..height {for x in 0..width {
            let expected=legacy_weather(width,height,x,y,true,0)[3];
            assert_eq!(material::coverage(width,height,x,y),expected);
            let ty=if y<top{y}else{tall-(height-y)};
            assert_eq!(material::coverage(width,tall,x,ty),expected);
            for opacity in [0,63,127,191,255] {
                assert_eq!(material::galaxy_pixel(art,width,tall,x,ty,opacity)[3],
                    (u16::from(expected)*u16::from(opacity)/255)as u8);
            }
        }}
        let cap=(height*16).div_ceil(256).max(1);
        for y in cap..tall-cap {for x in 0..width {
            assert_eq!(material::coverage(width,tall,x,y),legacy_weather(512,256,x*512/width,128,true,0)[3]);
        }}
    }
    assert_eq!(material::coverage(0,100,0,0),0);
    assert_eq!(material::coverage(100,0,0,0),0);
    assert_eq!(material::coverage(100,100,100,0),0);
    assert_eq!(material::coverage(100,100,0,100),0);
}

// ------------------------=
// FUNC: surface_pixels
// DESC: Exercises real AI material pixels, clipping, opacity and explicit custom material, corner, color and image rendering without smoke.
// ------------------=
fn surface_pixels() {
    let e=factory();assert!(material::factory_ai_surface(e));
    let mut current=e;current.fill=[14,28,54,230];current.border=[54,87,116,255];
    assert!(material::factory_ai_surface(current));
    let mut variants=vec![];
    let mut v=e;v.surface_material=2;variants.push(v);
    v=e;v.corner_style=2;variants.push(v);
    v=e;v.corner_radius=20;variants.push(v);
    v=e;v.fill[0]=29;variants.push(v);
    v=e;v.border[2]=99;variants.push(v);
    v=e;v.image_asset=b"custom.bmp";v.kind=2;variants.push(v);
    v=e;v.fill=current.fill;variants.push(v);
    v=e;v.border=current.border;variants.push(v);
    let art=material::galaxy_art();
    for scale in [1,2] {
        let (width,height)=(320*scale,540*scale);
        let r=Rect{x:(20*scale)as i32,y:(20*scale)as i32,width:(280*scale)as u32,height:(480*scale)as u32};
        let mut pixels=vec![0x392713;width*height];let mut expected=pixels.clone();
        let mut target=display(&mut pixels,width,height);let mut reference=display(&mut expected,width,height);
        for percent in [0,25,50,75,100] {
            pixels.fill(0x392713);let mut styled=e;styled.opacity=100-percent;
            target.ai_widget_surface(styled,None,r);
            for y in 0..height {for x in 0..width {
                let inside=r.contains(ui::geometry::Point{x:x as i32,y:y as i32});
                let wanted=if inside {blend(0x392713,material::galaxy_pixel(art,r.width as usize,r.height as usize,
                    x-r.x as usize,y-r.y as usize,(255u16*u16::from(styled.opacity)/100)as u8))}else{0x392713};
                assert_eq!(pixels[y*width+x],wanted);
            }}
        }
        pixels.fill(0x392713);target.ai_widget_surface(e,None,r);let full=pixels.clone();
        pixels.fill(0x392713);target.ai_widget_surface(current,None,r);assert_eq!(pixels,full);
        let mut borderless=e;borderless.border[3]=0;
        assert!(material::factory_ai_surface(borderless));
        pixels.fill(0x392713);target.ai_widget_surface(borderless,None,r);assert_eq!(pixels,full);
        let clip=Rect{x:r.x+7,y:r.y+9,width:r.width/2,height:r.height/2};
        pixels.fill(0x392713);target.intersect_render_clip(clip.x as usize,clip.y as usize,clip.width as usize,clip.height as usize);
        target.ai_widget_surface(e,None,r);target.render_clip=None;
        for y in 0..height {for x in 0..width {
            assert_eq!(pixels[y*width+x],if clip.contains(ui::geometry::Point{x:x as i32,y:y as i32}){full[y*width+x]}else{0x392713});
        }}
        for variant in &variants {
            assert!(!material::factory_ai_surface(*variant));pixels.fill(0x392713);expected.fill(0x392713);
            let image=Some(include_bytes!("../assets/ui-design-kit/default/ai-galaxy-glass.bmp").as_slice());
            target.ai_widget_surface(*variant,image,r);
            reference.template_element_in_rect(*variant,image,None,ui::installer_layout::InstallerRect{
                left:r.x as usize,top:r.y as usize,width:r.width as usize,height:r.height as usize});
            assert_eq!(pixels,expected);
        }
    }
}

// ------------------------=
// FUNC: scene_pixels
// DESC: Verifies the actual scene3 surface dispatch and captures production foreground controls beside unchanged Weather.
// ------------------=
fn scene_pixels() {
    let saved=ui::desktop_widgets::current();
    let template=ui::desktop_template::template().unwrap();
    let element=ui::desktop_template::element(3,2).unwrap();
    let skip:Vec<u8>=(0..template.element_count(3).unwrap()).filter_map(|i|template.element_at(3,i))
        .filter(|e|e.role!=2).map(|e|e.role).collect();
    for (width,height) in [(1280,800),(2560,1600)] {
        let r=ui::desktop_template::bounds(3,2,width,height).unwrap();
        let mut pixels=vec![0x392713;width*height];let mut expected=pixels.clone();
        let mut target=display(&mut pixels,width,height);let mut reference=display(&mut expected,width,height);
        for minimized in [false,true] {for shadow in [false,true] {for percent in [0,25,50,75,100] {
            let frame=if minimized {Rect{height:(50*target.ui_scale())as u32,..r}}else{r};
            let mut state=saved;state.set_percent(1,percent);ui::desktop_widgets::publish(state);
            pixels.fill(0x392713);expected.fill(0x392713);
            assert!(target.desktop_template_scene_with_ai_panel(ui::desktop_template::BYTES,3,&[],None,shadow,&skip,Some(frame)));
            let mut styled=element;styled.opacity=state.material_alpha(1,element.opacity);
            if shadow {reference.widget_shadow(frame,reference.ui_scale());}
            reference.ai_widget_surface(styled,template.asset(element.image_asset),frame);
            assert_eq!(pixels,expected);
            if percent==100 {
                assert_eq!(pixels.iter().any(|p|*p!=0x392713),shadow);
            }
            let full=pixels.clone();pixels.fill(0x392713);
            let clip=Rect{x:frame.x+3,y:frame.y+2,width:frame.width-6,height:frame.height.min(24)};
            target.intersect_render_clip(clip.x as usize,clip.y as usize,clip.width as usize,clip.height as usize);
            assert!(target.desktop_template_scene_with_ai_panel(ui::desktop_template::BYTES,3,&[],None,shadow,&skip,Some(frame)));
            target.render_clip=None;
            for y in 0..height {for x in 0..width {
                assert_eq!(pixels[y*width+x],if clip.contains(ui::geometry::Point{x:x as i32,y:y as i32}){full[y*width+x]}else{0x392713});
            }}
        }}}
        ui::desktop_widgets::publish(saved);
        let layout=ui::system_layout::SystemLayout::new(width,height);let s=layout.scale();let g=layout.ai_chat_geometry(false);
        target.paint_bitmap_cover_rect(include_bytes!("../assets/desktop/infinity-shell-wallpaper-v3.bmp"),0,0,width,height);
        ui::widget_keyframes::advance(2,255,0,true);
        target.weather_widget(s,Some((65,0,100,false)),None,100,b"Chicago",false,b"",false,b"");
        target.widget_shadow(g.panel,s);
        assert!(target.desktop_template_scene(ui::desktop_template::BYTES,3,&[],Some((g.panel.x-r.x,g.panel.y-r.y)),false,&[65,66,67,68,69,70,71]));
        target.widget_grip(g.panel.x.max(0)as usize,g.panel.y.max(0)as usize,s);
        target.ai_widget_header(g,b"Say Infinity",false,false,s,(134,199,255));
        target.ai_widget_model(g.model,b"Hermes 3 Llama 3.2 3B",s);
        target.desktop_bound_surface(67,g.timeline);target.ai_widget_empty_timeline(g.timeline,s);
        target.ai_widget_composer(g.composer,b"",0,None,s,(134,199,255));target.ai_widget_send(g.send,false,s);
        let mut ppm=format!("P6\n{width} {height}\n255\n").into_bytes();
        for pixel in pixels {ppm.extend_from_slice(&[pixel as u8,(pixel>>8)as u8,(pixel>>16)as u8]);}
        std::fs::create_dir_all("builds/validation/ai-galaxy-widget").unwrap();
        std::fs::write(format!("builds/validation/ai-galaxy-widget/native-{width}.ppm"),ppm).unwrap();
    }
    ui::desktop_widgets::publish(saved);
}
