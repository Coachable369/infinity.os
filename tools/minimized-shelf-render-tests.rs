//! Runs the production shelf, glass recipe, bitmap and font rasterizers against a host-owned framebuffer.
use super::*;
#[test]
// ------------------------=
// FUNC: application_caret_uses_field_metrics_and_clip
// DESC: Verifies insertion pixels follow app-font advances, field bounds and blink visibility at both scales.
// ------------------=
fn application_caret_uses_field_metrics_and_clip() {
    use crate::ui::{geometry::Rect,text_input};
    let (width,height)=(400,100);
    let mut pixels=vec![0x201005u32;width*height];
    let mut d=DisplayDevice {buffer:pixels.as_mut_ptr(),width,height,stride:width,format:0,
        render_clip:None,fast_motion_frame:false,submissions:0,template_typography:[0;3],recording_surface:false};
    for scale in [1,2] {
        let r=Rect{x:10,y:10,width:180,height:(26*scale) as u32};
        for index in [0,1,4] {
            pixels.fill(0x201005);
            text_input::set_presentation(true,true,index,2,true);
            d.app_field_caret(r,b"Name",2,scale);
            let x=10+d.app_text_width(&b"Name"[..index],false,scale);
            let changed:Vec<usize>=pixels.iter().enumerate().filter_map(|(i,p)|(*p!=0x201005).then_some(i)).collect();
            assert_eq!(changed.len(),20*scale*scale);
            assert!(changed.iter().all(|i| i%width>=x && i%width<x+scale && i/width>=10 && i/width<10+26*scale));
        }
        for (visible,kind,narrow) in [(false,2,false),(true,1,false),(true,2,true)] {
            pixels.fill(0x201005);
            text_input::set_presentation(true,visible,4,kind,true);
            d.app_field_caret(Rect{width:if narrow {1}else{180},..r},b"Name",2,scale);
            assert!(pixels.iter().all(|p|*p==0x201005));
        }
    }
    text_input::set_presentation(false,false,0,0,false);
}
#[test]
// ------------------------=
// FUNC: personalization_panels_and_pointer_pixels
// DESC: Renders native panels for visual review and verifies every cursor is contained by its restoration bounds.
// ------------------=
fn personalization_panels_and_pointer_pixels() {
    use crate::ui::{geometry::Rect,cursor,input_preferences::{self,Preferences}};
    let (width,height)=(1280,800);
    let mut pixels=vec![0x201005u32;width*height];
    let mut d=DisplayDevice {buffer:pixels.as_mut_ptr(),width,height,stride:width,format:0,render_clip:None,fast_motion_frame:false,submissions:0,template_typography: [0; 3], recording_surface: false};
    input_preferences::apply(Preferences::defaults());
    d.settings_personalization_panel(Rect{x:40,y:60,width:600,height:620},1,true);
    d.settings_personalization_panel(Rect{x:670,y:60,width:560,height:362},1,false);
    use std::io::Write;
    let mut file=std::io::BufWriter::new(std::fs::File::create("build/personalization-panels.ppm").unwrap());
    write!(file,"P6\n{width} {height}\n255\n").unwrap();
    for p in &pixels {file.write_all(&[(*p&255)as u8,((*p>>8)&255)as u8,((*p>>16)&255)as u8]).unwrap();}
    for style in 0..10 {for size in [1,2,6] {for (x,y) in [(0,0),(500,500),(999,999)] {
        pixels.fill(0x201005);
        let mut p=Preferences::defaults();p.cursor_style=style;p.cursor_size=size;input_preferences::apply(p);
        let r=cursor::bounds(width as i32*x/1000,height as i32*y/1000,1,p,false);
        d.pointer_cursor(x,y);
        let mut changed=0;
        for (index,pixel) in pixels.iter().enumerate() {if *pixel!=0x201005 {
            assert!(r.contains(crate::ui::geometry::Point{x:(index%width)as i32,y:(index/width)as i32}));changed+=1;
        }}
        assert!(changed>0);
    }}}
    input_preferences::apply(Preferences::defaults());
}
use crate::primitives::UI_FONT_CELL_HEIGHT;
#[path = "../kernel/core/bootstrap/holographic_card.rs"]
mod holographic_card;
// ------------------------=
// FUNC: paint_card
// DESC: Renders the production fallback thumbnail for shelf fixtures without retained window surfaces.
// ------------------=
fn paint_card(d: &mut DisplayDevice, preview: &crate::ui::spatial::Preview,
              bounds: (usize,usize,usize,usize), selected: bool, key: &[u8]) {
    holographic_card::paint_card(d, preview.app, bounds, selected, key, |_, _| false);
}

#[test]
// ------------------------=
// FUNC: gravity_collections_render_circular_glass
// DESC: Checks untouched circle corners, distinct accent pixels, and renders production collection controls for visual review.
// ------------------=
fn gravity_collections_render_circular_glass() {
    let (width, height) = (1200, 420);
    let mut pixels = vec![0x201005u32; width * height];
    let mut d = DisplayDevice { buffer:pixels.as_mut_ptr(),width,height,stride:width,
        format:0,render_clip:None,fast_motion_frame:false,submissions:0,template_typography: [0; 3], recording_surface: false };
    for (i,label) in [b"Ideas".as_slice(),b"Projects",b"Inspiration",b"Archive"].iter().enumerate() {
        d.gravity_collection(30+i*290,40,240,240,label,0,i,i==0);
        assert_eq!(pixels[40*width+30+i*290],0x201005);
        assert_ne!(pixels[100*width+150+i*290],0x201005);
        assert_ne!(pixels[215*width+150+i*290],0x201005); // reflected lower hemisphere
    }
    d.spatial_glass_action(300,330,260,56,b"+ Add idea",true);
    d.spatial_glass_action(600,330,260,56,b"New category",false);
    let primary = pixels[350*width+320];
    let secondary = pixels[350*width+620];
    assert_ne!(primary, secondary);
    // Spatial actions inherit the shared kit, not a fixed historical palette.
    // Compare the text-free strip against the native button renderer itself.
    for (x, primary_state) in [(300usize, true), (600, false)] {
        let actual: Vec<u32> = (330..386).flat_map(|y|
            pixels[y*width+x..y*width+x+24].iter().copied()).collect();
        for y in 330..386 { pixels[y*width+x..y*width+x+260].fill(0x201005); }
        d.app_button_surface(crate::ui::geometry::Rect {
            x:x as i32,y:330,width:260,height:56,
        }, primary_state, 0, false, d.ui_scale());
        let expected: Vec<u32> = (330..386).flat_map(|y|
            pixels[y*width+x..y*width+x+24].iter().copied()).collect();
        assert_eq!(actual, expected);
    }
    d.spatial_glass_action(300,330,260,56,b"+ Add idea",true);
    d.spatial_glass_action(600,330,260,56,b"New category",false);
    use std::io::Write;
    let mut file=std::io::BufWriter::new(std::fs::File::create("build/infinity-gravity-controls.ppm").unwrap());
    write!(file,"P6\n{width} {height}\n255\n").unwrap();
    for pixel in pixels { file.write_all(&[(pixel&255)as u8,((pixel>>8)&255)as u8,((pixel>>16)&255)as u8]).unwrap(); }
}

#[test]
// ------------------------=
// FUNC: pill_text_is_centered_and_density_stable
// DESC: Measures rendered glyph ink and compares exact capsule pixels across display-density boundaries.
// ------------------=
fn pill_text_is_centered_and_density_stable() {
    let mut reference = None;
    for (width, height) in [(1280,720),(2560,1440),(3840,2160)] {
        let mut pixels = vec![0x102336u32; width * height];
        let mut d = DisplayDevice { buffer:pixels.as_mut_ptr(),width,height,stride:width,
            format:0,render_clip:None,fast_motion_frame:false,submissions:0,template_typography: [0; 3], recording_surface: false };
        d.glass_label_pill(40,40,240,44,b"File Navigator",true);
        let mut capsule = Vec::new();
        let (mut x0,mut y0,mut x1,mut y1) = (usize::MAX,usize::MAX,0,0);
        for y in 40..84 {
            for x in 40..280 {
                let p = pixels[y * width + x];
                capsule.push(p);
                if p & 255 > 200 && (p >> 8) & 255 > 215 && (p >> 16) & 255 > 225 {
                    x0=x0.min(x);x1=x1.max(x);y0=y0.min(y);y1=y1.max(y);
                }
            }
        }
        assert!(x0 < x1 && y0 < y1);
        assert!(((x0+x1) as isize - 320).abs() <= 6, "horizontal ink: {x0}..{x1}");
        assert!(((y0+y1) as isize - 124).abs() <= 6, "vertical ink: {y0}..{y1}");
        if let Some(expected) = &reference { assert_eq!(&capsule,expected); }
        else { reference=Some(capsule); }
    }
}
use crate::ui::spatial::{overview_bounds, Preview};
#[path = "../kernel/core/bootstrap/spatial_carousel.rs"]
mod carousel_renderer;

impl DisplayDevice {
    // ------------------------=
    // FUNC: set_render_clip
    // DESC: Supplies the host framebuffer clipping boundary used by the production sprite renderer.
    // ------------------=
    pub(crate) fn set_render_clip(&mut self, x: usize, y: usize, width: usize, height: usize) {
        self.render_clip = Some(Region {left:x.min(self.width), top:y.min(self.height),
            right:x.saturating_add(width).min(self.width), bottom:y.saturating_add(height).min(self.height)});
    }
}

#[test]
// ------------------------=
// FUNC: interrupted_carousel_cache_matches_fresh_frame
// DESC: Changing the origin geometry with the same destination must match a freshly prepared carousel.
// ------------------=
fn interrupted_carousel_cache_matches_fresh_frame() {
    use crate::ui::spatial::OVERVIEW_COUNT;
    let (width, height) = (960, 640);
    let background = vec![0x102336u32; width * height];
    let mut pixels = background.clone();
    let mut d = DisplayDevice {buffer:pixels.as_mut_ptr(),width,height,stride:width,format:0,render_clip:None,fast_motion_frame:false,submissions:0,template_typography: [0; 3], recording_surface: false};
    let mut previews = [Preview::EMPTY; 3];
    for (i, p) in previews.iter_mut().enumerate() { p.app = i as u8; }
    let mut origin = [(0,0,0,0); OVERVIEW_COUNT];
    for i in 0..3 { origin[i] = overview_bounds(i, 0, 0, 3); }
    carousel_renderer::invalidate();
    assert!(carousel_renderer::paint(&mut d, &previews, &origin, 1, 0, 120));
    for i in 0..3 { origin[i] = overview_bounds(i, 2, 255, 3); }
    pixels.copy_from_slice(&background);
    assert!(carousel_renderer::paint(&mut d, &previews, &origin, 1, 0, 120));
    let reused = pixels.clone();
    carousel_renderer::invalidate();
    pixels.copy_from_slice(&background);
    assert!(carousel_renderer::paint(&mut d, &previews, &origin, 1, 0, 120));
    assert_eq!(pixels, reused);
}

#[test]
// ------------------------=
// FUNC: holographic_glass_cards_render_on_isolated_stage
// DESC: Exercises production card pixels and writes a native visual proof without mock application contents.
// ------------------=
fn holographic_glass_cards_render_on_isolated_stage() {
    let (width,height)=(1440,900);
    let mut pixels=vec![0u32;width*height];
    let mut d=DisplayDevice {buffer:pixels.as_mut_ptr(),width,height,stride:width,format:0,render_clip:None,fast_motion_frame:false,submissions:0,template_typography: [0; 3], recording_surface: false};
    d.paint_bitmap_cover_rect(include_bytes!("../assets/desktop/spatial-world-2.bmp"),0,0,width,height);
    let before=pixels.clone();
    for (app,p,selected) in [(0,(150,280,330,290),false),(4,(960,280,330,290),false),(2,(470,235,500,395),true)] {
        let mut preview=crate::ui::spatial::Preview::EMPTY; preview.app=app;
        paint_card(&mut d, &preview, p, selected, if selected { b"focused" } else { b"left" });
    }
    assert_ne!(pixels,before);
    assert_eq!(&pixels[..width*200],&before[..width*200]);
    use std::io::Write;
    let mut file=std::io::BufWriter::new(std::fs::File::create("build/holographic-glass-proof.ppm").unwrap());
    write!(file,"P6\n{width} {height}\n255\n").unwrap();
    for pixel in pixels { file.write_all(&[(pixel&255)as u8,((pixel>>8)&255)as u8,((pixel>>16)&255)as u8]).unwrap(); }
}
use crate::ui::app_launcher::minimized_shelf::{self as shelf, Geometry, State};
#[path = "../kernel/core/bootstrap/glass.rs"]
mod glass;
#[path = "../kernel/core/bootstrap/minimized_shelf.rs"]
mod shelf_renderer;
#[path = "../kernel/core/bootstrap/desktop_widget_menu.rs"]
mod widget_menu_renderer;
#[path = "../kernel/core/bootstrap/app_shortcuts.rs"]
mod app_shortcuts_renderer;

#[test]
// ------------------------=
// FUNC: shortcut_drag_partial_pixels_match_full_composition
// DESC: Pixel-compares production themed shortcut drags, release and cancellation with full reference frames.
// ------------------=
fn shortcut_drag_partial_pixels_match_full_composition() {
    use crate::ui::app_launcher::shortcuts::{self,State};
    let (width,height)=(1200,800);
    let background=vec![0x102336u32;width*height];
    let mut pixels=background.clone();
    let mut display=DisplayDevice {buffer:pixels.as_mut_ptr(),width,height,stride:width,format:0,render_clip:None,fast_motion_frame:false,submissions:0,template_typography: [0; 3], recording_surface: false};
    shortcuts::publish(State::new());let _=shortcuts::take_changed();
    let mut state=State::new();state.place(11,100,150);
    for frame in 0..5 {
        if frame==1 {state.begin(11,100,150,true);state.motion(200,250);}
        if frame==2 {state.motion(400,350);}
        if frame==3 {state.drag=None;}
        if frame==4 {state.place(11,450,400);}
        shortcuts::publish(state);
        let (x,y,w,h)=shortcuts::take_damage(width,height).unwrap();
        assert!(w*h<width*height);
        let clip=Region{left:x,top:y,right:x+w,bottom:y+h};
        for row in y..y+h { let range=row*width+x..row*width+x+w;pixels[range.clone()].copy_from_slice(&background[range]); }
        display.render_clip=Some(clip);
        let p=state.stationary_positions()[11];
        if p != [0,0] {display.desktop_app_shortcut(11,width*p[0] as usize/1000,height*p[1] as usize/1000,false);}
        if state.drag.is_some() {display.desktop_app_shortcut(11,width*state.pointer[0] as usize/1000,height*state.pointer[1] as usize/1000,false);}
        display.render_clip=None;
        let mut expected=background.clone();let mut reference=display;reference.buffer=expected.as_mut_ptr();
        if p != [0,0] {reference.desktop_app_shortcut(11,width*p[0] as usize/1000,height*p[1] as usize/1000,false);}
        if state.drag.is_some() {reference.desktop_app_shortcut(11,width*state.pointer[0] as usize/1000,height*state.pointer[1] as usize/1000,false);}
        let mismatch=pixels.iter().zip(&expected).position(|(a,b)|a!=b);
        assert!(mismatch.is_none(),"shortcut damage mismatch in frame {frame}: {:?}, clip {:?}",mismatch.map(|i|(i%width,i/width)),(x,y,w,h));
        if frame==2 {
            use std::io::Write;
            let mut file=std::io::BufWriter::new(std::fs::File::create("build/shortcut-drag-proof.ppm").unwrap());
            write!(file,"P6\n{width} {height}\n255\n").unwrap();
            for pixel in &pixels {file.write_all(&[(*pixel&255) as u8,((*pixel>>8)&255) as u8,((*pixel>>16)&255) as u8]).unwrap();}
        }
    }
    shortcuts::publish(State::new());let _=shortcuts::take_changed();
}

#[test]
// ------------------------=
// FUNC: widget_chooser_partial_pixels_match_full_composition
// DESC: Exercises actual menu rasterization and opening/dismissal damage without stale checkmarks.
// ------------------=
fn widget_chooser_partial_pixels_match_full_composition() {
    use crate::ui::desktop_widgets::{self as widgets,State};
    let (width,height)=(800,600);
    let background=vec![0x102336u32;width*height];
    let mut pixels=background.clone();
    let mut display=DisplayDevice {buffer:pixels.as_mut_ptr(),width,height,stride:width,format:0,render_clip:None,fast_motion_frame:false,submissions:0,template_typography: [0; 3], recording_surface: false};
    widgets::publish(State::new()); let _=widgets::take_damage(width,height,1);
    for position in [Some(crate::ui::geometry::Point{x:200,y:180}),Some(crate::ui::geometry::Point{x:780,y:590}),None] {
        let mut state=State::new(); state.menu=position; widgets::publish(state);
        let damage=widgets::take_damage(width,height,1).unwrap();
        let clip=Region{left:damage.x.max(0) as usize,top:damage.y.max(0) as usize,right:(damage.right() as usize).min(width),bottom:(damage.bottom() as usize).min(height)};
        for y in clip.top..clip.bottom { let range=y*width+clip.left..y*width+clip.right; pixels[range.clone()].copy_from_slice(&background[range]); }
        display.render_clip=Some(clip); display.desktop_widget_menu(1); display.render_clip=None;
        let mut expected=background.clone(); let mut reference=display; reference.buffer=expected.as_mut_ptr(); reference.desktop_widget_menu(1);
        assert!(pixels==expected,"chooser partial composition differs at {position:?}");
        if position.is_some_and(|p|p.x==200) {
            use std::io::Write;
            let mut file=std::io::BufWriter::new(std::fs::File::create("build/widget-menu-proof.ppm").unwrap());
            write!(file,"P6\n{width} {height}\n255\n").unwrap();
            for pixel in &pixels { file.write_all(&[(*pixel&255) as u8,((*pixel>>8)&255) as u8,((*pixel>>16)&255) as u8]).unwrap(); }
        }
    }
    let mut state=State::new(); state.positions[1]=[201,201]; widgets::publish(state);
    let layout=crate::ui::system_layout::SystemLayout::new(width,height);
    let chat=layout.ai_chat_geometry(false);
    let x=(chat.composer.x+chat.composer.width as i32/2)*1000/width as i32;
    let y=(chat.composer.y+chat.composer.height as i32/2)*1000/height as i32;
    assert!(layout.ai_chat_target(x,y,false).is_some());
    state.visible &= !2; widgets::publish(state);
    assert!(layout.ai_chat_target(x,y,false).is_none());
    widgets::publish(State::new()); let _=widgets::take_damage(width,height,1);
}

impl DisplayDevice {
    // ------------------------=
    // FUNC: active_accent_surface
    // DESC: Uses the real default skin registry for semantic glass colors.
    // ------------------=
    pub(super) fn active_accent_surface(&self, surface: crate::ui::skin::AccentSurface) -> (u8, u8, u8) {
        crate::ui::skin::SkinRegistry::new()
            .accent_surface(surface)
            .channels()
    }
}

#[test]
// ------------------------=
// FUNC: empty_shelf_has_no_icon
// DESC: Verifies empty shelves preserve the complete application framebuffer and are unavailable to input.
// ------------------=
fn empty_shelf_has_no_icon() {
    let (width, height) = (1440, 900);
    let mut pixels = vec![0x102336u32; width * height];
    let mut display = DisplayDevice {
        buffer: pixels.as_mut_ptr(), width, height, stride: width, format: 0,
        render_clip: None, fast_motion_frame: false, submissions: 0,
        template_typography: [0; 3], recording_surface: false,
    };
    let state = State::new();
    let rail = Geometry::new(width, height, state).rail;
    let (x, y, w, h) = (rail.x as usize, rail.y as usize, rail.width as usize, rail.height as usize);
    let glass = pixels.clone();
    assert!(!state.visible());
    shelf::publish(state);
    display.minimized_app_shelf();
    assert_eq!(pixels, glass, "An empty shelf must leave every underlying application pixel intact");
    let mut populated = state;
    populated.set(shelf::COMMAND, true);
    assert!(populated.visible());
    let size = w * 3 / 5;
    // Positive control: the same exact comparison must detect real icon ink.
    display.launcher_icon(x + w / 2, y + h / 2 - 20, 26, size);
    assert!((y + h / 2 - 20 - size / 2..y + h / 2 - 20 + size / 2).any(|row| {
        let start = row * width + x + w / 2 - size / 2;
        pixels[start..start + size] != glass[start..start + size]
    }));
}

#[test]
// ------------------------=
// FUNC: shelf_partial_frames_match_complete_frames
// DESC: Pixel-compares every overlay transition with full composition, including menu dismissal and overflow.
// ------------------=
fn shelf_partial_frames_match_complete_frames() {
    for (width, height) in [(800, 600), (1440, 900), (2560, 1440)] {
        let mut pixels = vec![0u32; width * height];
        let mut display = DisplayDevice {
            buffer: pixels.as_mut_ptr(),
            width,
            height,
            stride: width,
            format: 0,
            render_clip: None,
            fast_motion_frame: false,
            submissions: 0,
            template_typography: [0; 3], recording_surface: false,
        };
        display.paint_bitmap_cover_box(
            include_bytes!("../assets/desktop/infinity-default-dark-wallpaper-v2.bmp"),
            0,
            0,
            width,
            height,
        );
        let background = pixels.clone();
        shelf::publish(State::new());
        let _ = shelf::take_damage(width, height);
        display.minimized_app_shelf();
        for step in 0..11 {
            let mut state = State::new();
            for id in [1, shelf::COMMAND, shelf::EDITOR, shelf::SETTINGS] {
                state.set(id, true);
            }
            if step >= 1 && step <= 4 {
                state.menu = Some(shelf::COMMAND);
                state.row = Some((step - 1) % 3);
                state.hover = Some(shelf::COMMAND);
            }
            if step == 5 {
                state.hover = Some(shelf::EDITOR);
                state.row = Some(2);
            }
            if step == 6 {
                for id in 0..shelf::COUNT {
                    state.set(id, true);
                }
                state.scroll(2, Geometry::new(width, height, state).capacity);
            }
            if step == 7 {
                state = State::new();
            }
            if step == 8 {
                state.left = true;
                state.menu = Some(shelf::COMMAND);
            }
            if step == 9 {
                state.floating = [401, 221];
            }
            if step == 10 {
                state.drag = Some((600, 300, 10, 10));
            }
            state.expanded = state.menu.is_some() || state.hover.is_some();
            shelf::publish(state);
            shelf::animate(step as u64 * 300, true);
            if let Some(damage) = shelf::take_damage(width, height) {
                let damage=damage.union(Geometry::new(width,height,state).animation_damage(state));
                let clip = Region {
                    left: damage.x.max(0) as usize,
                    top: damage.y.max(0) as usize,
                    right: (damage.right().max(0) as usize).min(width),
                    bottom: (damage.bottom().max(0) as usize).min(height),
                };
                for y in clip.top..clip.bottom {
                    let range = y * width + clip.left..y * width + clip.right;
                    pixels[range.clone()].copy_from_slice(&background[range]);
                }
                display.render_clip = Some(clip);
                display.minimized_app_shelf();
                display.render_clip = None;
            }
            let mut expected = background.clone();
            let mut reference = display;
            reference.buffer = expected.as_mut_ptr();
            reference.minimized_app_shelf();
            if pixels != expected { let diffs:Vec<_>=pixels.iter().zip(&expected).enumerate().filter(|(_, (a,b))|a!=b).map(|(i,_)|(i%width,i/width)).collect(); eprintln!("diff bounds {:?} {:?} count {}",diffs.first(),diffs.last(),diffs.len()); }
            assert!(
                pixels == expected,
                "incremental pixels differ at {width}x{height} step {step}"
            );
            if width == 1440 && matches!(step, 2 | 5 | 8 | 9) {
                use std::io::Write;
                let mut file = std::io::BufWriter::new(
                    std::fs::File::create(match step {
                        5 => "build/minimized-shelf-actions.ppm",
                        8 => "build/minimized-shelf-left.ppm",
                        9 => "build/minimized-shelf-floating.ppm",
                        _ => "build/minimized-shelf-render.ppm",
                    })
                    .unwrap(),
                );
                write!(file, "P6\n{width} {height}\n255\n").unwrap();
                for pixel in &pixels {
                    file.write_all(&[
                        (*pixel & 255) as u8,
                        ((*pixel >> 8) & 255) as u8,
                        ((*pixel >> 16) & 255) as u8,
                    ])
                    .unwrap();
                }
            }
        }
    }
}

#[test]
// ------------------------=
// FUNC: shelf_bubble_animation_frames
// DESC: Renders production bubble keyframes and proves partial redraw equals complete composition throughout travel.
// ------------------=
fn shelf_bubble_animation_frames() {
    use std::io::Write;
    let (width,height)=(1440,900);
    let mut pixels=vec![0u32;width*height];
    let mut display=DisplayDevice {buffer:pixels.as_mut_ptr(),width,height,stride:width,format:0,render_clip:None,fast_motion_frame:false,submissions:0,template_typography:[0;3],recording_surface:false};
    display.paint_bitmap_cover_box(include_bytes!("../assets/desktop/infinity-default-dark-wallpaper-v2.bmp"),0,0,width,height);
    let background=pixels.clone();
    let mut state=State::new();state.set(shelf::EDITOR,true);state.hover=Some(shelf::EDITOR);state.expanded=true;state.row=Some(0);
    shelf::publish(state);shelf::animate(0,true);display.minimized_app_shelf();
    state.row=Some(3);shelf::publish(state);shelf::animate(100,false);
    for (frame,time) in [100,130,160,190,220,250,280,340,410,500,570].into_iter().enumerate() {
        if time==250 {state.selected_row=3;shelf::publish(state);}
        shelf::animate(time,false);
        let g=Geometry::new(width,height,state);
        let damage=g.animation_damage(state);
        let clip=Region {left:damage.x.max(0)as usize,top:damage.y.max(0)as usize,right:(damage.right().max(0)as usize).min(width),bottom:(damage.bottom().max(0)as usize).min(height)};
        for y in clip.top..clip.bottom {let range=y*width+clip.left..y*width+clip.right;pixels[range.clone()].copy_from_slice(&background[range]);}
        display.render_clip=Some(clip);display.minimized_app_shelf();display.render_clip=None;
        let mut expected=background.clone();let mut reference=display;reference.buffer=expected.as_mut_ptr();reference.minimized_app_shelf();
        assert_eq!(pixels,expected,"partial repaint at frame {frame}");
        let r=g.rail;
        let mut file=std::io::BufWriter::new(std::fs::File::create(format!("build/task-tray-bubble-{frame:02}.ppm")).unwrap());
        write!(file,"P6\n{} {}\n255\n",r.width,r.height).unwrap();
        for y in r.y as usize..r.bottom()as usize {for x in r.x as usize..r.right()as usize {let p=pixels[y*width+x];file.write_all(&[(p&255)as u8,((p>>8)&255)as u8,((p>>16)&255)as u8]).unwrap();}}
    }
}

#[test]
// ------------------------=
// FUNC: shelf_expansion_endpoint_repaints_complete_spine
// DESC: Compares timed expansion and rapid hover partial frames with full production composition.
// ------------------=
fn shelf_expansion_endpoint_repaints_complete_spine() {
    let (width,height)=(1440,900);
    let background=vec![0x302010u32;width*height];
    let mut pixels=background.clone();
    let mut d=DisplayDevice {buffer:pixels.as_mut_ptr(),width,height,stride:width,format:0,
        render_clip:None,fast_motion_frame:false,submissions:0,template_typography:[0;3],recording_surface:false};
    let mut state=State::new();state.set(shelf::EDITOR,true);
    shelf::publish(state);shelf::animate(0,true);let _=shelf::take_damage(width,height);
    d.minimized_app_shelf();
    state.hover=Some(shelf::EDITOR);state.expanded=true;shelf::publish(state);
    for time in (0..=480).step_by(16) {
        if time>=256 {state.row=Some((time/16)%5);shelf::publish(state);}
        shelf::animate(time as u64,false);
        let g=Geometry::new(width,height,state);
        let mut damage=g.animation_damage(state);
        if let Some(other)=shelf::take_damage(width,height) {damage=damage.union(other);}
        let clip=Region{left:damage.x.max(0)as usize,top:damage.y.max(0)as usize,
            right:(damage.right().max(0)as usize).min(width),bottom:(damage.bottom().max(0)as usize).min(height)};
        for y in clip.top..clip.bottom {let r=y*width+clip.left..y*width+clip.right;pixels[r.clone()].copy_from_slice(&background[r]);}
        d.render_clip=Some(clip);d.minimized_app_shelf();d.render_clip=None;
        let mut expected=background.clone();let mut full=d;full.buffer=expected.as_mut_ptr();full.minimized_app_shelf();
        assert_eq!(pixels,expected,"partial expansion/hover frame at {time}ms");
    }
}
