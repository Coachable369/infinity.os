//! Production image-result card and decoded BMP preview pixels; fixtures are not model inference evidence.
use super::*;
use crate::image_service::{Actor,Artifact,Origin,Phase,Snapshot,Error,Image,encode_bmp};
use crate::ui::{image_generation as image,geometry::{Rect,Point}};
// ------------------------=
// FUNC: job
// DESC: Supplies explicit typed presentation receipts without simulating native inference or durable storage.
// ------------------=
fn job(phase:Phase)->Snapshot {
    let path=b"/home/Everyday/documents/image-0000001.bmp";let mut bytes=[0;96];bytes[..path.len()].copy_from_slice(path);
    Snapshot{format:crate::image_service::Format::Bmp,id:1,correlation:2,actor:Actor{owner:[1;16],session:[2;16]},origin:Origin::Widget,phase,
        step:2,total_steps:4,peak_bytes:0,width:1024,height:1024,
        artifact:(phase==Phase::Complete).then_some(Artifact{path:bytes,path_len:path.len(),object:[3;16],version:1,width:1024,height:1024}),
        error:(phase==Phase::Failed).then_some(Error::Storage)}
}
// ------------------------=
// FUNC: write_frame
// DESC: Stores untouched native framebuffer bytes for visual review at their actual geometry.
// ------------------=
fn write_frame(name:&str,pixels:&[u32],width:usize,height:usize) {
    let mut bytes=format!("P6\n{width} {height}\n255\n").into_bytes();
    for pixel in pixels {bytes.extend_from_slice(&[*pixel as u8,(*pixel>>8)as u8,(*pixel>>16)as u8]);}
    std::fs::write(format!("builds/validation/image-generation/{name}.ppm"),bytes).unwrap();
}
// ------------------------=
// FUNC: verify
// DESC: Renders current saved widget geometry and proves pending/result/error changes remain inside the card with unchanged composer and header pixels.
// ------------------=
pub fn verify() {
    std::fs::create_dir_all("builds/validation/image-generation").unwrap();
    let capacity_only=std::env::args().any(|arg|arg=="--image-capacity-only");
    let errors_only=std::env::args().any(|arg|arg=="--image-error-only");
    let states:&[(&str,Phase,Option<Error>)]=if capacity_only {&[("capacity",Phase::Failed,Some(Error::ProcessorCapacity))]}
        else if errors_only {&[("memory",Phase::Failed,Some(Error::Memory)),("busy",Phase::Failed,Some(Error::Busy))]}
        else {&[("queued",Phase::Queued,None),("loading",Phase::Loading,None),("encoding",Phase::Encoding,None),
            ("pending",Phase::Denoising,None),("decoding",Phase::Decoding,None),("saving",Phase::Saving,None),("complete",Phase::Complete,None),
            ("cancelled",Phase::Cancelled,None),("error",Phase::Failed,Some(Error::Storage))]};
    for (width,height) in [(1024,768),(1920,1080),(2560,1600)] {
        let layout=ui::system_layout::SystemLayout::new(width,height);let scale=layout.scale();let g=layout.ai_chat_geometry(false);
        let mut pixels=vec![0u32;width*height];let mut d=DisplayDevice{buffer:pixels.as_mut_ptr(),width,height,stride:width,format:0,
            render_clip:None,fast_motion_frame:false,submissions:0,template_typography:[0;3],recording_surface:false};
        d.paint_bitmap_cover_rect(include_bytes!("../assets/desktop/infinity-shell-wallpaper-v3.bmp"),0,0,width,height);
        let authored=ui::desktop_template::bounds(3,2,width,height).unwrap();d.widget_shadow(g.panel,scale);
        assert!(d.desktop_template_scene(ui::desktop_template::BYTES,3,&[],Some((g.panel.x-authored.x,g.panel.y-authored.y)),false,&[65,66,67,68,69,70,71]));
        d.widget_grip(g.panel.x.max(0)as usize,g.panel.y.max(0)as usize,scale);
        d.ai_widget_header(g,b"Ready",false,false,scale,(134,199,255));d.ai_widget_model(g.model,b"Hermes 3 Llama 3.2 3B",scale);
        d.desktop_bound_surface(67,g.timeline);d.ai_widget_empty_timeline(g.timeline,scale);
        d.ai_widget_composer(g.composer,b"A quiet mountain lake",21,None,scale,(134,199,255));d.ai_widget_send(g.send,true,scale);
        let baseline=pixels.clone();let viewport=g.transcript_viewport(scale);let card=image::Geometry::new(viewport,scale);
        assert!(d.app_text_width(image::TITLE,true,scale)<=card.title.width as usize,"image title exceeds authored width");
        for &(name,phase,error) in states {
            pixels.copy_from_slice(&baseline);let mut job=job(phase);job.error=error;
            let view=if capacity_only {image::View{actor:job.actor,job:None,error,visible:true}}
                else {image::View{actor:job.actor,job:Some(job),error:None,visible:true}};
            image::publish(view);let card=image::Geometry::for_view(viewport,scale,view);
            if let Some(artifact)=view.artifact(){load_inline_fixture(view.actor,artifact);}
            image::set_focus(if view.primary().is_some(){7}else{8});d.ai_widget_image_result(viewport,scale);
            assert_ne!(pixels,baseline);
            for (index,(&old,&new)) in baseline.iter().zip(&pixels).enumerate() {
                if old!=new {assert!(card.card.contains(Point{x:(index%width)as i32,y:(index/width)as i32}));}
            }
            let mut text=[0;256];let length=image::card_message(view,card,&mut text);let (_,lines)=d.ai_widget_notice_wrap(&text[..length],card.message.width as usize,scale);
            assert!(lines*20*scale<=card.message.height as usize,"image status {name} needs more room at {width}: {lines} lines");
            assert_eq!(card.hit(view,Point{x:card.dismiss.x+1,y:card.dismiss.y+1}),Some(image::Action::Dismiss));
            if view.artifact().is_some(){
                assert_eq!(card.hit(view,Point{x:card.primary.x+1,y:card.primary.y+1}),Some(image::Action::Open));
                assert!(card.image.height>=32*scale as u32);
                assert!(!card.image.intersects(card.primary));assert!(!card.image.intersects(card.dismiss));
                assert!(d.app_text_width(if card.compact{image::COMPACT_TITLE}else{image::TITLE},true,scale)<=card.title.width as usize);
                for r in [card.title,card.message,card.image,card.primary,card.dismiss]{assert_eq!(r.intersection(card.card),r);}
                println!("image card {width}x{height}: viewport {}x{}, image {}x{}, scale {scale}",viewport.width,viewport.height,card.image.width,card.image.height);
                let painted=pixels.clone();image::preview::clear();
                // Compare two complete compositions over the same retained backdrop;
                // painting antialiased card edges twice would test an invalid frame.
                pixels.copy_from_slice(&baseline);d.ai_widget_image_result(viewport,scale);
                let mut changed=0;
                for (index,(&before,&after)) in painted.iter().zip(&pixels).enumerate(){
                    if before!=after{assert!(card.image.contains(Point{x:(index%width)as i32,y:(index/width)as i32}));changed+=1;}
                }
                assert!(changed>256);pixels.copy_from_slice(&painted);
            }
            write_frame(&format!("widget-{width}-{name}"),&pixels,width,height);
        }
        image::clear();pixels.copy_from_slice(&baseline);d.ai_widget_image_result(viewport,scale);assert_eq!(pixels,baseline);
        if width==1024&&!errors_only&&!capacity_only {verify_preview(&mut d,&mut pixels,width,height);}
    }
    image::clear();
}
// ------------------------=
// FUNC: load_inline_fixture
// DESC: Uses the packaged wallpaper as an explicit renderer fixture, never as evidence of model generation quality.
// ------------------=
fn load_inline_fixture(actor:Actor,artifact:Artifact) {
    let source=crate::ui::bitmap::RuntimeBitmap::parse(include_bytes!("../assets/desktop/infinity-shell-wallpaper-v3.bmp")).unwrap();
    let width=artifact.width as usize;let height=artifact.height as usize;let mut rgb=vec![0;width*height*3];
    for y in 0..height{for x in 0..width{
        let p=source.rgba(x*source.width()/width,y*source.height()/height).unwrap();
        rgb[(y*width+x)*3..(y*width+x)*3+3].copy_from_slice(&p[..3]);
    }}
    let mut encoded=vec![0;image_service::encoding::MAX_ENCODED_BYTES];
    let n=encode_bmp(Image{width:artifact.width,height:artifact.height,bytes:&rgb},&mut encoded).unwrap();
    image::preview::load(actor,artifact,|out|{out[..n].copy_from_slice(&encoded[..n]);Some(n)},|_,_|false).unwrap();
}
// ------------------------=
// FUNC: verify_preview
// DESC: Exercises the existing native read-only image preview using explicitly synthetic BMP pixels, never claimed as generated artwork.
// ------------------=
fn verify_preview(d:&mut DisplayDevice,pixels:&mut[u32],width:usize,height:usize) {
    use crate::ui::file_preview as preview;
    let rgb=[220,20,30, 40,210,70, 40,60,230, 240,220,80];let mut bytes=[0u8;70];
    let length=encode_bmp(Image{width:2,height:2,bytes:&rgb},&mut bytes).unwrap();
    let mut state=preview::Preview::new();state.open=true;state.owner=[2;16];state.place(width,height,1);
    let path=b"/home/Everyday/documents/image-fixture.bmp";state.path[..path.len()].copy_from_slice(path);state.path_len=path.len();
    state.length=preview::load(|out|{out[..length].copy_from_slice(&bytes[..length]);Some(length)}).unwrap();state.kind=preview::classify(&bytes[..length]);
    assert_eq!(state.kind,preview::Kind::Bitmap);preview::publish(state);let before=pixels.to_vec();d.file_preview_overlay();assert_ne!(pixels,before);
    write_frame("preview-bitmap-fixture",pixels,width,height);preview::close();assert!(!preview::current().open);
}
