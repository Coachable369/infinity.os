//! Repository-local draft rendering transport; pixels come from unchanged native production painters.
use std::{path::{Path,PathBuf},sync::OnceLock};

struct PreviewAssets {
    values:Vec<(Vec<u8>,Vec<u8>)>,
    precision:Option<usize>,
    background:Vec<u8>,
    template:Vec<u8>,
}
static ASSETS:OnceLock<PreviewAssets>=OnceLock::new();

// ------------------------=
// FUNC: basename
// DESC: Matches canonical template artwork names without treating user-controlled asset identifiers as filesystem paths.
// ------------------=
fn basename(name:&[u8])->&[u8] {name.rsplit(|byte|*byte==b'/').next().unwrap_or(name)}

// ------------------------=
// FUNC: asset_override
// DESC: Supplies validated unsaved binary assets only in the host-preview build, never altering native OS execution.
// ------------------=
pub(crate) fn asset_override(name:&[u8])->Option<&'static [u8]> {
    let assets=ASSETS.get()?;
    assets.values.iter().find(|(key,_)|key==name)
        .or_else(||assets.values.iter().find(|(key,_)|basename(key)==basename(name)))
        .or_else(||assets.values.iter().find(|(key,_)|{
            let (a,b)=(basename(key),basename(name));
            a.len()>4 && b.len()>4 && (&a[a.len()-4..]==b".bmp" || &a[a.len()-4..]==b".png")
                && (&b[b.len()-4..]==b".bmp" || &b[b.len()-4..]==b".png")
                && a[..a.len()-4]==b[..b.len()-4]
        })).map(|(_,bytes)|bytes.as_slice())
}

// ------------------------=
// FUNC: precision_art
// DESC: Retrieves the validated pending atlas in constant time for per-pixel native image sampling.
// ------------------=
pub(crate) fn precision_art()->Option<&'static [u8]> {
    let assets=ASSETS.get()?;
    Some(assets.values[assets.precision?].1.as_slice())
}

// ------------------------=
// FUNC: background
// DESC: Supplies the validated draft wallpaper to the unchanged native panel entrance sampler.
// ------------------=
pub(crate) fn background()->&'static[u8] {ASSETS.get().map(|assets|assets.background.as_slice()).unwrap_or(&[])}

// ------------------------=
// FUNC: settings_template_bytes
// DESC: Gives the production Settings parser the validated unsaved document for this isolated preview process.
// ------------------=
pub(crate) fn settings_template_bytes()->Option<&'static[u8]> {Some(ASSETS.get()?.template.as_slice())}

// ------------------------=
// FUNC: desktop_template_bytes
// DESC: Uses the unsaved desktop payload only when it is a valid desktop document.
// ------------------=
pub(crate) fn desktop_template_bytes()->Option<&'static[u8]> {
    let bytes=ASSETS.get()?.template.as_slice();
    crate::ui::installer_template::InstallerTemplate::parse_desktop(bytes).ok().map(|_|bytes)
}

// ------------------------=
// FUNC: app_scene_template_bytes
// DESC: Supplies draft application bindings exclusively to the isolated native Studio painter.
// ------------------=
pub(crate) fn app_scene_template_bytes()->Option<&'static[u8]> {
    let bytes=ASSETS.get()?.template.as_slice();
    (bytes.len()>=8 && (&bytes[..4]==b"ISC1" || &bytes[..4]==b"ISC2")).then_some(bytes)
}

// ------------------------=
// FUNC: render_editor
// DESC: Paints the real editor at the authored viewport using its production chrome and content renderer.
// ------------------=
fn render_editor(width:usize,height:usize,screen:u8)->Vec<u8> {
    use crate::ui::{geometry::Rect,system_layout::DesktopAppWindowGeometry,editor_tools};
    let rect=|x:i32,y:i32,w:usize,h:usize|Rect{x,y,width:w as u32,height:h as u32};
    let window=DesktopAppWindowGeometry {
        window:rect(0,0,width,height), title:rect(12,0,width.saturating_sub(140),48),
        minimize:rect(width as i32-106,11,26,26), maximize:rect(width as i32-72,11,26,26),
        close:rect(width as i32-38,11,26,26), toolbar:rect(0,48,width,42),
        content:rect(16,102,width.saturating_sub(32),height.saturating_sub(118)),
    };
    editor_tools::preferences::publish(editor_tools::preferences::Preferences::new());
    let mut view = editor_tools::Presentation::new();
    if screen == 2 {
        view.field = editor_tools::Field::Find;
        view.query[..8].copy_from_slice(b"Infinity");
        view.query_len = 8;
    }
    editor_tools::publish(view);
    let mut pixels=vec![0u32;width*height];
    let mut display=crate::DisplayDevice{buffer:pixels.as_mut_ptr(),width,height,stride:width,format:0,
        render_clip:None,fast_motion_frame:false,submissions:0,template_typography:[0;3],recording_surface:false};
    display.editor_window(window,b"",0,true,false,1);
    if screen == 1 {
        display.desktop_editor_unsaved_dialog(window.window,b"Untitled",2,1);
    }
    display.precision_window_frame(window.window,true,1);
    let mut rgba=Vec::with_capacity(width*height*4);
    for p in pixels {rgba.extend_from_slice(&[p as u8,(p>>8)as u8,(p>>16)as u8,255]);}
    rgba
}

// ------------------------=
// FUNC: render_carousel
// DESC: Draws the native switcher with a rendered editor window and inactive app icons.
// ------------------=
fn render_carousel(width:usize,height:usize)->Vec<u8> {
    let mut pixels=vec![0x221509u32;width*height];
    let mut display=crate::DisplayDevice{buffer:pixels.as_mut_ptr(),width,height,stride:width,format:0,
        render_clip:None,fast_motion_frame:false,submissions:0,template_typography:[0;3],recording_surface:false};
    let editor = render_editor(960, 540, 0);
    let frame=crate::ui::spatial::OverviewFrame::new(None,2,0,5,255);
    for &i in &frame.order[..frame.count] {
        let (x,y,w,h)=frame.bounds[i];
        crate::holographic_card::paint_card(&mut display,i as u8,(x*width/1000,y*height/1000,
            w*width/1000,h*height/1000),i==2,crate::ui::spatial::carousel_slot(i,2,5).0,|d,(x,y,w,h)| {
                if i != 2 { return false; }
                let width = w.min(h * 960 / 540);
                let height = width * 540 / 960;
                for row in 0..height {
                    for col in 0..width {
                        let source = ((row * 540 / height) * 960 + col * 960 / width) * 4;
                        let pixel = u32::from_le_bytes(editor[source..source+4].try_into().unwrap());
                        unsafe { *d.buffer.add((y+(h-height)/2+row)*d.stride+x+(w-width)/2+col) = pixel; }
                    }
                }
                true
            });
    }
    pixels.into_iter().flat_map(|p|[p as u8,(p>>8)as u8,(p>>16)as u8,255]).collect()
}

// ------------------------=
// FUNC: render_world_card
// DESC: Paints the selected environment artwork and bound labels through World Shift's native methods.
// ------------------=
fn render_world_card(width:usize,height:usize,index:Option<usize>)->Vec<u8> {
    let mut pixels=vec![0u32;width*height];
    let mut display=crate::DisplayDevice{buffer:pixels.as_mut_ptr(),width,height,stride:width,format:0,
        render_clip:None,fast_motion_frame:false,submissions:0,template_typography:[0;3],recording_surface:false};
    let panel=display.active_accent_surface(crate::ui::skin::AccentSurface::Widget);
    let outline=display.active_accent_surface(crate::ui::skin::AccentSurface::WindowOutline);
    display.paint_glass_panel_material(0,0,width,height,false,panel,outline,display.active_background_effects().0);
    if let Some(index)=index {
    display.world_card_art(index,(0,0,width,height));
    display.world_card_labels(index,(0,0,width,height),[b"Home".as_slice(),b"Create",b"Research",b"Explore"][index],
        if index==0 {b"Active environment"} else {b"Save a layout here"},b"");
    } else {display.holographic_overview_labels((0,0,width,height),false); }
    pixels.into_iter().flat_map(|p|[p as u8,(p>>8)as u8,(p>>16)as u8,255]).collect()
}

// ------------------------=
// FUNC: render_file_preview
// DESC: Feeds the native read-only file viewer representative contents for design-time editing.
// ------------------=
fn render_file_preview(width:usize,height:usize,main:bool)->Vec<u8> {
    use crate::ui::{file_preview as p, geometry::Rect};
    let mut state=p::Preview::new();
    state.open=true;
    state.rect=Rect{x:0,y:0,width:width as u32,height:height as u32};
    state.kind=p::Kind::Text;
    let path=b"/home/default/documents/readme.md";
    state.path[..path.len()].copy_from_slice(path);
    state.path_len=path.len();
    let text=b"# Project notes\n\nReview the document in Quick Look.\n";
    state.length=p::load(|b|{b[..text.len()].copy_from_slice(text);Some(text.len())}).unwrap();
    state.lines=p::text_rows(text,state.columns(),|_,_|{});
    p::publish(state);
    let mut pixels=vec![0u32;width*height];
    let mut display=crate::DisplayDevice{buffer:pixels.as_mut_ptr(),width,height,stride:width,format:0,
        render_clip:None,fast_motion_frame:false,submissions:0,template_typography:[0;3],recording_surface:false};
    if main {
        let window=Rect{x:0,y:0,width:width as u32,height:height as u32};
        display.glass_window_substrate(window,false);
        display.navigator_chrome(window,1,false,0,None,[false;3],false,false,None,true);
        let area=crate::ui::system_layout::SystemLayout::new(width,height).navigator_contents(window);
        let content_width=area.width as usize;
        let x=area.x as usize+28;
        let y=area.y as usize+crate::ui::system_layout::NAVIGATOR_CONTENT_INSET;
        display.intersect_render_clip(area.x as usize,area.y as usize,content_width,area.height as usize);
        let gap=content_width.saturating_sub(55)/4;
        display.navigator_columns(x,y,gap,1);
        for (index,name) in [b".".as_slice(),b"..",b"Documents",b"Downloads",b"Projects"].iter().enumerate() {
            display.navigator_item(x,y,gap,74,content_width,1,true,index,index,false,false,3,name,b"Folder",b"0");
        }
        display.render_clip = None;
        display.precision_window_frame(window,true,1);
    } else {display.file_preview_overlay();}
    p::close();
    pixels.into_iter().flat_map(|p|[p as u8,(p>>8)as u8,(p>>16)as u8,255]).collect()
}

// ------------------------=
// FUNC: render_application_title
// DESC: Uses compositor title artwork for Studio canvases whose content comes from a client surface.
// ------------------=
fn render_application_title(width:usize,height:usize,app:u8)->Vec<u8> {
    const TITLES:[&[u8];12]=[b"File Navigator",b"Text Editor",b"Command Window",b"Task Manager",b"System Settings",b"Infinity Browser",b"InfinityCode",b"Infinity Memory",b"Infinity Fabric",b"Media Player",b"World Shift",b"Holographic Desktop"];
    let mut pixels=vec![0u32;width*height];
    let mut display=crate::DisplayDevice{buffer:pixels.as_mut_ptr(),width,height,stride:width,format:0,
        render_clip:None,fast_motion_frame:false,submissions:0,template_typography:[0;3],recording_surface:false};
    let title=crate::ui::geometry::Rect{x:0,y:0,width:width as u32,height:height as u32};
    display.editor_window_substrate(title,1);
    display.application_title(title,app as usize,crate::ui::app_design::title(app as usize,TITLES[app as usize]),1);
    for (index, button) in crate::ui::app_launcher::window_controls::bounds(title,title.height,1).into_iter().enumerate() {
        display.window_control(button.x as usize,button.y as usize,button.width as usize,index,false);
    }
    // The client canvas begins below this strip. Clip the full window frame to its title.
    display.precision_window_frame(crate::ui::geometry::Rect { height: 680, ..title }, true, 1);
    pixels.into_iter().flat_map(|p|[p as u8,(p>>8)as u8,(p>>16)as u8,255]).collect()
}

// ------------------------=
// FUNC: render_browser_page
// DESC: Paints the editable start-page content with the runtime's font atlas and artwork.
// ------------------=
fn render_browser_page(width:usize,height:usize,screen:u8)->Vec<u8> {
    let mut pixels=vec![0u32;width*height];
    let mut display=crate::DisplayDevice{buffer:pixels.as_mut_ptr(),width,height,stride:width,format:0,
        render_clip:None,fast_motion_frame:false,submissions:0,template_typography:[0;3],recording_surface:false};
    let area=infinity_browser_core::Viewport{x:0,y:0,width:width as u32,height:height as u32};
    if screen==2 {
        if let Some(layout)=crate::ui::browser_start::chrome_layout(width as u32,height as u32,1) {
            let [r,g,b]=infinity_browser_core::tab_style::toolbar_color(display.active_primary_rgb());
            display.fill_rect(0,0,width,height,r,g,b);
            let title=crate::ui::geometry::Rect{x:0,y:0,width:width as u32,height:layout.title.height};
            display.editor_window_substrate(title,1);
            display.application_title(title,5,crate::ui::app_design::title(5,b"Infinity Browser"),1);
            for (index,area) in [layout.minimize,layout.maximize,layout.close].into_iter().enumerate() {
                display.window_control(area.x as usize,area.y as usize,area.width as usize,index,false);
            }
            display.browser_welcome(layout.content,1,0,0);
            let layout=layout.with_tab_count(1);
            if let Some((tab,close))=layout.tab(0,1) {
                display.browser_named_tab(tab,close,b"Welcome",true,false,false,1);
            }
            display.browser_glyph(layout.new_tab,11,true,1);
            display.browser_glyph(layout.favorite,12,true,1);
            display.browser_label(infinity_browser_core::Viewport{x:layout.favorite.x+36,y:layout.favorite.y+7,
                width:layout.favorites.width.saturating_sub(160),height:20},b"Save a favorite with the star or Ctrl+D",14,false);
            display.browser_navigation(&layout,0,0,1,0,0,true,false,false,false,b"",0);
            display.precision_window_frame(crate::ui::geometry::Rect{x:0,y:0,width:width as u32,height:height as u32},true,1);
        }
    } else if screen==1 {display.browser_preferences(area,1,0,infinity_browser_core::settings::Settings::new(),false,0,0);}
    else {display.browser_welcome(area,1,0,0);}
    pixels.into_iter().flat_map(|p|[p as u8,(p>>8)as u8,(p>>16)as u8,255]).collect()
}

// ------------------------=
// FUNC: render_terminal
// DESC: Uses the installed transcript cell painter, menu and search controls with explicit preview data.
// ------------------=
fn render_terminal(width:usize,height:usize,screen:u8)->Vec<u8> {
    use crate::ui::{geometry::Rect,command_terminal::{State,SearchAction}};
    let toolbar=Rect{x:0,y:84,width:width as u32,height:48};
    let body=Rect{x:16,y:144,width:width.saturating_sub(32)as u32,height:height.saturating_sub(160)as u32};
    let mut state=Box::new(State::new());state.session([1;16],true);
    state.line(b"InfinityOS command session");state.line(b"Type help to browse available commands.");
    state.publish(b"/home/default",b"",0);
    if screen==2{state.search_action(SearchAction::Open);for b in b"help"{state.search_action(SearchAction::Type(*b));}}
    if screen==1{state.menu=crate::ui::command_terminal::Menu::Appearance;}
    let g=state.layout(body,toolbar,1);state.reflow(g.columns(),g.rows());
    let mut pixels=vec![0u32;width*height];
    let mut display=crate::DisplayDevice{buffer:pixels.as_mut_ptr(),width,height,stride:width,format:0,
        render_clip:None,fast_motion_frame:false,submissions:0,template_typography:[0;3],recording_surface:false};
    display.editor_window_substrate(Rect{x:0,y:0,width:width as u32,height:height as u32},1);
    display.application_title(Rect{x:0,y:0,width:width as u32,height:48},2,crate::ui::app_design::title(2,b"Command Window"),1);
    for index in 0..3{display.window_control(width.saturating_sub(106-index*34),11,26,index,false);}
    crate::ui::command_terminal::mutate(|shared| shared.menu = state.menu);
    display.native_application_menu(toolbar,body.height,true,0,1);
    let mut surface=crate::command_terminal_surface::Surface{display:&mut display,body,opacity:255};
    crate::ui::command_terminal_paint::content(&mut surface,&state,g,true);
    display.command_terminal_search(g,&state);
    display.command_terminal_status(g,&state);
    display.command_terminal_preferences(g,&state);
    display.precision_window_frame(Rect{x:0,y:0,width:width as u32,height:height as u32},true,1);
    let mut rgba=Vec::with_capacity(width*height*4);
    for p in pixels{rgba.extend_from_slice(&[p as u8,(p>>8)as u8,(p>>16)as u8,255]);}rgba
}

// ------------------------=
// FUNC: render_tasks
// DESC: Renders live task form painters with explicit design-time catalog values and installed scene bindings.
// ------------------=
fn render_tasks(width:usize,height:usize,screen:u8)->Vec<u8> {
    use crate::ui::{geometry::Rect,task_management::{View,Tab,Mode,Entry,Text},panel_recipe::{Material,Surface}};
    let mut view=View::new();view.available=true;view.can_manage=true;
    view.state.tab=if screen%8<4{Tab::Services}else{Tab::Scheduled};
    view.count=1;view.total=1;
    view.entries[0]=Entry{name:Text::from_bytes(b"Workspace backup"),path:Text::from_bytes(b"/home/default/scripts/backup.py"),enabled:true,can_output:true,..Entry::empty()};
    let mode=match screen%4{1=>Mode::Create,2=>Mode::Edit,3=>Mode::Delete,_=>Mode::Browse};
    if mode!=Mode::Browse{view.state.begin(mode,view.selected());}
    let bounds=Rect{x:0,y:0,width:width as u32,height:height as u32};
    let toolbar=Rect{x:0,y:84,width:width as u32,height:48};
    let content=Rect{x:16,y:144,width:width.saturating_sub(32)as u32,height:height.saturating_sub(160)as u32};
    let mut pixels=vec![0u32;width*height];
    let mut display=crate::DisplayDevice{buffer:pixels.as_mut_ptr(),width,height,stride:width,format:0,render_clip:None,fast_motion_frame:false,submissions:0,template_typography:[0;3],recording_surface:false};
    display.editor_window_substrate(bounds,1);
    display.application_title(Rect{x:0,y:0,width:width as u32,height:48},3,crate::ui::app_design::title(3,b"Task Manager"),1);
    for index in 0..3{display.window_control(width.saturating_sub(106-index*34),11,26,index,false);}
    crate::ui::task_management::publish(view);
    display.native_application_menu(toolbar,content.height,false,0,1);
    display.render_task_management_toolbar(content,toolbar,1,&view,false);
    display.render_task_automation(content,toolbar,1,&view);
    display.precision_window_frame(bounds,true,1);
    let mut rgba=Vec::with_capacity(width*height*4);
    for p in pixels{rgba.extend_from_slice(&[p as u8,(p>>8)as u8,(p>>16)as u8,255]);}rgba
}

// ------------------------=
// FUNC: verify_task_bindings
// DESC: Exercises saved task control relocation through production painting and hit testing.
// ------------------=
fn verify_task_bindings() -> Result<(), String> {
    use crate::ui::{geometry::{Rect,Point},task_management::{self as model,View,Tab,Mode,Target}};
    crate::task_management_native_render_tests::verify();
    // Compare title glyph coverage independently from the stretchable window material.
    let mut titles=Vec::new();
    for width in [900usize,1280] {
        let mut pixels=vec![0u32;width*48];
        let mut display=crate::DisplayDevice{buffer:pixels.as_mut_ptr(),width,height:48,stride:width,format:0,
            render_clip:None,fast_motion_frame:false,submissions:0,template_typography:[0;3],recording_surface:false};
        display.app_window_title(Rect{x:54,y:0,width:width.saturating_sub(170) as u32,height:48},b"Task Manager",(242,246,252),1);
        let mut glyphs=Vec::new();
        for y in 0..48 {glyphs.extend_from_slice(&pixels[y*width+54..y*width+260]);}
        titles.push(glyphs);
    }
    if titles[0]!=titles[1] || !titles[0].iter().any(|pixel|*pixel!=0) {
        return Err("Task title glyph coverage changed during resize".into());
    }
    let content=Rect{x:16,y:144,width:1248,height:640};
    let toolbar=Rect{x:0,y:84,width:1280,height:48};
    let mut view=View::new();view.available=true;view.can_manage=true;view.state.tab=Tab::Services;view.state.begin(Mode::Create,None);
    let original=model::layout(content,toolbar,&view,1);
    let before=original.controls[..original.count].iter().find(|c|c.target==Target::Save).unwrap().bounds;
    let pixels=render_tasks(1280,800,1);
    let mut data=include_bytes!("../assets/ui-design-kit/default/app-screens.bin").to_vec();
    let key=b"tasks.services-create.detail.save";
    let record=data[8..].chunks_exact_mut(128).find(|r|r[0]as usize==key.len()&&&r[16..16+key.len()]==key).ok_or("Missing task save binding")?;
    let old=u16::from_le_bytes([record[8],record[9]]);
    record[8..10].copy_from_slice(&old.saturating_sub(8).to_le_bytes());
    let trigger_key=b"tasks.services-create.detail.trigger";
    let trigger_record=data[8..].chunks_exact_mut(128).find(|r|r[0]as usize==trigger_key.len()&&&r[16..16+trigger_key.len()]==trigger_key).ok_or("Missing trigger binding")?;
    trigger_record[6..8].copy_from_slice(&24u16.to_le_bytes());
    trigger_record[10..12].copy_from_slice(&200u16.to_le_bytes());
    let heading_key=b"tasks.services-browse.detail.heading";
    let heading_record=data[8..].chunks_exact_mut(128).find(|r|r[0]as usize==heading_key.len()&&&r[16..16+heading_key.len()]==heading_key).ok_or("Missing heading binding")?;
    let browse_before=render_tasks(1280,800,0);
    heading_record[8..10].copy_from_slice(&12u16.to_le_bytes());
    let delete_before=render_tasks(1280,800,3);
    let delete_key=b"tasks.services-delete.detail.delete-notice";
    let delete_record=data[8..].chunks_exact_mut(128).find(|r|r[0]as usize==delete_key.len()&&&r[16..16+delete_key.len()]==delete_key).ok_or("Missing deletion notice binding")?;
    delete_record[8..10].copy_from_slice(&108u16.to_le_bytes());
    let menu_key=b"tasks.services-create.menu.performance";
    let menu_record=data[8..].chunks_exact_mut(128).find(|r|r[0]as usize==menu_key.len()&&&r[16..16+menu_key.len()]==menu_key).ok_or("Missing menu binding")?;
    menu_record[6..8].copy_from_slice(&240u16.to_le_bytes());
    ASSETS.set(PreviewAssets{values:Vec::new(),precision:None,background:Vec::new(),template:data}).map_err(|_|"Preview already initialized")?;
    for (width,height,scale) in [(1248,682,1),(1888,962,1),(2496,1364,2),(1248,682,1)] {
        let c=Rect{width,height,..content};let t=Rect{width:width+32,..toolbar};
        let layout=model::layout(c,t,&view,scale);
        let moved=layout.controls[..layout.count].iter().find(|c|c.target==Target::Save).unwrap().bounds;
        assert_eq!(moved.height,before.height*scale as u32);
        assert_eq!(layout.hit(Point{x:moved.x+2,y:moved.y+2}),Some(Target::Save));
        assert!(layout.detail.contains(Point{x:moved.x,y:moved.y}));
        if width==1248 {assert_eq!(moved.y,before.y-8);assert_ne!(layout.hit(Point{x:before.x+2,y:before.bottom()-2}),Some(Target::Save));}
    }
    let browse_after=render_tasks(1280,800,0);
    let mut changed=0;
    for y in 0..800 {for x in 0..1280 {
        let p=(y*1280+x)*4;
        if browse_before[p..p+4]!=browse_after[p..p+4] {
            changed+=1;
            assert!((246..1238).contains(&x)&&(168..204).contains(&y));
        }
    }}
    assert!(changed>0);
    let delete_after=render_tasks(1280,800,3);
    let mut deletion_changed=0;
    for y in 0..800 {for x in 0..1280 {
        let p=(y*1280+x)*4;
        if delete_before[p..p+4]!=delete_after[p..p+4] {
            deletion_changed+=1;
            assert!((246..1238).contains(&x)&&(260..292).contains(&y));
        }
    }}
    assert!(deletion_changed>0);
    view.state.choice=1;
    for (width,height,scale) in [(1248,682,1),(1888,962,1),(2496,1364,2)] {
        let c=Rect{width,height,..content};
        let l=model::layout(c,toolbar,&view,scale);
        let trigger=l.controls[..l.count].iter().find(|c|c.target==Target::Trigger).unwrap().bounds;
        for option in l.controls[..l.count].iter().filter(|c|matches!(c.target,Target::TriggerOption(_))) {
            assert_eq!(option.bounds.x,trigger.x);
            assert_eq!(option.bounds.width,trigger.width);
            assert!(c.contains(Point{x:option.bounds.x,y:option.bounds.y}));
            assert!(c.contains(Point{x:option.bounds.right()-1,y:option.bounds.bottom()-1}));
            assert_eq!(l.hit(Point{x:option.bounds.x+1,y:option.bounds.y+1}),Some(option.target));
        }
    }
    model::publish(view);
    for (width,scale) in [(1280,1),(1920,1),(2560,2),(1280,1)] {
        let toolbar=Rect{x:0,y:84*scale as i32,width,height:48*scale as u32};
        let menus=model::header_menus(toolbar,646*scale as u32,scale);
        assert_eq!(menus[2].x,240*scale as i32);
        assert_eq!(menus[2].y,48*scale as i32);
        assert_eq!(menus[2].height,36*scale as u32);
        assert!(menus[2].contains(Point{x:menus[2].x+1,y:menus[2].y+1}));
        assert!(!menus[2].contains(Point{x:73*scale as i32,y:49*scale as i32}));
    }
    let changed_menu=render_tasks(1280,800,1);
    assert_ne!(&pixels[48*1280*4..84*1280*4],&changed_menu[48*1280*4..84*1280*4]);
    assert_ne!(pixels,changed_menu);
    Ok(())
}

// ------------------------=
// FUNC: verify_terminal_preferences
// DESC: Verifies authored preference geometry drives both production paint and pointer hit regions.
// ------------------=
fn verify_terminal_preferences()->Result<(),String> {
    use crate::ui::{command_terminal::{State,Menu},geometry::{Rect,Point}};
    let before=render_terminal(1280,800,1);
    let mut data=include_bytes!("../assets/ui-design-kit/default/app-screens.bin").to_vec();
    for (key,x) in [(b"terminal.preferences.panel".as_slice(),400u16),(b"terminal.preferences.row0",20u16)] {
        let record=data[8..].chunks_exact_mut(128).find(|r|r[0]as usize==key.len()&&&r[16..16+key.len()]==key).ok_or("Missing preference binding")?;
        record[6..8].copy_from_slice(&x.to_le_bytes());
        if key.ends_with(b"row0"){record[10..12].copy_from_slice(&210u16.to_le_bytes());}
    }
    ASSETS.set(PreviewAssets{values:Vec::new(),precision:None,background:Vec::new(),template:data}).map_err(|_|"Preview already initialized")?;
    let mut state=Box::new(State::new());state.menu=Menu::Appearance;
    for (width,height,scale) in [(1280,800,1),(1920,1080,1),(2560,1600,2),(1280,800,1)] {
        let toolbar=Rect{x:0,y:84*scale as i32,width,height:48*scale as u32};
        let body=Rect{x:16*scale as i32,y:144*scale as i32,width:width-32*scale as u32,height:height-160*scale as u32};
        let layout=state.layout(body,toolbar,scale);let panel=layout.menu_rect(&state).0;
        assert_eq!(panel.x,400*scale as i32);
        for index in 0..8 {
            let row=layout.preference_row(&state,index);
            assert_eq!(row.height,30*scale as u32);
            assert_eq!(layout.preference_hit(&state,Point{x:row.x+1,y:row.y+1}),Some(index));
        }
        assert_eq!(layout.preference_row(&state,0).x,420*scale as i32);
        assert_eq!(layout.preference_hit(&state,Point{x:73*scale as i32,y:85*scale as i32}),None);
    }
    let after=render_terminal(1280,800,1);let mut count=0;
    for y in 0..800 {for x in 0..1280 {let p=(y*1280+x)*4;
        if before[p..p+4]!=after[p..p+4]{assert!((80..330).contains(&y));count+=1;}
    }}assert!(count>0);Ok(())
}

// ------------------------=
// FUNC: verify_terminal_bindings
// DESC: Checks Studio menu and search edits move production pixels and hit targets at restored and scaled sizes.
// ------------------=
fn verify_terminal_bindings()->Result<(),String> {
    use crate::ui::{command_terminal::{State,Layout},geometry::{Rect,Point}};
    let before=render_terminal(1280,800,2);
    let mut data=include_bytes!("../assets/ui-design-kit/default/app-screens.bin").to_vec();
    for (key,x) in [(b"terminal.workspace.menu.file".as_slice(),340u16),(b"terminal.workspace.search.field",24u16),(b"terminal.workspace.menu.help",1184u16)] {
        let record=data[8..].chunks_exact_mut(128).find(|r|r[0]as usize==key.len()&&&r[16..16+key.len()]==key).ok_or("Missing terminal binding")?;
        record[6..8].copy_from_slice(&x.to_le_bytes());
        if key.ends_with(b"field"){record[10..12].copy_from_slice(&1128u16.to_le_bytes());}
    }
    ASSETS.set(PreviewAssets{values:Vec::new(),precision:None,background:Vec::new(),template:data}).map_err(|_|"Preview already initialized")?;
    let state=Box::new(State::new());
    for (width,height,scale) in [(1280,800,1),(1920,1080,1),(2560,1600,2),(1280,800,1)] {
        let toolbar=Rect{x:0,y:84*scale as i32,width,height:48*scale as u32};
        let body=Rect{x:16*scale as i32,y:144*scale as i32,width:width-32*scale as u32,height:height-160*scale as u32};
        let layout=state.layout(body,toolbar,scale);
        let menu=Layout::header_menus(toolbar,scale)[0];
        assert_eq!(menu.x,340*scale as i32);assert_eq!(menu.height,36*scale as u32);
        let help=Layout::help_menu(toolbar,scale);
        assert_eq!(help.right(),toolbar.right()-32*scale as i32);assert_eq!(help.height,36*scale as u32);
        assert!(help.contains(Point{x:help.x+1,y:help.y+1}));
        assert_eq!(layout.field.x,24*scale as i32);assert_eq!(layout.field.height,32*scale as u32);
        assert!(layout.field.contains(Point{x:layout.field.x+1,y:layout.field.y+1}));
        assert!(!layout.field.contains(Point{x:17*scale as i32,y:layout.field.y+1}));
        assert!(layout.field.right()<=layout.previous.x);
        assert!(layout.previous.right()<=layout.next.x);assert!(layout.next.right()<=layout.close.x);
        assert_eq!(Layout::default_header_menus(toolbar,scale)[0].x,16*scale as i32);
    }
    let after=render_terminal(1280,800,2);let mut count=0;
    for y in 0..800 {for x in 0..1280 {let p=(y*1280+x)*4;
        if before[p..p+4]!=after[p..p+4]{assert!((48..132).contains(&y));count+=1;}
    }}assert!(count>0);Ok(())
}

// ------------------------=
// FUNC: verify_editor_bindings
// DESC: Exercises production editor hit rectangles after Studio relocation, resize and restoration.
// ------------------=
fn verify_editor_bindings() -> Result<(), String> {
    use crate::ui::{editor_chrome::{Layout, Menu}, editor_tools::Field, geometry::{Rect, Point}};
    let mut data = include_bytes!("../assets/ui-design-kit/default/app-screens.bin").to_vec();
    let key = b"editor.workspace.menu.file";
    let record = data[8..].chunks_exact_mut(128).find(|r| r[0] as usize == key.len() && &r[16..16+key.len()] == key)
        .ok_or("Missing editor binding")?;
    record[6..8].copy_from_slice(&320u16.to_le_bytes());
    let terminal_key = b"editor.workspace.terminal.toggle";
    let terminal_record = data[8..].chunks_exact_mut(128).find(|r|
        r[0] as usize == terminal_key.len() && &r[16..16+terminal_key.len()] == terminal_key)
        .ok_or("Missing terminal binding")?;
    terminal_record[6..8].copy_from_slice(&16u16.to_le_bytes());
    let dialog_key = b"editor.unsaved.sheet.cancel";
    let dialog_record = data[8..].chunks_exact_mut(128).find(|r|
        r[0] as usize == dialog_key.len() && &r[16..16+dialog_key.len()] == dialog_key)
        .ok_or("Missing unsaved dialog binding")?;
    dialog_record[8..10].copy_from_slice(&138u16.to_le_bytes());
    ASSETS.set(PreviewAssets { values: Vec::new(), precision: None, background: Vec::new(), template: data })
        .map_err(|_| "Preview already initialized")?;
    for (width,height,scale) in [(1280,800,1),(1920,1080,1),(2560,1600,2),(1280,800,1)] {
        let window = Rect { x: 20, y: 30, width, height };
        let layout = Layout::new(window,scale,false,Field::None);
        let file = layout.menu_button(Menu::File);
        let s = scale as i32;
        assert_eq!(file.x, layout.menu_bar.x + 320*s);
        assert_eq!(layout.menu_bar.height,36*scale as u32);
        assert!(file.contains(Point { x:file.x+4*s, y:file.y+4*s }));
        assert!(![Menu::Edit, Menu::Selection, Menu::View].iter().any(|m| layout.menu_button(*m).contains(Point { x:file.x+4*s,y:file.y+4*s })));
        assert!(![Menu::File, Menu::Edit, Menu::Selection, Menu::View].iter().any(|m| layout.menu_button(*m).contains(Point { x:layout.menu_bar.x+12*s,y:file.y+4*s })));
        let finding = Layout::new(window,scale,false,Field::Find);
        assert_eq!(finding.body,layout.body);
        assert_eq!(finding.field,layout.search);
        assert!(finding.search.contains(Point { x:finding.field_close.x, y:finding.field_close.y }));
        assert_eq!(layout.search_row.height,48*scale as u32);
        assert_eq!(layout.search_row.y,layout.menu_bar.bottom());
        assert_eq!(layout.document.y,layout.search_row.bottom());
        assert_eq!(layout.search.height,32*scale as u32);
        assert_eq!(layout.assistant.height,32*scale as u32);
        assert!(layout.search.right()<layout.assistant.x);
        assert!(layout.search_row.contains(Point{x:layout.search.x+1,y:layout.search.y+1}));
        assert!(layout.search_row.contains(Point{x:layout.assistant.right()-1,y:layout.assistant.bottom()-1}));
        let tab=layout.document_tab(); let close=layout.tab_close();
        assert_eq!(close.right(),tab.right());
        assert!(tab.contains(Point { x:close.x+1,y:close.y+1 }));
        for count in 1..=crate::ui::text_editor::TAB_LIMIT {
            let mut end=layout.document.x;
            for index in 0..count {
                let tab=layout.tab_at(index,count);
                assert!(tab.x>=end && tab.width>0);
                assert!(tab.contains(Point{x:layout.close_at(tab).x,y:layout.close_at(tab).y}));
                end=tab.right();
            }
            let add=layout.tab_add(count);
            assert!(add.x>=end && add.right()<=layout.document.right());
        }
        let save=layout.toolbar_action(2);
        assert_eq!(save.right(),layout.menu_bar.right()-78*s);
        let help=layout.menu_button(Menu::Help);
        assert_eq!(help.right(),layout.menu_bar.right()-8*s);
        assert!(save.right() <= help.x);
        assert_eq!(Menu::Help.count(),3);
        assert!(Menu::Help.entry(0).is_some());
        assert!(layout.menu_bar.contains(Point { x:save.x+1,y:save.y+1 }));
        let dialog = crate::ui::editor_chrome::unsaved_dialog_geometry(window,scale);
        assert_eq!(dialog.cancel.y,dialog.sheet.y+138*s);
        assert_eq!(dialog.cancel.height,40*scale as u32);
        assert!(dialog.cancel.contains(Point{x:dialog.cancel.x+4*s,y:dialog.cancel.y+4*s}));
        assert!(!dialog.cancel.contains(Point{x:dialog.cancel.x+4*s,y:dialog.cancel.y+59*s}));
        assert!(!dialog.discard.contains(Point{x:dialog.cancel.x+4*s,y:dialog.cancel.y+4*s}));
        for open in [false, true] {
            let terminal = crate::ui::editor_chrome::terminal::Layout::new(
                Rect { x:window.x+1, y:window.y+122, width:width-2, height:height-154 },
                scale, crate::ui::editor_chrome::terminal::Preferences { open, height:224 }, 0, 0);
            assert_eq!(terminal.toggle.x,terminal.header.x+16*s);
            assert!(terminal.toggle.contains(Point { x:terminal.toggle.x+2,y:terminal.toggle.y+2 }));
        }
    }
    Ok(())
}

// ------------------------=
// FUNC: read_bounded
// DESC: Reads only repository-local bounded inputs so malformed previews cannot allocate arbitrary files or leave the project tree.
// ------------------=
fn read_bounded(path:&Path,root:&Path,limit:u64)->Result<Vec<u8>,String> {
    let resolved=path.canonicalize().map_err(|error|format!("Cannot resolve {}: {error}",path.display()))?;
    if !resolved.starts_with(root) {return Err("Preview inputs must remain within the project".into());}
    if std::fs::metadata(&resolved).map_err(|error|error.to_string())?.len()>limit {
        return Err("Preview input exceeds its bounded native size".into());
    }
    std::fs::read(resolved).map_err(|error|error.to_string())
}

// ------------------------=
// FUNC: run
// DESC: Validates a bounded draft request, invokes native scene painting and atomically publishes an RGBA framebuffer.
// ------------------=
pub(crate) fn run()->Result<(),String> {
    let args:Vec<String>=std::env::args().skip(1).collect();
    if args == ["--verify-task-bindings"] { return verify_task_bindings(); }
    if args == ["--verify-terminal-preferences"] { return verify_terminal_preferences(); }
    if args == ["--verify-terminal-bindings"] { return verify_terminal_bindings(); }
    if args == ["--verify-editor-bindings"] { return verify_editor_bindings(); }
    let mut template=None;let mut output=None;let mut background=None;
    let mut kind=0u8;let mut screen=1u8;let mut width=1280usize;let mut height=800usize;
    let mut focus=2usize;let mut pressed=false;let mut phase=None;let mut assets=Vec::new();
    let mut state=crate::configuration_wizard_render::DraftServiceState::default();
    let root=std::env::current_dir().map_err(|error|error.to_string())?.canonicalize().map_err(|error|error.to_string())?;
    if !root.join("build-kit.toml").is_file() {return Err("Run native Studio preview from its InfinityOS project root".into());}
    let mut index=0;
    while index<args.len() {
        let option=&args[index];index+=1;
        if option=="--studio-native-render" {continue;}
        if option=="--pressed" {pressed=true;continue;}
        if option=="--simulate-services" {state.simulated=true;continue;}
        if option=="--confirmation" {state.confirmation=true;continue;}
        if option=="--login-reduced-motion" {state.login_reduced=true;continue;}
        if option=="--face-reduced-motion" {state.face_reduced=true;continue;}
        let value=args.get(index).ok_or_else(||format!("Missing value for {option}"))?;index+=1;
        match option.as_str() {
            "--template"=>template=Some(PathBuf::from(value)),
            "--output"=>output=Some(PathBuf::from(value)),
            "--background"=>background=Some(PathBuf::from(value)),
            "--kind"=>kind=match value.as_str(){"installer"=>0,"configuration"=>1,"settings"=>2,"boot"=>3,"login"=>4,"desktop"=>5,"editor"=>6,"tasks"=>7,"terminal"=>8,"browser"=>9,"files"=>10,"world"=>11,"holographic"=>12,"app-title"=>13,_=>return Err("Unknown preview collection".into())},
            "--screen"=>screen=value.parse().map_err(|_|"Invalid preview screen")?,
            "--width"=>width=value.parse().map_err(|_|"Invalid preview width")?,
            "--height"=>height=value.parse().map_err(|_|"Invalid preview height")?,
            "--focus"=>focus=value.parse().map_err(|_|"Invalid preview focus")?,
            "--progress"=>state.percent=value.parse().map_err(|_|"Invalid preview progress")?,
            "--time-zone"=>state.zone=value.parse().map_err(|_|"Invalid preview time zone")?,
            "--date-focus"=>state.date_focus=value.parse().map_err(|_|"Invalid preview date focus")?,
            "--date-part"=>state.date_part=value.parse().map_err(|_|"Invalid preview date part")?,
            "--expanded-row"=>state.expanded=Some(value.parse().map_err(|_|"Invalid preview expanded row")?),
            "--scroll"=>state.scroll=value.parse().map_err(|_|"Invalid preview scroll")?,
            "--control-focus"=>state.control=value.parse().map_err(|_|"Invalid preview control")?,
            "--phase-ms"=>phase=Some(value.parse::<u64>().map_err(|_|"Invalid animation phase")?.min(60000)),
            "--wave-time-ms"=>state.wave_time=value.parse().map_err(|_|"Invalid wave time")?,
            "--wave-level"=>state.wave_level=value.parse().map_err(|_|"Invalid wave level")?,
            "--login-voice-stage"=>state.login_voice_stage=value.parse().map_err(|_|"Invalid login feedback stage")?,
            "--login-voice-level"=>state.login_voice_level=value.parse().map_err(|_|"Invalid login microphone level")?,
            "--login-voice-time-ms"=>state.login_voice_time=value.parse().map_err(|_|"Invalid login feedback time")?,
            "--face-stage"=>state.face_stage=value.parse().map_err(|_|"Invalid face preview stage")?,
            "--face-time-ms"=>state.face_time=value.parse().map_err(|_|"Invalid face preview time")?,
            "--atlas"|"--styles"|"--glyphs"|"--tokens"=>{
                let name=match option.as_str(){"--atlas"=>"eclipse-precision-v1.rgba","--styles"=>"uikit-styles.bin","--tokens"=>"uikit-tokens.bin",_=>"eclipse-access-glyphs-v1.rgba"};
                assets.push((name.to_owned(),PathBuf::from(value)));
            },
            "--asset"=>{
                let (name,path)=value.split_once('=').ok_or("Asset override requires name=path")?;
                assets.push((name.to_owned(),PathBuf::from(path)));
            },
            _=>return Err(format!("Unknown native preview option {option}")),
        }
    }
    if width==0 || height==0 || width>3840 || height>2160 || focus>if kind==5 && screen==4 {16}else{2} {return Err("Preview viewport or focus exceeds native bounds".into());}
    if state.percent>100 || state.zone>11 || !(2..=4).contains(&state.date_focus) || state.date_part>4
        || state.expanded.is_some_and(|index|index>127) || state.scroll>10000 || state.control>255 || state.wave_level>1000
        || state.login_voice_stage>7 || state.login_voice_level>32767 || state.face_stage>4 {
        return Err("Simulated service state exceeds native bounds".into());
    }
    let bytes=read_bounded(&template.ok_or("Missing template path")?,&root,512*1024*1024)?;
    let mut values:Vec<(Vec<u8>,Vec<u8>)>=Vec::new();let mut precision=None;
    if assets.len()>256 {return Err("Too many pending preview assets".into());}
    for (name,path) in assets {
        if name.is_empty() || name.len()>512 {return Err("Invalid preview asset identifier".into());}
        let data=read_bounded(&path,&root,128*1024*1024)?;
        let base=basename(name.as_bytes());
        if base==b"eclipse-precision-v1.rgba" {
            if data.len()!=2*14*256*256*4 {return Err("Invalid Precision atlas dimensions".into());}
            precision=Some(values.len());
        }else if base==b"eclipse-access-glyphs-v1.rgba" {
            if data.len()!=16*64*64*4 {return Err("Invalid native glyph atlas dimensions".into());}
        }else if base==b"ai-window-tab-v1.rgba" {
            if data.len()!=112*416*4 {return Err("Invalid assistant artwork dimensions".into());}
        }else if base==b"window-controls-v1.rgba" {
            if data.len()!=3*96*96*4 {return Err("Invalid window control artwork dimensions".into());}
        }else if base==b"window-control-styles-v1.rgba" {
            if data.len()!=crate::ui::app_launcher::window_controls::STYLE_ATLAS_BYTES {return Err("Invalid window control style atlas dimensions".into());}
        }else if base==b"app-design.bin" {
            if data.len()!=1536 || data.chunks_exact(128).any(|r|r[0]>96 || r[6]>1) {return Err("Invalid application title projection".into());}
        }else if base==b"uikit-styles.bin" {
            if crate::ui::panel_recipe::decode_styles(&data).is_none() {return Err("Invalid native style payload".into());}
        }else if base==b"uikit-tokens.bin" {
            if crate::ui::skin::kit_tokens::decode(&data).is_none() {return Err("Invalid native token payload".into());}
        }else if crate::ui::bitmap::RuntimeBitmap::parse(&data).is_none() {
            return Err(format!("Native image override is not a supported BMP: {name}"));
        }
        if values.iter().any(|(key,_)|*key==name.as_bytes()) {return Err("Duplicate preview asset identifier".into());}
        values.push((name.into_bytes(),data));
    }
    let background=background.unwrap_or_else(||root.join(match kind {
        1=>"assets/ui-design-kit/default/eclipse-access-wallpaper-v1.bmp",
        2=>"assets/desktop/infinity-shell-wallpaper-v3.bmp",
        _=>"assets/boot/infinity-installer-background-v2.bmp",
    }));
    let background_data=read_bounded(&background,&root,128*1024*1024)?;
    if crate::ui::bitmap::RuntimeBitmap::parse(&background_data).is_none() {return Err("Invalid native preview background".into());}
    ASSETS.set(PreviewAssets{values,precision,background:background_data.clone(),template:bytes.clone()}).map_err(|_|"Preview process already initialized")?;
    if kind==5 && screen==4 && focus<16 {
        if let Some(r)=crate::ui::desktop_template::dock_item_bounds(focus,width,height) {
            crate::ui::desktop_polish::publish(width,height,(r.x+r.width as i32/2)*1000/width as i32,(r.y+r.height as i32/2)*1000/height as i32);
            crate::ui::desktop_polish::advance_dock(0,state.login_reduced);
            for now in (16..=phase.unwrap_or(640)).step_by(16) {crate::ui::desktop_polish::advance_dock(now,state.login_reduced);}
        }
    }
    let rgba=if kind==13 {if screen>=12 || height!=48{return Err("Invalid application header".into())}render_application_title(width,height,screen)} else if kind==12 && screen==1 {render_carousel(width,height)} else if kind==12 {render_world_card(width,height,None)} else if kind==11 {if screen>3{return Err("Invalid world".into())} render_world_card(width,height,Some(screen as usize)) } else if kind==10 { render_file_preview(width,height,screen==1) } else if kind==6 { render_editor(width,height,screen) } else if kind==7 { render_tasks(width,height,screen) } else if kind==9 { render_browser_page(width,height,screen) } else if kind==8 { render_terminal(width,height,screen) } else { crate::configuration_wizard_render::render_draft(&bytes,kind,screen,width,height,&background_data,focus,pressed,phase,state)? };
    let output=output.ok_or("Missing output path")?;
    let parent=output.parent().ok_or("Output requires a parent directory")?.canonicalize().map_err(|error|error.to_string())?;
    if !(parent.starts_with(root.join("build")) || parent.starts_with(root.join("builds"))) || output.extension().and_then(|value|value.to_str())!=Some("rgba") {
        return Err("Native preview output must be a repository build RGBA artifact".into());
    }
    let name=output.file_name().ok_or("Missing output filename")?;
    let output=parent.join(name);
    let pending=output.with_extension("rgba.partial");
    std::fs::write(&pending,rgba).map_err(|error|error.to_string())?;
    std::fs::rename(pending,&output).map_err(|error|error.to_string())?;
    let geometry=if kind>=6 { "[]".to_owned() } else { crate::configuration_wizard_render::draft_geometry(&bytes,kind,screen,width,height,state)? };
    std::fs::write(output.with_extension("geometry.json"),geometry).map_err(|error|error.to_string())?;
    Ok(())
}
