//! Shared output-size selection for authorized widget, agent and Console requests.
#[derive(Debug,PartialEq,Eq)]
pub struct Options<'a> {pub size:u32,pub prompt:&'a[u8]}
// ------------------------=
// FUNC: resolve
// DESC: Defaults to 512 pixels, accepts explicit 512/1024 CLI sizes or natural full-resolution requests, and preserves the subject bytes.
// ------------------=
pub fn resolve(input:&[u8])->Result<Options<'_>,()> {
    let input=input.trim_ascii();
    if input.is_empty() || input.len()>4096 {return Err(());}
    if let Some(rest)=input.strip_prefix(b"--size ").or_else(||input.strip_prefix(b"--size=")) {
        let rest=rest.trim_ascii_start();let end=rest.iter().position(u8::is_ascii_whitespace).ok_or(())?;
        let size=match &rest[..end] {b"512"=>512,b"1024"=>1024,_=>return Err(())};
        let prompt=rest[end..].trim_ascii();if prompt.is_empty(){return Err(());}
        return Ok(Options{size,prompt});
    }
    if input.starts_with(b"--size") {return Err(());}
    let mut text=input;
    while text.last().is_some_and(|b|matches!(b,b'.'|b'!'|b'?')) {text=text[..text.len()-1].trim_ascii_end();}
    for (suffix,size) in [(b"at full resolution".as_slice(),1024),(b"in full resolution",1024),
        (b"at high resolution",1024),(b"at 1024x1024",1024),(b"at 1024 x 1024",1024),
        (b"at 512x512",512),(b"at 512 x 512",512)] {
        if let Some(start)=text.len().checked_sub(suffix.len()) {
            if start>0 && text[start-1].is_ascii_whitespace() && text[start..].eq_ignore_ascii_case(suffix) {
                let prompt=text[..start].trim_ascii_end();if prompt.is_empty(){return Err(());}
                return Ok(Options{size,prompt});
            }
        }
    }
    let full=[b"full-resolution image".as_slice(),b"full resolution image",b"high-resolution image",b"high resolution image"]
        .iter().any(|phrase|input.windows(phrase.len()).any(|window|window.eq_ignore_ascii_case(phrase)));
    Ok(Options{size:if full{1024}else{512},prompt:input})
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
            assert_eq!(resolve(input),Ok(Options{size:512,prompt:input}));
        }
        for input in [b"cat at full resolution".as_slice(),b"cat IN FULL RESOLUTION!",b"cat at high resolution",b"cat at 1024x1024",b"--size 1024 cat",b"--size=1024 cat"] {
            assert_eq!(resolve(input),Ok(Options{size:1024,prompt:b"cat"}));
        }
        for input in [b"cat at 512x512".as_slice(),b"--size 512 cat",b"--size=512 cat"] {
            assert_eq!(resolve(input),Ok(Options{size:512,prompt:b"cat"}));
        }
        let unicode="A café at full resolution".as_bytes();assert_eq!(resolve(unicode).unwrap().prompt,"A café".as_bytes());
        assert_eq!(resolve(b"Create a full-resolution image of a cat").unwrap().size,1024);
        for input in [b"".as_slice(),b"--size",b"--size 2048 cat",b"--size 1024",b"--size=512 ",b"--size 512x512 cat"] {assert!(resolve(input).is_err());}
        assert!(resolve(&[b'x';4097]).is_err());
    }
}
