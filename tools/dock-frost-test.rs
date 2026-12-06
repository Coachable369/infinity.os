use crate::ui::{app_launcher,desktop_template,desktop_polish,installer_layout,geometry};
use app_launcher::shortcuts::State;
// ------------------------=
// FUNC: contract
// DESC: Exercises persistent add/replace/remove, bounded dynamic geometry and time-based dock hover using native APIs.
// ------------------=
pub fn contract(){
    let entry=app_launcher::VisibleEntry::from_builtin(app_launcher::LAUNCHER_APPS[0]);
    let mut state=State::new();assert_eq!(state.slots().1,8);
    assert!(!state.remove(0));assert!(!state.remove(7));assert!(!state.pin(7,entry));
    assert!(state.pin(2,entry));assert_eq!(state.pinned(2).unwrap().action,entry.action);
    assert!(state.remove(2));assert!(!state.visible(2));assert!(state.pinned(2).is_none());
    assert_eq!(state.append(entry),Some(2));assert_eq!(state.append(entry),Some(8));
    let order=core::array::from_fn(|i|i as u8);
    let bytes=state.encode(order);assert_eq!(State::decode(&bytes).unwrap(),(state,order));
    assert!(state.remove(3));let bytes=state.encode(order);assert!(!State::decode(&bytes).unwrap().0.visible(3));
    while state.append(entry).is_some(){}assert_eq!(state.slots().1,16);assert_eq!(state.append(entry),None);
    let mut corrupt=state.encode(order);corrupt[10]^=1;assert!(State::decode(&corrupt).is_none());
    // Preserve IAP3's six saved slots when adopting the expanded layout.
    let original=State::new().encode(order);let old_len=9+5*app_launcher::LAUNCHER_APPS.len()+6*17;
    let mut legacy=original[..old_len].to_vec();legacy[..4].copy_from_slice(b"IAP3");
    let sum=legacy[..old_len-4].iter().fold(2166136261u32,|h,b|(h^u32::from(*b)).wrapping_mul(16777619));
    legacy[old_len-4..].copy_from_slice(&sum.to_le_bytes());
    assert_eq!(State::decode(&legacy).unwrap(),(State::new(),order));
    let mut generated=entry;generated.action=app_launcher::LauncherAction::Generated([42;16]);
    let mut catalog=[None;app_launcher::GENERATED_CAPACITY];catalog[0]=Some(generated);app_launcher::publish_generated(catalog);
    let mut custom=State::new();assert_eq!(custom.append(generated),Some(8));
    let decoded=State::decode(&custom.encode(order)).unwrap().0;
    assert_eq!(decoded.pinned(8).unwrap().action,generated.action);
    app_launcher::publish_generated([None;app_launcher::GENERATED_CAPACITY]);
    app_launcher::shortcuts::publish(State::new());
    let base=desktop_template::element(desktop_template::dock_scene().unwrap(),72).unwrap();
    let raw=installer_layout::scale_template_rect(base.frame,1672,1000);
    let panel=desktop_template::dock_frame(1672,1000);assert_eq!(panel.width as usize,raw.width*6/5);assert_eq!(panel.height as usize,(raw.height*6/5).max(raw.width*6/5*11/100));
    let emblem=desktop_template::dock_item_bounds(0,1672,1000).unwrap();assert!(emblem.width>emblem.height);
    assert_eq!(desktop_template::dock_hit(geometry::Point{x:emblem.x+1,y:emblem.y+emblem.height as i32/2},1672,1000),Some(0));
    let (slots,n)=State::new().slots();
    for &slot in &slots[..n] {
        let r=desktop_template::dock_item_bounds(slot,1672,1000).unwrap();
        assert_eq!(desktop_template::dock_hit(geometry::Point{x:r.x+r.width as i32/2,y:r.y+r.height as i32/2},1672,1000),Some(slot));
    }
    assert_eq!(desktop_template::dock_drop(geometry::Point{x:panel.x-5,y:panel.y+20},1672,1000),Some(None));
    let r=desktop_template::dock_item_bounds(3,1672,1000).unwrap();
    let mut motion=desktop_polish::DockMotion::new();assert!(!motion.advance(Some(3),0,false,&slots[..n]));
    let mut previous=r.width;
    for now in (16..=640).step_by(16) {
        motion.advance(Some(3),now,false,&slots[..n]);let current=motion.rect(3,r);
        assert!(current.width>=previous && current.width-previous<=(r.width+9)/10,"frame={now} base={} previous={previous} current={}",r.width,current.width);previous=current.width;
    }
    let peak=motion.rect(3,r);assert!(peak.width>=r.width*159/100 && peak.y<r.y);
    let neighbor=motion.rect(2,r);assert!(peak.width*100>=neighbor.width*149);
    assert!(!motion.advance(Some(3),656,false,&slots[..n]));
    // Retargeting at the same timestamp preserves exact position, then drains continuously.
    motion.advance(Some(4),656,false,&slots[..n]);assert_eq!(motion.rect(3,r),peak);
    for now in (672..=1296).step_by(16) {motion.advance(Some(4),now,false,&slots[..n]);}
    assert!(motion.rect(4,r).width>motion.rect(3,r).width);
    assert!(motion.advance(Some(4),1300,true,&slots[..n]));assert_eq!(motion.rect(4,r),r);
    motion.advance(None,1300,false,&slots[..n]);assert_eq!(motion.rect(3,r),r);
    for (w,h) in [(1000,1000),(1672,1000),(2560,1440),(3840,2160)] {
        let dock=desktop_template::dock_frame(w,h);let launcher=crate::ui::system_layout::SystemLayout::new(w,h).app_launcher_geometry();
        assert!(launcher.panel.bottom()<dock.y);
        assert_eq!(launcher.panel.width,dock.width+200);
        assert!(launcher.search.x>=launcher.panel.x && launcher.search.right()<=launcher.panel.right());
        assert!(launcher.grid_viewport.bottom()<=launcher.panel.bottom());
    }
    glass_cache_contract();
    magnified_icon_contract();
    borderless_coverage_contract();
    paint_damage_contract();
    println!("Dock persistence, capacity, input geometry, magnification, reduced motion and clean repaint passed.");
}

// ------------------------=
// FUNC: paint_damage_contract
// DESC: Compares full native painting with restored hover damage, including tooltip removal and untouched pixels outside the dock.
// ------------------=
fn paint_damage_contract() {
    let (width,height)=(1672,1000);
    let backdrop:Vec<u32>=(0..width*height).map(|i|0xff000000 | ((i/width%64) as u32)<<16 | ((i%width%80) as u32)<<8 | 48).collect();
    let panel=desktop_template::dock_frame(width,height);
    let bounds=desktop_template::dock_damage_bounds(width,height,1);
    let damage=crate::Region{left:bounds.x as usize,top:bounds.y as usize,right:bounds.right() as usize,bottom:bounds.bottom() as usize};
    desktop_polish::publish(width,height,500,500);desktop_polish::advance_dock(1000,true);
    let mut rest=backdrop.clone();paint(&mut rest,width,height,None);
    assert_ne!(rest,backdrop);
    assert_eq!(rest[panel.y as usize*width+panel.x as usize],backdrop[panel.y as usize*width+panel.x as usize]);
    let icon=desktop_template::dock_item_bounds(3,width,height).unwrap();
    desktop_polish::publish(width,height,(icon.x+icon.width as i32/2)*1000/width as i32,(icon.y+icon.height as i32/2)*1000/height as i32);
    for now in (1000..=1640).step_by(16) {desktop_polish::advance_dock(now,false);}
    let mut expected=backdrop.clone();paint(&mut expected,width,height,None);assert_ne!(expected,rest);
    let mut partial=rest.clone();
    for y in damage.top..damage.bottom {partial[y*width..(y+1)*width].copy_from_slice(&backdrop[y*width..(y+1)*width]);}
    paint(&mut partial,width,height,Some(damage));assert_eq!(partial,expected);
    desktop_polish::publish(width,height,500,500);for now in (1640..=2280).step_by(16) {desktop_polish::advance_dock(now,false);}
    for y in damage.top..damage.bottom {partial[y*width..(y+1)*width].copy_from_slice(&backdrop[y*width..(y+1)*width]);}
    paint(&mut partial,width,height,Some(damage));assert_eq!(partial,rest);
    // Measure actual production paint work over a 60Hz trajectory, not synthetic easing alone.
    desktop_polish::publish(width,height,(icon.x+icon.width as i32/2)*1000/width as i32,(icon.y+icon.height as i32/2)*1000/height as i32);
    let mut costs=Vec::new();
    for now in (2300..3260).step_by(16) {
        let started=std::time::Instant::now();desktop_polish::advance_dock(now,false);
        for y in damage.top..damage.bottom {partial[y*width..(y+1)*width].copy_from_slice(&backdrop[y*width..(y+1)*width]);}
        paint(&mut partial,width,height,Some(damage));costs.push(started.elapsed().as_micros());
    }
    costs.sort_unstable();println!("Dock native repaint host microseconds: median={} p95={} max={}",costs[30],costs[56],costs[59]);
}
// ------------------------=
// FUNC: paint
// DESC: Supplies a memory framebuffer to the unchanged production dock renderer.
// ------------------=
fn paint(pixels:&mut [u32],width:usize,height:usize,clip:Option<crate::Region>) {
    let mut display=crate::DisplayDevice{buffer:pixels.as_mut_ptr(),width,height,stride:width,format:0,render_clip:clip,
        fast_motion_frame:false,submissions:0,template_typography:[0;3],recording_surface:false};
    display.native_dock(1,false);
}

// ------------------------=
// FUNC: borderless_coverage_contract
// DESC: Verifies the fast rounded coverage equals the full approved panel recipe at every pixel of representative dock sizes.
// ------------------=
fn borderless_coverage_contract() {
    use crate::ui::panel_recipe::{self,Surface,Material,SurfaceStyle};
    for (w,h,radius,scale) in [(648,86,27,1),(1084,119,38,1),(1720,188,30,2)] {
        let style=SurfaceStyle{material:0,corners:2,radius,fill:None,border:None};
        let material=Material{fill:(16,27,58),edge:(0,0,0),opacity:255,edge_opacity:0,focus:0,pressed:false,scale};
        for y in 0..h {for x in 0..w {
            assert_eq!(panel_recipe::rounded_shape(x,y,w,h,usize::from(radius)*scale).0,
                panel_recipe::pixel_styled(Surface::Panel,w,h,x,y,material,style).3);
        }}
    }
}

// ------------------------=
// FUNC: magnified_icon_contract
// DESC: Verifies interpolated alpha keeps opaque color at transparent edges and preserves exact end pixels.
// ------------------=
fn magnified_icon_contract() {
    let mut bytes=[0u8;62];bytes[..2].copy_from_slice(b"BM");bytes[10..14].copy_from_slice(&54u32.to_le_bytes());
    bytes[14..18].copy_from_slice(&40u32.to_le_bytes());bytes[18..22].copy_from_slice(&2i32.to_le_bytes());
    bytes[22..26].copy_from_slice(&1i32.to_le_bytes());bytes[26..28].copy_from_slice(&1u16.to_le_bytes());
    bytes[28..30].copy_from_slice(&32u16.to_le_bytes());bytes[54..].copy_from_slice(&[0,0,255,255,255,0,0,0]);
    let bitmap=crate::ui::bitmap::RuntimeBitmap::parse_authored_bgra(&bytes).unwrap();
    let p=crate::ui::bitmap::RuntimeBitmapPlacement{destination_left:0,destination_top:0,destination_width:3,destination_height:1,source_left:0,source_top:0,source_width:2,source_height:1};
    assert_eq!(bitmap.magnified_rgba(p,0,0),[255,0,0,255]);
    assert_eq!(bitmap.magnified_rgba(p,1,0),[255,0,0,128]);assert_eq!(bitmap.magnified_rgba(p,2,0),[0;4]);
}

// ------------------------=
// FUNC: glass_cache_contract
// DESC: Verifies exact backdrop and material invalidation, including geometry changes and invalid extents.
// ------------------=
fn glass_cache_contract() {
    static mut CACHE:crate::ui::dock_material::SurfaceCache=crate::ui::dock_material::SurfaceCache::new();
    let cache=unsafe{&mut *(&raw mut CACHE)};let key=[1,1,2,2,80,16,1,0];
    let input=vec![17u32;16];let mut pixels=input.clone();assert!(!cache.restore(&mut pixels,4,key));
    for i in [5,6,9,10] {pixels[i]=42;}cache.retain(&pixels,4,key);pixels.copy_from_slice(&input);
    assert!(cache.restore(&mut pixels,4,key));assert_eq!(pixels[5],42);
    pixels.copy_from_slice(&input);pixels[5]=18;assert!(!cache.restore(&mut pixels,4,key));
    pixels.copy_from_slice(&input);let mut changed=key;changed[4]=79;assert!(!cache.restore(&mut pixels,4,changed));
    cache.retain(&pixels,4,changed);assert!(!cache.restore(&mut pixels,1,key));cache.retain(&pixels,1,key);
}
