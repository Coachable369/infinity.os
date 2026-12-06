//! Production PNG export round trips through native preview and independent system zlib.
#![allow(dead_code)]
#[path="../kernel/runtime/ai/image_service.rs"] mod service;
#[path="../kernel/ui/preview_png.rs"] mod preview;
use service::{Format,Image,Error};
#[link(name="z")]
unsafe extern "C" {fn uncompress(out:*mut u8,length:*mut std::os::raw::c_ulong,input:*const u8,count:std::os::raw::c_ulong)->i32;}
// ------------------------=
// FUNC: inflate
// DESC: Uses host zlib as an independent DEFLATE/Adler oracle, never in the production kernel.
// ------------------=
fn inflate(input:&[u8],output:&mut[u8])->bool {
    let mut size=output.len() as std::os::raw::c_ulong;
    unsafe{uncompress(output.as_mut_ptr(),&mut size,input.as_ptr(),input.len() as _)==0&&size as usize==output.len()}
}
// ------------------------=
// FUNC: lossless_png_roundtrip
// DESC: Checks PNG structure, CRCs, dimensions, orientation and every RGB pixel at small, default and maximum output sizes.
// ------------------=
#[test]
fn lossless_png_roundtrip() {
    assert_eq!(Format::default(),Format::Png);
    for (width,height) in [(1,1),(3,7),(512,512),(1024,1024)] {
        let rgb:Vec<u8>=(0..width*height*3).map(|i|((i*17+i/13)%251)as u8).collect();
        let mut encoded=vec![0;service::encoding::MAX_ENCODED_BYTES];
        let n=Format::Png.encode(Image{width,height,bytes:&rgb},&mut encoded).unwrap();encoded.truncate(n);
        let mut compressed=vec![0;n];let mut raw=vec![0;(width as usize*3+1)*height as usize];
        let png=preview::decode(&encoded,&mut compressed,&mut raw,inflate).unwrap();
        assert_eq!((png.width,png.height,png.channels),(width as usize,height as usize,3));
        for y in 0..height as usize {for x in 0..width as usize {
            let at=(y*width as usize+x)*3;assert_eq!(png.rgba(&raw,x,y),Some([rgb[at],rgb[at+1],rgb[at+2],255]));
        }}
        encoded[50]^=1;assert!(preview::decode(&encoded,&mut compressed,&mut raw,inflate).is_none());
    }
}
// ------------------------=
// FUNC: invalid_inputs_leave_output_untouched
// DESC: Rejects invalid geometry, truncated pixels and undersized output before modifying caller memory.
// ------------------=
#[test]
fn invalid_inputs_leave_output_untouched() {
    let mut out=[0x55;80];
    for (width,height,rgb) in [(0,1,&[0u8;3][..]),(1025,1,&[0;3][..]),(2,2,&[0;3][..]),(3,3,&[0;27][..])] {
        assert_eq!(Format::Png.encode(Image{width,height,bytes:rgb},&mut out),Err(Error::InvalidOutput));assert_eq!(out,[0x55;80]);
    }
}
