#[path="../kernel/ui/geometry.rs"] mod geometry;
#[path="../kernel/ui/app_scene.rs"] mod app_scene;
use geometry::Rect;
// ------------------------=
// FUNC: main
// DESC: Exercises the shipped resolver with the binary emitted by Studio, including corrupt input and resize.
// ------------------=
fn main() {
    let data=std::fs::read(std::env::args().nth(1).expect("binding file")).unwrap();
    let fallback=Rect{x:1,y:2,width:3,height:4};
    let parent=Rect{x:10,y:20,width:1000,height:700};
    let key=b"memory.library.library.save";
    // The binding's parent is 968x580; right/bottom anchors track only the parent's size delta.
    let r=app_scene::resolve(&data,key,parent,1,fallback);
    assert_eq!(r,Rect{x:762,y:660,width:140,height:40});
    assert_eq!(app_scene::resolve(&data,key,Rect{x:10,y:20,width:2000,height:1400},2,fallback),
        Rect{x:1514,y:1300,width:280,height:80});
    // Odd physical extents must retain their remainder at high display density.
    assert_eq!(app_scene::resolve(&data,key,Rect{x:10,y:20,width:1999,height:1399},2,fallback),
        Rect{x:1513,y:1299,width:280,height:80});
    assert_eq!(app_scene::resolve(&data,b"memory.library.unknown",parent,1,fallback),fallback);
    assert_eq!(app_scene::resolve(&data[..data.len()-1],key,parent,1,fallback),fallback);
    let tiny=app_scene::resolve(&data,key,Rect{x:0,y:0,width:20,height:20},1,fallback);
    assert!(tiny.width<=20 && tiny.height<=20 && tiny.x>=0 && tiny.y>=0);
    assert_eq!(app_scene::resolve(&data,key,Rect{x:0,y:0,width:0,height:20},1,fallback),fallback);
    assert_eq!(app_scene::resolve(&data,key,Rect{x:i32::MAX,y:0,width:1000,height:700},1,fallback),fallback);
}
