//! Pixel proof for production translucent overlays under bounded reconstruction.
use super::{DisplayDevice, Region, clipboard_menu, ui};
use ui::geometry::{Point, Rect};

// ------------------------=
// FUNC: take_damage
// DESC: Collects the production one-shot damage records without inventing repaint reasons.
// ------------------=
fn take_damage(width: usize, height: usize) -> Vec<Rect> {
    [ui::desktop_drag::take_damage(width,height),ui::drop_compass::take_damage(),
        clipboard_menu::take_damage(),ui::file_preview::take_damage()]
        .into_iter().flatten().collect()
}

// ------------------------=
// FUNC: reconstruct
// DESC: Restores only the changed backdrop pixels before invoking the same overlay pass as the guest.
// ------------------=
fn reconstruct(display: &mut DisplayDevice, pixels: &mut [u32], backdrop: &[u32], damage: Rect) {
    let damage=display.desktop_transient_damage(damage);
    let left=damage.x.max(0) as usize;
    let top=damage.y.max(0) as usize;
    let right=damage.right().max(0).min(display.width as i32) as usize;
    let bottom=damage.bottom().max(0).min(display.height as i32) as usize;
    if left>=right || top>=bottom {return;}
    for y in top..bottom {
        let row=y*display.width;
        pixels[row+left..row+right].copy_from_slice(&backdrop[row+left..row+right]);
    }
    display.render_clip=Some(Region{left,top,right,bottom});
    display.desktop_transient_overlays();
    display.render_clip=None;
}

// ------------------------=
// FUNC: assert_full_composition
// DESC: Compares every framebuffer pixel with one complete production composition over the current backdrop.
// ------------------=
fn assert_full_composition(display: &DisplayDevice, pixels: &[u32], backdrop: &[u32]) {
    let mut expected=backdrop.to_vec();
    let mut reference=*display;
    reference.buffer=expected.as_mut_ptr();
    reference.render_clip=None;
    reference.desktop_transient_overlays();
    assert_pixels(pixels,&expected);
}

// ------------------------=
// FUNC: contract
// DESC: Proves idle, unrelated, overlapping, moved and dismissed overlays stay pixel-correct without repeated translucent paint.
// ------------------=
pub fn contract() {
    for blur in [false,true] {
        super::TEST_BLUR.store(blur,std::sync::atomic::Ordering::Relaxed);
        contract_case(blur);
    }
    super::TEST_BLUR.store(false,std::sync::atomic::Ordering::Relaxed);
}

// ------------------------=
// FUNC: assert_pixels
// DESC: Checks every pixel while reporting only mismatch count and the first coordinate on failure.
// ------------------=
fn assert_pixels(actual: &[u32], expected: &[u32]) {
    assert_eq!(actual.len(),expected.len());
    let mut first=None;let mut count=0;
    for (index,(&a,&b)) in actual.iter().zip(expected).enumerate() {
        if a!=b {count+=1;if first.is_none(){first=Some((index,a,b));}}
    }
    assert!(first.is_none(),"{count} pixels differ; first {first:?}");
}

// ------------------------=
// FUNC: contract_case
// DESC: Runs the complete damage lifecycle with both default blurred glass and explicit no-blur surfaces.
// ------------------=
fn contract_case(blur: bool) {
    let (width,height)=(1024,768);
    let mut backdrop:Vec<u32>=(0..width*height).map(|i| {
        let (x,y)=(i%width,i/width);
        ((x/7%71) as u32+30)|(((y/5%67) as u32+30)<<8)|(((x+y)/11%83) as u32+40)<<16
    }).collect();
    let mut pixels=backdrop.clone();
    let mut display=DisplayDevice {buffer:pixels.as_mut_ptr(),width,height,stride:width,
        format:0,render_clip:None,fast_motion_frame:false,submissions:0,
        template_typography:[0;3],recording_surface:false};
    ui::desktop_drag::finish(false,0,true);
    ui::drop_compass::publish(ui::drop_compass::Compass::new());
    clipboard_menu::close();ui::file_preview::close();
    let _=take_damage(width,height);
    let mut preview=ui::file_preview::Preview::new();
    preview.open=true;preview.kind=ui::file_preview::Kind::Text;
    preview.rect=Rect{x:190,y:200,width:590,height:430};
    let text=b"Native translucent preview\nRepeated frames preserve the same glass pixels.\nUnderlying changes stay visible.\n";
    preview.length=ui::file_preview::load(|out|{out[..text.len()].copy_from_slice(text);Some(text.len())}).unwrap();
    preview.lines=ui::file_preview::text_rows(text,preview.columns(),|_,_|{});
    ui::file_preview::publish(preview);
    let mut menu=clipboard_menu::Menu::new();
    menu.open=true;menu.place(40,110,width,height,1);clipboard_menu::publish(menu);
    let mut compass=ui::drop_compass::Compass::new();
    compass.arm(Point{x:620,y:380},0,false);
    compass.advance(Point{x:620,y:380},true,550,width,height);
    ui::drop_compass::publish(compass);
    ui::desktop_drag::motion(0,[75,480],Some([75,480]),0,true);
    for damage in take_damage(width,height) {reconstruct(&mut display,&mut pixels,&backdrop,damage);}
    assert_full_composition(&display,&pixels,&backdrop);

    let stable=pixels.clone();let painted=display.submissions;
    for _ in 0..120 {
        ui::file_preview::publish(preview);
        clipboard_menu::publish(menu);
        ui::drop_compass::publish(compass);
        ui::desktop_drag::motion(0,[75,480],Some([75,480]),0,true);
        assert!(take_damage(width,height).is_empty());
    }
    assert_eq!(display.submissions,painted);assert_pixels(&pixels,&stable);
    // An unrelated clock/cursor region must never traverse or repaint an open sheet.
    display.render_clip=Some(Region{left:990,top:0,right:1024,bottom:30});
    display.desktop_transient_overlays();display.render_clip=None;
    assert_eq!(display.submissions,painted);assert_pixels(&pixels,&stable);

    // Real changes below translucent layers must remain visible; repeated
    // recomposition over an unchanged backdrop must not accumulate alpha.
    let beneath=Rect{x:250,y:270,width:35,height:23};
    for y in beneath.y..beneath.bottom() {for x in beneath.x..beneath.right() {
        backdrop[y as usize*width+x as usize]^=0x00432211;
    }}
    reconstruct(&mut display,&mut pixels,&backdrop,beneath);
    assert_full_composition(&display,&pixels,&backdrop);
    let stable=pixels.clone();
    for _ in 0..12 {reconstruct(&mut display,&mut pixels,&backdrop,beneath);assert_pixels(&pixels,&stable);}

    preview.rect.x+=90;preview.rect.y-=80;ui::file_preview::publish(preview);
    menu.row=2;clipboard_menu::publish(menu);
    ui::desktop_drag::motion(0,[140,550],Some([75,480]),600,true);
    compass.selected=Some(3);ui::drop_compass::publish(compass);
    for damage in take_damage(width,height) {reconstruct(&mut display,&mut pixels,&backdrop,damage);}
    assert_full_composition(&display,&pixels,&backdrop);
    let out=std::path::Path::new("builds/validation/desktop-repaint");
    std::fs::create_dir_all(out).unwrap();
    let mut ppm=format!("P6\n{width} {height}\n255\n").into_bytes();
    for &pixel in &pixels {ppm.extend_from_slice(&[pixel as u8,(pixel>>8) as u8,(pixel>>16) as u8]);}
    std::fs::write(out.join(if blur {"translucent-overlays-default-blur.ppm"} else {"translucent-overlays.ppm"}),ppm).unwrap();

    ui::file_preview::close();clipboard_menu::close();
    ui::desktop_drag::finish(false,700,true);
    ui::drop_compass::publish(ui::drop_compass::Compass::new());
    for damage in take_damage(width,height) {reconstruct(&mut display,&mut pixels,&backdrop,damage);}
    assert_pixels(&pixels,&backdrop);assert!(take_damage(width,height).is_empty());
}
