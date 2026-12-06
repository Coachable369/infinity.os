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
    assert!(motion.advance(Some(3),90,false,&slots[..n]));let middle=motion.rect(3,r);assert!(middle.width>r.width);
    assert!(motion.advance(Some(3),180,false,&slots[..n]));let peak=motion.rect(3,r);assert!(peak.width>middle.width);assert!(peak.y<r.y);
    assert!(!motion.advance(Some(3),500,false,&slots[..n]));
    assert!(motion.advance(Some(3),500,true,&slots[..n]));assert_eq!(motion.rect(3,r),r);
    motion.advance(None,500,false,&slots[..n]);motion.advance(None,680,false,&slots[..n]);assert_eq!(motion.rect(3,r),r);
    motion.advance(Some(3),700,true,&slots[..n]);motion.advance(Some(3),880,true,&slots[..n]);assert_eq!(motion.rect(3,r),r);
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
    let damage=crate::Region{left:0,top:(panel.y-40).max(0) as usize,right:width,bottom:panel.bottom().min(height as i32) as usize};
    desktop_polish::publish(width,height,500,500);desktop_polish::advance_dock(1000,true);
    let mut rest=backdrop.clone();paint(&mut rest,width,height,None);
    assert_ne!(rest,backdrop);
    assert_eq!(rest[panel.y as usize*width+panel.x as usize],backdrop[panel.y as usize*width+panel.x as usize]);
    let icon=desktop_template::dock_item_bounds(3,width,height).unwrap();
    desktop_polish::publish(width,height,(icon.x+icon.width as i32/2)*1000/width as i32,(icon.y+icon.height as i32/2)*1000/height as i32);
    desktop_polish::advance_dock(1000,false);desktop_polish::advance_dock(1180,false);
    let mut expected=backdrop.clone();paint(&mut expected,width,height,None);assert_ne!(expected,rest);
    let mut partial=rest.clone();
    for y in damage.top..damage.bottom {partial[y*width..(y+1)*width].copy_from_slice(&backdrop[y*width..(y+1)*width]);}
    paint(&mut partial,width,height,Some(damage));assert_eq!(partial,expected);
    desktop_polish::publish(width,height,500,500);desktop_polish::advance_dock(1180,false);desktop_polish::advance_dock(1360,false);
    for y in damage.top..damage.bottom {partial[y*width..(y+1)*width].copy_from_slice(&backdrop[y*width..(y+1)*width]);}
    paint(&mut partial,width,height,Some(damage));assert_eq!(partial,rest);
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
