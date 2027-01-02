// ------------------------=
// FUNC: main
// DESC: Append the research adapter inside a private copy of the sealed module in Cargo's output tree.
// ------------------=
fn main() -> std::io::Result<()> {
    use std::{env, fs, path::PathBuf};
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let src = "../src/structure.rs";
    println!("cargo:rerun-if-changed={src}");
    let mut module = fs::read(src)?;
    module
        .extend_from_slice(b"\ninclude!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/review.rs\"));\n");
    fs::write(out.join("geometry.rs"), module)?;
    fs::write(out.join("module.rs"), b"mod geometry;\n")
}
