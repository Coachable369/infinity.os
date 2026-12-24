#![allow(dead_code)]
#[path="../kernel/ui/geometry.rs"] pub mod geometry;
mod ui {pub use crate::geometry;}
#[path="../kernel/ui/window_controls.rs"] mod controls;
use geometry::{Point,Rect};

#[test]
// ------------------------=
// FUNC: default_glass_stays_blue_across_world_palettes
// DESC: Keeps default controls Sapphire when Research supplies brown panel colors, without changing alpha or state geometry.
// ------------------=
fn default_glass_stays_blue_across_world_palettes() {
    for state in 0..3 { for y in 0..52 { for x in 0..52 {
        let blue = controls::pixel_styled(52,x,y,state,0x031422,0x245ad4,false,0);
        let research = controls::pixel_styled(52,x,y,state,0x20130b,0xffaa33,false,0);
        assert_eq!(research, blue);
        if research.3 > 0 { assert!(research.2 >= research.1 && research.1 >= research.0); }
    }}}
}

#[test]
// ------------------------=
// FUNC: generated_families_preserve_circle_square_silhouettes
// DESC: Verifies five circular and five square control families in every state, with empty Clear Outline centers and visible rings.
// ------------------=
fn generated_families_preserve_circle_square_silhouettes() {
    for state in 0..3 {
        for material in [4,5,6,11,13] {
            for (x,y) in [(8,8),(87,8),(8,87),(87,87)] {
                assert_eq!(controls::pixel_styled(96,x,y,state,0,0,false,material).3,0);
            }
        }
        for material in [7,8,9,10,12] {
            assert!(controls::pixel_styled(96,8,8,state,0,0,false,material).3>=128);
        }
        assert_eq!(controls::pixel_styled(96,48,48,state,0,0,false,11).3,0);
        assert!(controls::pixel_styled(96,48,1,state,0,0,false,11).3>0);
    }
}

#[test]
// ------------------------=
// FUNC: generated_family_pixels_and_legacy_fallback
// DESC: Verifies all generated families retain exact native colors, distinct states and authored fallback without changing hit geometry.
// ------------------=
fn generated_family_pixels_and_legacy_fallback() {
    let atlas=include_bytes!("../assets/ui-design-kit/default/window-control-styles-v1.rgba");
    let mut families=Vec::new();
    let mut parity_pixels=Vec::new();
    for material in 4..=13 {
        let mut states=Vec::new();
        for state in 0..3 {
            let mut pixels=Vec::new();
            for y in 0..96 {for x in 0..96 {
                let at=((usize::from(material)-4)*3*96*96+state*96*96+y*96+x)*4;
                let expected=if atlas[at+3]==0 {(0,0,0,0)} else {(atlas[at],atlas[at+1],atlas[at+2],atlas[at+3])};
                assert_eq!(controls::pixel_styled(96,x,y,state,0,0,false,material),expected);
            }}
            for size in [26,52] {
                for y in 0..size {for x in 0..size {
                    let pixel=controls::pixel_styled(size,x,y,state,0x091522,0x245ad4,false,material);
                    assert_eq!(pixel,controls::pixel_styled(size,x,y,state,0xffffff,0,true,material));
                    pixels.push(pixel);
                    parity_pixels.extend_from_slice(&[pixel.0,pixel.1,pixel.2,pixel.3]);
                }}
                assert_eq!(controls::pixel_styled(size,size,0,state,0,0,false,material),(0,0,0,0));
            }
            assert!(pixels.iter().any(|pixel|pixel.3>0));
            states.push(pixels);
        }
        assert_ne!(states[0],states[1]);assert_ne!(states[1],states[2]);
        assert!(!families.contains(&states[0]));families.push(states.remove(0));
    }
    std::fs::create_dir_all("build/validation").unwrap();
    std::fs::write("build/validation/window-control-styles-samples.rgba",parity_pixels).unwrap();
    for material in [0,1,3,14,28,255] {
        for state in 0..3 {for y in 0..26 {for x in 0..26 {
            assert_eq!(controls::pixel_styled(26,x,y,state,0x091522,0x245ad4,false,material),
                controls::pixel(26,x,y,state,0x091522,0x245ad4,false));
        }}}
    }
}

#[test]
// ------------------------=
// FUNC: geometry_states_and_theme_pixels
// DESC: Verifies hit bounds, finite hover damage, authored alpha, and distinct states for every palette combination.
// ------------------=
fn geometry_states_and_theme_pixels() {
    for s in 1..=3 {
        let window=Rect{x:10,y:20,width:600*s as u32,height:400*s as u32};
        let b=controls::bounds(window,48*s as u32,s);
        for (i,r) in b.into_iter().enumerate() {
            assert_eq!(controls::hit(b,Point{x:r.x+1,y:r.y+1}),Some(i));
            assert_eq!(r.width,26*s as u32);
            if i>0 {assert_eq!(r.x-b[i-1].right(),8*s as i32);}
        }
        assert_eq!(b[2].right(),window.right()-12*s as i32);
        assert_eq!(controls::hit(b,Point{x:b[1].x-1,y:b[1].y}),None);
    }
    controls::publish(None);let _=controls::take_damage();
    let a=Rect{x:10,y:20,width:26,height:26};
    let b=Rect{x:1900,y:20,width:26,height:26};
    assert!(controls::publish(Some(controls::Highlight{rect:a,pressed:false})));
    assert_eq!(controls::state(a),1);
    assert_eq!(controls::take_damage(),[None,Some(a)]);
    assert!(!controls::publish(Some(controls::Highlight{rect:a,pressed:false})));
    assert_eq!(controls::take_damage(),[None,None]);
    assert!(controls::publish(Some(controls::Highlight{rect:a,pressed:true})));
    assert_eq!(controls::state(a),2);
    let _=controls::take_damage();
    controls::publish(Some(controls::Highlight{rect:b,pressed:false}));
    assert_eq!(controls::take_damage(),[Some(a),Some(b)]);
    controls::publish(None);let _=controls::take_damage();
    for primary in [0x0d2238,0xe8edf5,0x202020,0x35182f] {
        for accent in [0x38bdf8,0xa78bfa,0x22c55e,0xf59e0b,0xff5577] {
            for close in [false,true] {
                let mut states=Vec::new();
                for state in 0..3 {
                    let mut pixels=Vec::new();
                    for y in 0..26 {for x in 0..26 {
                        pixels.push(controls::pixel(26,x,y,state,primary,accent,close));
                        assert_eq!(controls::pixel(26,x,y,state,primary,accent,true),
                                   controls::pixel(26,x,y,state,primary,accent,false));
                    }}
                    assert_eq!(pixels[0].3,0);
                    assert!(pixels[13*26+13].3>230);
                    assert!(pixels.iter().any(|p|p.3>0&&p.3<255));
                    states.push(pixels);
                }
                assert_ne!(states[0],states[1]);assert_ne!(states[1],states[2]);
            }
        }
    }
}
