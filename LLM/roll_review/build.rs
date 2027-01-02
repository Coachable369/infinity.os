// ------------------------=
// FUNC: main
// DESC: Specialize the sealed scalar seed loss in the build directory without changing the registered worker.
// ------------------=
fn main() -> std::io::Result<()> {
    use std::{env, fs, path::PathBuf};
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let src = "../src/structure.rs";
    let projection = "../src/perspective.rs";
    println!("cargo:rerun-if-changed={src}");
    println!("cargo:rerun-if-changed={projection}");
    let mut module = fs::read_to_string(src)?;
    let start = module
        .find("let mut starts = Vec::with_capacity(self.poses);")
        .expect("unknown seed search");
    let end = start
        + module[start..]
            .find("for &(_, mut cam) in starts")
            .expect("unknown refinement");
    module.replace_range(
        start..end,
        "let starts=leading_seeds(pts, mask, self.cameras);\n",
    );
    let source = fs::read_to_string(projection)?;
    println!("cargo:rerun-if-changed=rows.rs");
    let body = source
        .split_once("    let mut distances =")
        .expect("unknown loss")
        .0;
    assert!(body.contains("f: f32) -> f32 {"));
    let loss = body
        .lines()
        .skip(1)
        .collect::<Vec<_>>()
        .join("\n")
        .replacen("f: f32) -> f32 {", "f: f32, limit: f32) -> f32 {", 1);
    let rows = fs::read_to_string("rows.rs")?;
    module.push_str(&format!(
        "\nmod bounded {{\n{loss}\n{rows}\n    total\n}}\n}}\n"
    ));
    module.push_str(
        r#"
include!(concat!(env!("CARGO_MANIFEST_DIR"), "/../pose_review/review.rs"));
include!(concat!(env!("CARGO_MANIFEST_DIR"), "/seed.rs"));
include!(concat!(env!("CARGO_MANIFEST_DIR"), "/roll.rs"));
"#,
    );
    fs::write(out.join("original.rs"), module)?;
    fs::write(
        out.join("module.rs"),
        b"mod original; use original::adapter as geometry;\n",
    )
}
