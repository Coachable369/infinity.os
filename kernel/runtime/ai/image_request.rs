//! Fast path for explicit user image requests; ambiguous requests still use semantic routing.

// ------------------------=
// FUNC: explicit
// DESC: Recognizes leading image creation requests without matching quoted content, questions about images, or negated actions.
// ------------------=
pub fn explicit(input: &[u8]) -> bool {
    let mut normalized = [0u8; 4096];
    if input.len() > normalized.len() { return false; }
    let mut length = 0;
    for &byte in input.trim_ascii() {
        if byte.is_ascii_whitespace() {
            if length > 0 && normalized[length - 1] != b' ' {
                normalized[length] = b' '; length += 1;
            }
        } else { normalized[length] = byte.to_ascii_lowercase(); length += 1; }
    }
    let mut text = normalized[..length].trim_ascii();
    for _ in 0..3 {
        let prefixes: &[&[u8]] = &[b"please ", b"can you ", b"could you ", b"would you ",
            b"will you ", b"i would like to ", b"i'd like to ", b"i want you to ", b"i need you to ", b"i'd like you to ", b"i would like you to "];
        if let Some(prefix) = prefixes.iter().find(|p| text.starts_with(p)) { text = &text[prefix.len()..]; }
        else { break; }
    }
    let direct: &[&[u8]] = &[b"draw ", b"paint ", b"sketch ", b"illustrate "];
    if let Some(prefix) = direct.iter().find(|p| text.starts_with(p)) {
        let subject = text[prefix.len()..].trim_ascii();
        return !subject.is_empty() && ![b"up ".as_slice(), b"how ", b"why ", b"the code", b"the algorithm"]
            .iter().any(|prefix| subject.starts_with(prefix));
    }
    let verbs: &[&[u8]] = &[b"create ", b"generate ", b"make ", b"render ", b"design ", b"produce ",
        b"i want ", b"i need ", b"i'd like ", b"i would like ", b"i'd love ", b"i would love "];
    let Some(verb) = verbs.iter().find(|p| text.starts_with(p)) else { return false; };
    text = &text[verb.len()..];
    for prefix in [b"me ".as_slice(), b"a ", b"an ", b"some ", b"new "] {
        if text.starts_with(prefix) { text = &text[prefix.len()..]; }
    }
    // Only known visual modifiers may precede the noun; arbitrary instructions
    // and software verbs still go through the normal intent router.
    for _ in 0..4 {
        let modifiers: &[&[u8]] = &[b"realistic ", b"photorealistic ", b"3d ", b"2d ", b"ai ",
            b"full-resolution ", b"full resolution ", b"high-resolution ", b"high resolution ", b"digital ", b"cinematic ", b"watercolor ", b"colour ", b"color ", b"beautiful "];
        if let Some(prefix) = modifiers.iter().find(|prefix| text.starts_with(prefix)) { text = &text[prefix.len()..]; }
        else { break; }
    }
    let nouns: &[&[u8]] = &[b"images", b"pictures", b"photos", b"illustrations", b"drawings", b"image", b"picture", b"photo", b"photograph", b"illustration",
        b"artwork", b"portrait", b"wallpaper", b"logo", b"painting", b"drawing", b"sketch"];
    nouns.iter().any(|noun| {
        if !text.starts_with(noun) || !text.get(noun.len()).is_some_and(|b| matches!(b, b' ' | b':')) { return false; }
        let subject = text[noun.len()+1..].trim_ascii();
        !subject.is_empty() && ![b"editor".as_slice(), b"viewer", b"generator", b"app", b"application", b"tool"]
            .iter().any(|word| subject == *word || subject.strip_prefix(*word).is_some_and(|tail| tail.starts_with(b" ")))
    })
}

#[cfg(test)]
mod tests {
    // ------------------------=
    // FUNC: direct_requests_preserve_intent_boundaries
    // DESC: Checks common phrasing and guards against explanations, negation, software requests and quoted instructions.
    // ------------------=
    #[test]
    fn direct_requests_preserve_intent_boundaries() {
        for input in ["Create an image of a cat riding a horse", "Create a full resolution image of a cat",
            "Generate a high-resolution image of a horse", "Could you please generate a picture of Mars?",
            "I'd like you to make me a photo of a lake", "I want an illustration of a forest",
            "DRAW a sunset", "Please paint a cobalt landscape", "Render a portrait of a robot",
            "Design a wallpaper for my desktop", "  Create\n an\timage of snow", "Sketch a cat",
            "Produce a photorealistic image of a horse", "I would like to generate an image of a cat riding a horse", "Generate some images of a lake", "Generate a cinematic 3D illustration of a city",
            "I'd love a digital picture of a forest", "Please illustrate a cat riding a horse"] {
            assert!(super::explicit(input.as_bytes()), "{input}");
        }
        for input in ["Don't create an image of a cat", "Please do not draw a cat", "How do I create an image?",
            "Write code to create an image", "Create an image editor", "Explain image generation",
            "Open a picture", "He said create an image of a cat", "Draw up a plan", "Create an application",
            "Illustrate how recursion works", "Create a digital image editor", "Generate a picture viewer"] {
            assert!(!super::explicit(input.as_bytes()), "{input}");
        }
    }
}
