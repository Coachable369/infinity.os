//! Authored desktop geometry shared by Studio, rendering, damage and input.
use super::{geometry::{Point,Rect}, installer_template::{InstallerTemplate,InstallerTemplateElement,InstallerTemplateRole as Role}, installer_layout::scale_template_rect};
pub const BYTES: &[u8] = include_bytes!("../../assets/boot/desktop-screens.iuit");
use core::{cell::UnsafeCell,sync::atomic::{AtomicU8,Ordering}};
struct Validated {state:AtomicU8,value:UnsafeCell<Option<InstallerTemplate<'static>>>}
// Only the initializer writes; acquire readers observe immutable generation data.
unsafe impl Sync for Validated {}
static VALIDATED:Validated=Validated{state:AtomicU8::new(0),value:UnsafeCell::new(None)};
// Scene bindings belong to the same immutable document as VALIDATED.
// Zero is unknown, 1..32 are scene IDs, and 255 is a known absent binding.
static BOUND_SCENES:[AtomicU8;256]=[const { AtomicU8::new(0) };256];

// ------------------------=
// FUNC: template
// DESC: Reads the same bounded desktop document in the guest and isolated Studio preview.
// ------------------=
pub fn template() -> Option<InstallerTemplate<'static>> {
    #[cfg(studio_native_preview)]
    let bytes=crate::studio_native_render::desktop_template_bytes().unwrap_or(BYTES);
    #[cfg(not(studio_native_preview))]
    let bytes=BYTES;
    if VALIDATED.state.load(Ordering::Acquire)==2 {return unsafe{*VALIDATED.value.get()};}
    if VALIDATED.state.compare_exchange(0,1,Ordering::Acquire,Ordering::Relaxed).is_err(){
        // A concurrent initializer is not a missing/invalid desktop document.
        // Publish once; other readers must observe that same parsed generation.
        while VALIDATED.state.load(Ordering::Acquire)!=2 {core::hint::spin_loop();}
        return unsafe{*VALIDATED.value.get()};
    }
    let value=InstallerTemplate::parse_desktop(bytes).ok();
    unsafe{*VALIDATED.value.get()=value;}
    VALIDATED.state.store(2,Ordering::Release);
    value
}

// ------------------------=
// FUNC: menu
// DESC: Resolves the optional authored Infinity menu from the same live/installed template used for desktop paint.
// ------------------=
pub fn menu()->Option<super::installer_template::navigation::Menu<'static>> {template()?.navigation()}

// ------------------------=
// FUNC: element
// DESC: Resolves a stable native role independently of editable labels, identifiers and stacking order.
// ------------------=
pub fn element(scene:u8,role:u8)->Option<InstallerTemplateElement<'static>> {
    let t=template()?;
    t.elements(scene)?.find(|e|e.role==role)
}

// ------------------------=
// FUNC: dock_scene
// DESC: Locates the native-bound dock without reserving IDs already used by user-authored menu screens.
// ------------------=
pub fn dock_scene() -> Option<u8> {
    bound_scene(Role::DesktopDock as u8)
}

// ------------------------=
// FUNC: bound_scene
// DESC: Finds an authored native surface by binding rather than a mutable scene index or title.
// ------------------=
pub fn bound_scene(role:u8) -> Option<u8> {
    let entry=&BOUND_SCENES[usize::from(role)];
    match entry.load(Ordering::Relaxed) {0=>{},255=>return None,id=>return Some(id)}
    let t = template()?;
    let found=(4..=32).find(|&scene| t.elements(scene).is_some_and(|mut layers|layers.any(|e|e.role==role)));
    entry.store(found.unwrap_or(255),Ordering::Relaxed);
    found
}

// ------------------------=
// FUNC: dock_hit
// DESC: Resolves visible dock bindings in authored stacking order, sharing image bounds with native painting.
// ------------------=
pub fn dock_hit(point: Point, width: usize, height: usize) -> Option<usize> {
    let (slots,count)=super::app_launcher::shortcuts::current().slots();
    let panel = dock_frame(width, height);
    if !panel.contains(point) { return None; }
    slots[..count].iter().enumerate().find_map(|(index, &slot)|
        dock_icon_rect(slot, index, count, panel).contains(point).then_some(slot))
}

// ------------------------=
// FUNC: dock_frame
// DESC: Expands the authored dock by twenty percent, retaining its center and bottom with bounded room for added apps.
// ------------------=
pub fn dock_frame(width:usize,height:usize)->Rect {
    let scale=if width>=2560 && height>=1440 {2}else{1};
    let base=dock_scene().and_then(|scene|element(scene,72)).map(|e|scale_template_rect(e.frame,width,height));
    let (x,y,w,h)=base.map(|r|(r.left,r.top,r.width,r.height))
        .unwrap_or((width*23/100,height.saturating_sub(82*scale),width*54/100,72*scale));
    let (_,count)=super::app_launcher::shortcuts::current().slots();
    let nw=(w*6/5*count/8).min(width.saturating_sub(24*scale));
    // Keep the reference silhouette on wide screens rather than flattening the glass.
    let nh=(h*6/5).max(w*6/5*11/100).min(height/5);
    Rect{x:(x+w/2).saturating_sub(nw/2).min(width.saturating_sub(nw)) as i32,
        y:(y+h).saturating_sub(nh).min(height.saturating_sub(nh)) as i32,width:nw as u32,height:nh as u32}
}
// ------------------------=
// FUNC: launcher_panel
// DESC: Anchors the launcher above the actual dock with room for hover lift and 100 framebuffer pixels of width on each side.
// ------------------=
pub fn launcher_panel(width:usize,height:usize)->Rect {
    let layout=super::system_layout::SystemLayout::new(width,height);let scale=layout.scale();
    let dock=dock_frame(width,height);let margin=16*scale;
    let w=(dock.width as usize+200).min(width.saturating_sub(2*margin));
    let top=layout.top_bar_height()+margin;
    let bottom=(dock.y.max(0) as usize).saturating_sub(24*scale+dock.height as usize/4).max(top);
    let authored=bound_scene(81).and_then(|scene|element(scene,81)).map(|e|scale_template_rect(e.frame,width,height).height)
        .unwrap_or(height*72/100);
    let h=authored.min(bottom.saturating_sub(top));
    Rect{x:(dock.x.max(0) as usize+dock.width as usize/2).saturating_sub(w/2).min(width.saturating_sub(w+margin)) as i32,
        y:bottom.saturating_sub(h) as i32,width:w as u32,height:h as u32}
}

// ------------------------=
// FUNC: dock_item_bounds
// DESC: Shares compact unanimated icon centers with hit testing, drops and the production painter.
// ------------------=
pub fn dock_item_bounds(slot:usize,width:usize,height:usize)->Option<Rect> {
    let (slots,count)=super::app_launcher::shortcuts::current().slots();
    let index=slots[..count].iter().position(|&s|s==slot)?;
    Some(dock_icon_rect(slot, index, count, dock_frame(width, height)))
}

// ------------------------=
// FUNC: dock_icon_rect
// DESC: Uses one resolved panel for both painting and pointer hit testing.
// ------------------=
fn dock_icon_rect(slot:usize, index:usize, count:usize, panel:Rect)->Rect {
    let cell=panel.width as usize/count;
    let size=(panel.height as usize*46/72).min(cell*72/100).max(1);
    let icon_width=if slot==0 {(size*8/5).min(cell*92/100)}else{size};
    Rect{x:panel.x+(cell*index+(cell-icon_width)/2) as i32,
        y:panel.y+(panel.height as usize-size) as i32/2,width:icon_width as u32,height:size as u32}
}
// ------------------------=
// FUNC: dock_drop
// DESC: Distinguishes replacement on an icon from addition in gaps or the bounded end margins.
// ------------------=
pub fn dock_drop(point:Point,width:usize,height:usize)->Option<Option<usize>> {
    if let Some(slot)=dock_hit(point,width,height) {return (slot!=0 && slot!=7).then_some(Some(slot));}
    let p=dock_frame(width,height);
    Rect{x:p.x-16,y:p.y,width:p.width+32,height:p.height}.contains(point).then_some(None)
}

// ------------------------=
// FUNC: scene_bounds
// DESC: Includes all visible authored layers in damage restoration when a user moves dock items outside their original panel.
// ------------------=
pub fn scene_bounds(scene:u8,width:usize,height:usize)->Rect {
    if Some(scene)==dock_scene() {return dock_frame(width,height);}
    let Some(t)=template() else{return Rect::default();};
    scene_bounds_in(t,scene,width,height)
}

// ------------------------=
// FUNC: scene_bounds_in
// DESC: Computes nonempty authored damage without accidentally including the screen origin in the union.
// ------------------=
pub fn scene_bounds_in(t:InstallerTemplate<'_>,scene:u8,width:usize,height:usize)->Rect {
    (0..t.element_count(scene).unwrap_or(0)).filter_map(|i|t.element_at(scene,i))
        .filter(|e|!e.hidden && e.opacity>0 && e.role!=Role::SceneBackground as u8)
        .map(|e|mapped(e,width,height,None)).reduce(|area,r|area.union(r)).unwrap_or_default()
}

// ------------------------=
// FUNC: dock_hit_in
// DESC: Hit-tests a validated authored dock in either installed runtime or a Studio-produced acceptance fixture.
// ------------------=
pub fn dock_hit_in(t: InstallerTemplate<'_>, scene:u8, point:Point, width:usize, height:usize)->Option<usize> {
    t.elements(scene)?.filter(|e| !e.hidden && e.opacity > 0 && (73..=80).contains(&e.role)
            && mapped(*e, width, height, None).contains(point))
        .max_by_key(|e|(e.z_index,e.id)).map(|e| (e.role - 73) as usize)
}

// ------------------------=
// FUNC: bounds
// DESC: Shares authored geometry between painting and hit targets, excluding hidden and transparent controls.
// ------------------=
pub fn bounds(scene:u8,role:u8,width:usize,height:usize)->Option<Rect> {
    if Some(scene)==dock_scene() {
        if role==72 {return Some(dock_frame(width,height));}
        if (73..=80).contains(&role) {return dock_item_bounds((role-73) as usize,width,height);}
    }
    let e=element(scene,role)?;
    if e.hidden||e.opacity==0{return None;}
    Some(if scene == 2 { overview_layer(e,width,height,None) } else { mapped(e,width,height,None) })
}

// ------------------------=
// FUNC: mapped
// DESC: Translates a widget's authored child positions with its user-dragged panel without changing saved layout.
// ------------------=
pub fn mapped(e:InstallerTemplateElement<'_>,width:usize,height:usize,translation:Option<(i32,i32)>)->Rect {
    let r=scale_template_rect(e.frame,width,height);
    let mut r=Rect{x:r.left as i32,y:r.top as i32,width:r.width as u32,height:r.height as u32};
    if (81..=86).contains(&e.role) {
        if let Some(base)=bound_scene(81).and_then(|scene|element(scene,81)) {
            let from=scale_template_rect(base.frame,width,height);let to=launcher_panel(width,height);
            if from.width>0 && from.height>0 {
                r=Rect{x:to.x+((r.x-from.left as i32) as i64*i64::from(to.width)/from.width as i64) as i32,
                    y:to.y+((r.y-from.top as i32) as i64*i64::from(to.height)/from.height as i64) as i32,
                    width:(u64::from(r.width)*u64::from(to.width)/from.width as u64) as u32,
                    height:if e.role==82 {r.height}else{(u64::from(r.height)*u64::from(to.height)/from.height as u64) as u32}};
            }
        }
    }
    let (dx,dy)=translation.unwrap_or((0,0));
    Rect{x:r.x.saturating_add(dx),y:r.y.saturating_add(dy),..r}
}

// ------------------------=
// FUNC: widget_width
// DESC: Uses the Studio AI panel as the shared width for stock desktop widgets.
// ------------------=
pub fn widget_width(width:usize,height:usize)->u32 {
    bounds(3,2,width,height).map_or((width*28/100) as u32,|r|r.width).min(width as u32)
}

// ------------------------=
// FUNC: overview_chart_height
// DESC: Reserves the first content row for two equal gauges while keeping the desktop usable on smaller displays.
// ------------------=
pub fn overview_chart_height(panel_width:u32,height:usize)->u32 {
    (panel_width * 42 / 100).min(height as u32 / 5)
}

// ------------------------=
// FUNC: overview_layer
// DESC: Inserts the telemetry row between the authored heading and detail rows on the desktop and in Studio.
// ------------------=
pub fn overview_layer(e:InstallerTemplateElement<'_>,width:usize,height:usize,translation:Option<(i32,i32)>)->Rect {
    let mut r=mapped(e,width,height,translation);
    if let Some(panel)=element(2,2) {
        let base=mapped(panel,width,height,translation);
        let shared=widget_width(width,height);
        if e.role!=Role::SceneBackground as u8 && base.width!=0 {
            r.x=base.x+((r.x-base.x) as i64*i64::from(shared)/i64::from(base.width)) as i32;
            r.width=(u64::from(r.width)*u64::from(shared)/u64::from(base.width)) as u32;
        }
        let extra=overview_chart_height(shared,height);
        if e.role==2 { r.height+=extra; }
        else if matches!(e.role,5|60..=64) { r.y+=extra as i32; }
    }
    r
}

// ------------------------=
// FUNC: navigation_hit
// DESC: Dispatches only explicit native roles in topmost visible order; decoration cannot acquire executable authority.
// ------------------=
pub fn navigation_hit(point:Point,width:usize,height:usize)->Option<u8> {
    let t=template()?;
    t.elements(1)?.filter(|e|!e.hidden&&e.opacity>0&&(49..=59).contains(&e.role)&&e.role!=Role::DesktopPrivacy as u8
            &&mapped(*e,width,height,None).contains(point)).max_by_key(|e|(e.z_index,e.id)).map(|e|e.role)
}

// ------------------------=
// FUNC: dock_damage_bounds
// DESC: Covers the real enlarged dock, maximum icon lift and tooltip across every hover keyframe.
// ------------------=
pub fn dock_damage_bounds(width:usize,height:usize,scale:usize)->Rect {
    let panel=dock_frame(width,height);let margin=panel.height+40*scale as u32;
    let top=(panel.y-margin as i32).max(0);
    Rect{x:0,y:top,width:width as u32,height:(panel.bottom().min(height as i32)-top).max(0) as u32}
}
