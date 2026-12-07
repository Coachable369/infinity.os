//! Shared output-size and format selection for authorized image requests.
use crate::runtime::ai::image_service::Format;
#[derive(Debug,PartialEq,Eq)]
pub struct Options<'a> {pub size:u32,pub format:Format,pub prompt:&'a[u8]}
// ------------------------=
// FUNC: resolve
// DESC: Defaults to model-native 1024-pixel PNG, retains explicit 512-pixel drafts, and preserves subject bytes.
// ------------------=
pub fn resolve(input:&[u8])->Result<Options<'_>,()> {
    let input=input.trim_ascii();
    if input.is_empty()||input.len()>4096 {return Err(());}
    let mut prompt=input;let mut size=1024;let mut format=Format::Png;
    let mut explicit_size=false;let mut explicit_format=false;
    while prompt.starts_with(b"--") {
        let (is_size,rest)=if let Some(rest)=prompt.strip_prefix(b"--size ").or_else(||prompt.strip_prefix(b"--size=")) {(true,rest)}
            else if let Some(rest)=prompt.strip_prefix(b"--format ").or_else(||prompt.strip_prefix(b"--format=")) {(false,rest)}
            else{return Err(());};
        let rest=rest.trim_ascii_start();let end=rest.iter().position(u8::is_ascii_whitespace).ok_or(())?;
        if is_size {
            if explicit_size{return Err(());}explicit_size=true;
            size=match &rest[..end] {b"512"=>512,b"1024"=>1024,_=>return Err(())};
        } else {
            if explicit_format{return Err(());}explicit_format=true;
            format=if rest[..end].eq_ignore_ascii_case(b"png"){Format::Png}
                else if rest[..end].eq_ignore_ascii_case(b"bmp"){Format::Bmp}else{return Err(());};
        }
        prompt=rest[end..].trim_ascii();if prompt.is_empty(){return Err(());}
    }
    for _ in 0..2 {
        let mut text=prompt;
        while text.last().is_some_and(|b|matches!(b,b'.'|b'!'|b'?')) {text=text[..text.len()-1].trim_ascii_end();}
        let mut matched=false;
        for (suffix,requested_size,requested_format) in [
            (b"at full resolution".as_slice(),1024,None),(b"in full resolution",1024,None),
            (b"at high resolution",1024,None),(b"at 1024x1024",1024,None),(b"at 1024 x 1024",1024,None),
            (b"at 512x512",512,None),(b"at 512 x 512",512,None),
            (b"as PNG",0,Some(Format::Png)),(b"as a PNG",0,Some(Format::Png)),(b"in PNG format",0,Some(Format::Png)),
            (b"as BMP",0,Some(Format::Bmp)),(b"as a BMP",0,Some(Format::Bmp)),(b"in BMP format",0,Some(Format::Bmp))] {
            if let Some(start)=text.len().checked_sub(suffix.len()) {
                if start>0&&text[start-1].is_ascii_whitespace()&&text[start..].eq_ignore_ascii_case(suffix) {
                    if let Some(value)=requested_format {if explicit_format&&format!=value{return Err(());}format=value;explicit_format=true;}
                    else {if explicit_size&&size!=requested_size{return Err(());}size=requested_size;explicit_size=true;}
                    prompt=text[..start].trim_ascii_end();matched=true;break;
                }
            }
        }
        if !matched {break;}
    }
    let full=[b"full-resolution image".as_slice(),b"full resolution image",b"high-resolution image",b"high resolution image"]
        .iter().any(|phrase|prompt.windows(phrase.len()).any(|window|window.eq_ignore_ascii_case(phrase)));
    if full&&!explicit_size {size=1024;}
    if prompt.is_empty(){return Err(());}Ok(Options{size,format,prompt})
}
#[cfg(test)]
mod tests {
    use super::*;
    // ------------------------=
    // FUNC: sizes_preserve_subject_and_reject_invalid_options
    // DESC: Verifies the actual size and exact bytes sent to the native image service for default, voice-style and CLI requests.
    // ------------------=
    #[test]
    fn sizes_preserve_subject_and_reject_invalid_options() {
        for input in [b"A cat riding a horse.".as_slice(),b"An image of 1024 cats",b"A high mountain"] {
            assert_eq!(resolve(input),Ok(Options{format:Format::Png,size:1024,prompt:input}));
        }
        for input in [b"cat at full resolution".as_slice(),b"cat IN FULL RESOLUTION!",b"cat at high resolution",b"cat at 1024x1024",b"--size 1024 cat",b"--size=1024 cat"] {
            assert_eq!(resolve(input),Ok(Options{format:Format::Png,size:1024,prompt:b"cat"}));
        }
        for input in [b"cat at 512x512".as_slice(),b"--size 512 cat",b"--size=512 cat"] {
            assert_eq!(resolve(input),Ok(Options{format:Format::Png,size:512,prompt:b"cat"}));
        }
        let unicode="A café at full resolution".as_bytes();assert_eq!(resolve(unicode).unwrap().prompt,"A café".as_bytes());
        assert_eq!(resolve(b"Create a full-resolution image of a cat").unwrap().size,1024);
        for input in [b"".as_slice(),b"--size",b"--size 2048 cat",b"--size 1024",b"--size=512 ",b"--size 512x512 cat"] {assert!(resolve(input).is_err());}
        assert!(resolve(&[b'x';4097]).is_err());
    }
    // ------------------------=
    // FUNC: formats_preserve_subject_and_combine_with_size
    // DESC: Verifies default PNG, explicit BMP, option ordering and rejection of unknown or contradictory CLI formats.
    // ------------------=
    #[test]
    fn formats_preserve_subject_and_combine_with_size() {
        for input in [b"--format bmp --size 1024 cat".as_slice(),b"--size=1024 --format=BMP cat",b"cat at full resolution as BMP",b"cat as BMP at full resolution"] {
            assert_eq!(resolve(input),Ok(Options{size:1024,format:Format::Bmp,prompt:b"cat"}));
        }
        assert_eq!(resolve(b"cat in PNG format!"),Ok(Options{size:1024,format:Format::Png,prompt:b"cat"}));
        assert_eq!(resolve(b"--size 512 cat as BMP"),Ok(Options{size:512,format:Format::Bmp,prompt:b"cat"}));
        for input in [b"--format jpg cat".as_slice(),b"--format png",b"--format png cat as BMP",b"--format png --format bmp cat"] {assert!(resolve(input).is_err());}
    }

}
