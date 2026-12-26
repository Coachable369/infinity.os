//! Pixel coverage and click-hotspot checks using the production pointer renderer.
use super::*;
use ui::{cursor, input_preferences as prefs, text_input::{self, PointerShape as Shape}};
// ------------------------=
// FUNC: verify
// DESC: Verifies all cursor sizes and affordances remain inside saved backing at screen edges and center at their true hit target.
// ------------------=
pub fn verify() {
    let old=prefs::current();
    for (width,height) in [(1000,1000),(2560,1440)] {
        let mut pixels=vec![0x203040; width*height];
        let mut target=DisplayDevice{buffer:pixels.as_mut_ptr(),width,height,stride:width,format:0,
            render_clip:None,fast_motion_frame:false,submissions:0,template_typography:[0;3],recording_surface:false};
        for size in 1..=6 {for style in 0..10 {
            let mut p=prefs::Preferences::defaults();p.cursor_size=size;p.cursor_style=style;prefs::apply(p);
            for shape in [Shape::Default,Shape::Text,Shape::ResizeVertical,Shape::ResizeHorizontal,
                Shape::ResizeNorthWestSouthEast,Shape::ResizeNorthEastSouthWest] {
                text_input::set_pointer_shape(shape);
                for (nx,ny) in [(0,0),(500,500),(999,999)] {
                    pixels.fill(0x203040);
                    let (x,y)=(width as i32*nx/1000,height as i32*ny/1000);
                    let bounds=match shape {
                        Shape::Text=>cursor::affordance_bounds(x,y,target.ui_scale(),p,true),
                        Shape::ResizeVertical|Shape::ResizeHorizontal=>cursor::affordance_bounds(x,y,target.ui_scale(),p,false),
                        Shape::ResizeNorthWestSouthEast|Shape::ResizeNorthEastSouthWest=>cursor::grab_bounds(x,y,target.ui_scale(),p),
                        _=>cursor::bounds(x,y,target.ui_scale(),p,false)};
                    target.pointer_cursor(nx,ny);
                    let mut count=0;
                    for (i,&pixel) in pixels.iter().enumerate() {if pixel!=0x203040 {
                        let (px,py)=((i%width)as i32,(i/width)as i32);
                        assert!(px>=bounds.x&&py>=bounds.y&&px<bounds.x+bounds.width as i32&&py<bounds.y+bounds.height as i32,"shape={} size={} style={} at={},{} pixel={},{} bounds={:?}",shape as u8,size,style,x,y,px,py,bounds);
                        count+=1;
                    }}
                    assert!(count>0);
                    if matches!(shape,Shape::Text|Shape::ResizeVertical|Shape::ResizeHorizontal) {
                        assert_ne!(pixels[y as usize*width+x as usize],0x203040,"cursor must cover actual hit target");
                    }
                }
            }
        }}
    }
    prefs::apply(old);text_input::set_pointer_shape(Shape::Default);
}
