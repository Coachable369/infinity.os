//! One session-bound inline image cache; storage and decoding run outside paint.
use crate::runtime::ai::image_service::{Actor,Artifact,Error};

pub const MAX_EDGE:usize=1024;
pub const THUMBNAIL_EDGE:usize=512;
const SCRATCH_BYTES:usize=MAX_EDGE*MAX_EDGE*4+16*1024;
#[derive(Clone,Copy,PartialEq,Eq)]
struct Key {actor:Actor,artifact:Artifact}
static mut KEY:Option<Key>=None;
static mut FAILURE:Option<Error>=None;
static mut WIDTH:usize=0;
static mut HEIGHT:usize=0;
static mut PIXELS:[u8;THUMBNAIL_EDGE*THUMBNAIL_EDGE*4]=[0;THUMBNAIL_EDGE*THUMBNAIL_EDGE*4];
static mut SOURCE:[u8;SCRATCH_BYTES]=[0;SCRATCH_BYTES];
static mut COMPRESSED:[u8;SCRATCH_BYTES]=[0;SCRATCH_BYTES];
static mut RAW:[u8;SCRATCH_BYTES]=[0;SCRATCH_BYTES];

// ------------------------=
// FUNC: needs_load
// DESC: Admits each exact actor/object/version once, including a failed read, avoiding storage or decode work on every frame.
// ------------------=
pub fn needs_load(actor:Actor,artifact:Artifact)->bool {unsafe{KEY!=Some(Key{actor,artifact})}}

// ------------------------=
// FUNC: clear
// DESC: Erases private thumbnail pixels and identity when the result or authenticated session changes.
// ------------------=
pub fn clear() {unsafe{if KEY.is_some(){(&mut *(&raw mut PIXELS)).fill(0);super::preview_changed();}KEY=None;FAILURE=None;WIDTH=0;HEIGHT=0;}}

// ------------------------=
// FUNC: load
// DESC: Decodes a revalidated committed PNG/BMP into bounded thumbnail pixels once; the caller owns storage authorization.
// ------------------=
pub fn load(actor:Actor,artifact:Artifact,read:impl FnOnce(&mut[u8])->Option<usize>,
    inflate:impl FnOnce(&[u8],&mut[u8])->bool)->Result<(),Error> {
    if !needs_load(actor,artifact){return unsafe{FAILURE.map_or(Ok(()),Err)};}
    clear();
    if actor.owner==[0;16]||actor.session==[0;16]||artifact.object==[0;16]||artifact.version==0
        ||artifact.path_len==0||artifact.path_len>artifact.path.len(){return Err(Error::Denied);}
    unsafe{KEY=Some(Key{actor,artifact});}
    let result=load_pixels(artifact,read,inflate);
    unsafe{
        (&mut *(&raw mut SOURCE)).fill(0);(&mut *(&raw mut COMPRESSED)).fill(0);(&mut *(&raw mut RAW)).fill(0);
        if let Err(error)=result {(&mut *(&raw mut PIXELS)).fill(0);WIDTH=0;HEIGHT=0;FAILURE=Some(error);}
    }
    super::preview_changed();
    result
}

// ------------------------=
// FUNC: load_pixels
// DESC: Checks durable dimensions and decoder bounds before sampling an aspect-preserving thumbnail.
// ------------------=
fn load_pixels(artifact:Artifact,read:impl FnOnce(&mut[u8])->Option<usize>,
    inflate:impl FnOnce(&[u8],&mut[u8])->bool)->Result<(),Error> {
    let width=artifact.width as usize;let height=artifact.height as usize;
    if width==0||height==0||width>MAX_EDGE||height>MAX_EDGE{return Err(Error::InvalidOutput);}
    unsafe{
        let source=&mut *(&raw mut SOURCE);
        let count=read(source).filter(|n|*n>0&&*n<=source.len()).ok_or(Error::ResultChanged)?;
        if source[..count].starts_with(b"\x89PNG\r\n\x1a\n") {
            let p=super::super::preview_png::decode(&source[..count],&mut *(&raw mut COMPRESSED),&mut *(&raw mut RAW),inflate)
                .ok_or(Error::InvalidOutput)?;
            if p.width!=width||p.height!=height{return Err(Error::InvalidOutput);}
            sample(width,height,|x,y|p.rgba(&*(&raw const RAW),x,y));
        } else {
            let p=super::super::bitmap::RuntimeBitmap::parse(&source[..count]).ok_or(Error::InvalidOutput)?;
            if p.width()!=width||p.height()!=height{return Err(Error::InvalidOutput);}
            sample(width,height,|x,y|p.rgba(x,y));
        }
    }
    Ok(())
}

// ------------------------=
// FUNC: sample
// DESC: Area-averages original pixels into a bounded aspect-preserving RGBA cache without allocating or cropping the image.
// ------------------=
fn sample(width:usize,height:usize,read:impl Fn(usize,usize)->Option<[u8;4]>) {
    let largest=width.max(height).max(THUMBNAIL_EDGE);
    let dw=(width*THUMBNAIL_EDGE/largest).max(1);let dh=(height*THUMBNAIL_EDGE/largest).max(1);
    unsafe{
        let pixels=&mut *(&raw mut PIXELS);
        for y in 0..dh {for x in 0..dw {
            let mut sum=[0u32;4];let mut count=0;
            for sy in y*height/dh..((y+1)*height/dh).max(y*height/dh+1) {
                for sx in x*width/dw..((x+1)*width/dw).max(x*width/dw+1) {
                    if let Some(p)=read(sx,sy){for c in 0..4{sum[c]+=u32::from(p[c]);}count+=1;}
                }
            }
            let at=(y*dw+x)*4;for c in 0..4{pixels[at+c]=(sum[c]/count.max(1)) as u8;}
        }}
        WIDTH=dw;HEIGHT=dh;
    }
}

// ------------------------=
// FUNC: with_pixels
// DESC: Borrows cached pixels only for the exact authenticated durable result, never accessing storage from painting.
// ------------------=
pub fn with_pixels(actor:Actor,artifact:Artifact,read:impl FnOnce(usize,usize,&[u8]))->bool {
    unsafe{
        if KEY!=Some(Key{actor,artifact})||FAILURE.is_some()||WIDTH==0||HEIGHT==0{return false;}
        read(WIDTH,HEIGHT,&(&*(&raw const PIXELS))[..WIDTH*HEIGHT*4]);true
    }
}

// ------------------------=
// FUNC: error
// DESC: Exposes a failed preview attempt for the exact image without retrying it during repaint.
// ------------------=
pub fn error(actor:Actor,artifact:Artifact)->Option<Error> {unsafe{(KEY==Some(Key{actor,artifact})).then_some(FAILURE).flatten()}}
