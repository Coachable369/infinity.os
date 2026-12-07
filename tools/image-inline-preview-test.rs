//! Behavioral proof of the production inline image cache, independent of inference.
#![allow(dead_code)]
#[path="../kernel/runtime/ai/image_service.rs"] pub mod image_service;
mod runtime {pub mod ai {pub use crate::image_service;}}
#[path="../kernel/ui/bitmap.rs"] pub mod bitmap;
#[path="../kernel/ui/preview_png.rs"] pub mod preview_png;
#[path="../kernel/ui/geometry.rs"] pub mod geometry;
#[path="../kernel/ui/image_generation.rs"] pub mod image_generation;
use image_service::{Actor,Artifact,Error,Format,Image};
use image_generation::preview;
#[link(name="z")]
unsafe extern "C" {fn uncompress(out:*mut u8,length:*mut std::os::raw::c_ulong,input:*const u8,count:std::os::raw::c_ulong)->i32;}

// ------------------------=
// FUNC: inflate
// DESC: Uses independent host zlib for the production PNG decoder's bounded inflate callback.
// ------------------=
fn inflate(input:&[u8],output:&mut[u8])->bool {
    let mut n=output.len() as std::os::raw::c_ulong;
    unsafe{uncompress(output.as_mut_ptr(),&mut n,input.as_ptr(),input.len() as _)==0&&n as usize==output.len()}
}

// ------------------------=
// FUNC: artifact
// DESC: Creates a typed owned image receipt without simulating model generation or storage permissions.
// ------------------=
fn artifact(width:u32,height:u32,version:u32)->Artifact {
    let mut path=[0;96];let name=b"/home/test/documents/image.png";path[..name.len()].copy_from_slice(name);
    Artifact{path,path_len:name.len(),object:[3;16],version,width,height}
}

// ------------------------=
// FUNC: fixture
// DESC: Encodes varied deterministic pixels through the production file exporter.
// ------------------=
fn fixture(format:Format,width:u32,height:u32)->(Vec<u8>,Vec<u8>) {
    let rgb:Vec<u8>=(0..width*height*3).map(|i|((i*17+i/13)%251) as u8).collect();
    let mut encoded=vec![0;image_service::encoding::MAX_ENCODED_BYTES];
    let n=format.encode(Image{width,height,bytes:&rgb},&mut encoded).unwrap();encoded.truncate(n);(rgb,encoded)
}

// ------------------------=
// FUNC: main
// DESC: Checks all thumbnail pixels, aspect ratios, decode rejection, one-shot reads and identity/version revocation.
// ------------------=
fn main() {
    let actor=Actor{owner:[1;16],session:[2;16]};
    for format in [Format::Png,Format::Bmp] {for (width,height) in [(3,7),(512,512),(1024,512),(1024,1024)] {
        preview::clear();let receipt=artifact(width,height,1);let (rgb,encoded)=fixture(format,width,height);
        let revision=image_generation::revision();assert!(preview::needs_load(actor,receipt));
        preview::load(actor,receipt,|out|{out[..encoded.len()].copy_from_slice(&encoded);Some(encoded.len())},inflate).unwrap();
        assert_ne!(image_generation::revision(),revision);assert!(!preview::needs_load(actor,receipt));
        assert!(preview::with_pixels(actor,receipt,|dw,dh,pixels|{
            assert!(dw<=512&&dh<=512);assert_eq!(dw*height as usize,dh*width as usize);
            for y in 0..dh {for x in 0..dw {let mut sums=[0u32;3];let mut count=0;
                for sy in y*height as usize/dh..(y+1)*height as usize/dh {
                    for sx in x*width as usize/dw..(x+1)*width as usize/dw {
                        let at=(sy*width as usize+sx)*3;for c in 0..3{sums[c]+=u32::from(rgb[at+c]);}count+=1;
                    }
                }
                let at=(y*dw+x)*4;assert_eq!(&pixels[at..at+4],&[(sums[0]/count)as u8,(sums[1]/count)as u8,(sums[2]/count)as u8,255]);
            }}
        }));
        preview::load(actor,receipt,|_|panic!("duplicate cache load read storage"),|_,_|panic!("duplicate cache load decoded")).unwrap();
        assert!(!preview::with_pixels(Actor{session:[4;16],..actor},receipt,|_,_,_|panic!("other session exposed pixels")));
        assert!(!preview::with_pixels(actor,Artifact{version:2,..receipt},|_,_,_|panic!("other version exposed pixels")));
        preview::clear();assert!(!preview::with_pixels(actor,receipt,|_,_,_|panic!("cleared pixels exposed")));
    }}
    let receipt=artifact(3,7,1);let (_,mut encoded)=fixture(Format::Png,3,7);encoded[50]^=1;
    assert_eq!(preview::load(actor,receipt,|out|{out[..encoded.len()].copy_from_slice(&encoded);Some(encoded.len())},inflate),Err(Error::InvalidOutput));
    assert!(!preview::needs_load(actor,receipt));assert!(!preview::with_pixels(actor,receipt,|_,_,_|panic!("corrupt data exposed")));
    preview::clear();let (_,encoded)=fixture(Format::Png,3,7);
    assert_eq!(preview::load(actor,artifact(4,7,1),|out|{out[..encoded.len()].copy_from_slice(&encoded);Some(encoded.len())},inflate),Err(Error::InvalidOutput));
    assert_eq!(preview::load(actor,artifact(1025,7,1),|_|panic!("oversized receipt read storage"),inflate),Err(Error::InvalidOutput));
    assert_eq!(preview::load(actor,receipt,|_|None,inflate),Err(Error::ResultChanged));
    assert_eq!(preview::load(Actor{owner:[0;16],..actor},receipt,|_|panic!("invalid actor read storage"),inflate),Err(Error::Denied));
    let (_,encoded)=fixture(Format::Bmp,3,7);
    let job=image_service::Snapshot{format:Format::Bmp,id:1,correlation:1,actor,origin:image_service::Origin::Agent,phase:image_service::Phase::Complete,
        step:4,total_steps:4,peak_bytes:0,width:3,height:7,artifact:Some(receipt),error:None};
    let view=image_generation::View{actor,job:Some(job),error:None,visible:true};image_generation::publish(view);
    preview::load(actor,receipt,|out|{out[..encoded.len()].copy_from_slice(&encoded);Some(encoded.len())},inflate).unwrap();
    image_generation::publish(image_generation::View{visible:false,..view});assert!(!preview::needs_load(actor,receipt));
    image_generation::clear();assert!(preview::needs_load(actor,receipt));
    println!("PASS inline preview: PNG/BMP pixels, bounds, identity/version isolation, one-shot loading and revoke");
}
