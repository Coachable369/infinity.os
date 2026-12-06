//! Bounded native image export. Stored DEFLATE avoids a new compressor dependency.
use super::{Image,Error,encode_bmp};
pub const MAX_ENCODED_BYTES:usize=63+1024*(1024*3+6);
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub enum Format {#[default] Png,Bmp}
impl Format {
    // ------------------------=
    // FUNC: extension
    // DESC: Returns the extension corresponding to the actual encoded bytes.
    // ------------------=
    pub const fn extension(self)->&'static [u8;3] {match self {Self::Png=>b"png",Self::Bmp=>b"bmp"}}
    // ------------------------=
    // FUNC: mime
    // DESC: Supplies exact native object MIME metadata for the selected encoding.
    // ------------------=
    pub const fn mime(self)->&'static [u8] {match self {Self::Png=>b"image/png",Self::Bmp=>b"image/bmp"}}
    // ------------------------=
    // FUNC: encode
    // DESC: Selects a lossless encoder without changing the generated RGB pixels.
    // ------------------=
    pub fn encode(self,image:Image<'_>,out:&mut[u8])->Result<usize,Error> {
        match self {Self::Png=>encode_png(image,out),Self::Bmp=>encode_bmp(image,out)}
    }
}
// ------------------------=
// FUNC: crc_table
// DESC: Computes the PNG CRC lookup table at compile time.
// ------------------=
const fn crc_table()->[u32;256] {
    let mut table=[0;256];let mut i=0;
    while i<256 {let mut c=i as u32;let mut j=0;while j<8 {c=(c>>1)^((0u32.wrapping_sub(c&1))&0xedb88320);j+=1;}table[i]=c;i+=1;}table
}
const CRC:[u32;256]=crc_table();
// ------------------------=
// FUNC: finish_chunk
// DESC: Appends the checksum of a fully initialized PNG chunk type and data.
// ------------------=
fn finish_chunk(out:&mut[u8],start:usize,end:usize) {
    let mut c=!0u32;for &v in &out[start+4..end] {c=(c>>8)^CRC[((c as u8)^v) as usize];}
    out[end..end+4].copy_from_slice(&(!c).to_be_bytes());
}
// ------------------------=
// FUNC: encode_png
// DESC: Writes a standard RGB PNG with checked bounds, per-row stored DEFLATE blocks, CRCs and Adler checksum, without allocation.
// ------------------=
pub fn encode_png(image:Image<'_>,out:&mut[u8])->Result<usize,Error> {
    if image.width==0||image.height==0||image.width>1024||image.height>1024 {return Err(Error::InvalidOutput);}
    let row=image.width as usize*3;let height=image.height as usize;let length=63+height*(row+6);
    if image.bytes.len()!=row*height||out.len()<length {return Err(Error::InvalidOutput);}
    out[..8].copy_from_slice(b"\x89PNG\r\n\x1a\n");
    out[8..12].copy_from_slice(&13u32.to_be_bytes());out[12..16].copy_from_slice(b"IHDR");
    out[16..20].copy_from_slice(&image.width.to_be_bytes());out[20..24].copy_from_slice(&image.height.to_be_bytes());
    out[24..29].copy_from_slice(&[8,2,0,0,0]);finish_chunk(out,8,29);
    let payload=6+height*(row+6);out[33..37].copy_from_slice(&(payload as u32).to_be_bytes());
    out[37..41].copy_from_slice(b"IDAT");out[41..43].copy_from_slice(&[0x78,0x01]);
    let mut at=43;let mut a=1u32;let mut b=0u32;
    for y in 0..height {
        out[at]=u8::from(y+1==height);let n=(row+1) as u16;
        out[at+1..at+3].copy_from_slice(&n.to_le_bytes());out[at+3..at+5].copy_from_slice(&(!n).to_le_bytes());
        out[at+5]=0;out[at+6..at+6+row].copy_from_slice(&image.bytes[y*row..(y+1)*row]);
        for &v in &out[at+5..at+6+row] {a=(a+u32::from(v))%65521;b=(b+a)%65521;}
        at+=row+6;
    }
    out[at..at+4].copy_from_slice(&((b<<16)|a).to_be_bytes());at+=4;finish_chunk(out,33,at);at+=4;
    out[at..at+4].fill(0);out[at+4..at+8].copy_from_slice(b"IEND");finish_chunk(out,at,at+8);
    Ok(length)
}
