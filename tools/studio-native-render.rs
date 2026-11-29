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
    (bytes.len()>=8 && &bytes[..4]==b"ISC1").then_some(bytes)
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
    editor_tools::publish(editor_tools::Presentation::new());
    let mut pixels=vec![0u32;width*height];
    let mut display=crate::DisplayDevice{buffer:pixels.as_mut_ptr(),width,height,stride:width,format:0,
        render_clip:None,fast_motion_frame:false,submissions:0,template_typography:[0;3],recording_surface:false};
    display.editor_window(window,b"",0,true,false,1);
    if screen == 1 {
        display.desktop_editor_unsaved_dialog(window.window,b"Untitled",2,1);
    }
    let mut rgba=Vec::with_capacity(width*height*4);
    for p in pixels {rgba.extend_from_slice(&[p as u8,(p>>8)as u8,(p>>16)as u8,255]);}
    rgba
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
    let terminal_key = b"editor.workspace.terminal.run";
    let terminal_record = data[8..].chunks_exact_mut(128).find(|r|
        r[0] as usize == terminal_key.len() && &r[16..16+terminal_key.len()] == terminal_key)
        .ok_or("Missing terminal binding")?;
    terminal_record[6..8].copy_from_slice(&1034u16.to_le_bytes());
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
        let tab=layout.document_tab(); let close=layout.tab_close();
        assert_eq!(close.right(),tab.right());
        assert!(tab.contains(Point { x:close.x+1,y:close.y+1 }));
        let save=layout.toolbar_action(2);
        assert_eq!(save.right(),layout.menu_bar.right()-6*s);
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
            assert_eq!(terminal.run.right(),terminal.header.right()-176*s);
            assert_eq!(terminal.run.height,26*scale as u32);
            assert!(terminal.run.contains(Point { x:terminal.run.x+2,y:terminal.run.y+2 }));
            assert!(!terminal.stop.contains(Point { x:terminal.run.x+2,y:terminal.run.y+2 }));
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
        let value=args.get(index).ok_or_else(||format!("Missing value for {option}"))?;index+=1;
        match option.as_str() {
            "--template"=>template=Some(PathBuf::from(value)),
            "--output"=>output=Some(PathBuf::from(value)),
            "--background"=>background=Some(PathBuf::from(value)),
            "--kind"=>kind=match value.as_str(){"installer"=>0,"configuration"=>1,"settings"=>2,"boot"=>3,"login"=>4,"desktop"=>5,"editor"=>6,_=>return Err("Unknown preview collection".into())},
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
    if width==0 || height==0 || width>3840 || height>2160 || focus>2 {return Err("Preview viewport or focus exceeds native bounds".into());}
    if state.percent>100 || state.zone>11 || !(2..=4).contains(&state.date_focus) || state.date_part>4
        || state.expanded.is_some_and(|index|index>127) || state.scroll>10000 || state.control>255 || state.wave_level>1000 {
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
    let rgba=if kind==6 { render_editor(width,height,screen) } else { crate::configuration_wizard_render::render_draft(&bytes,kind,screen,width,height,&background_data,focus,pressed,phase,state)? };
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
    let geometry=if kind==6 { "[]".to_owned() } else { crate::configuration_wizard_render::draft_geometry(&bytes,kind,screen,width,height,state)? };
    std::fs::write(output.with_extension("geometry.json"),geometry).map_err(|error|error.to_string())?;
    Ok(())
}
