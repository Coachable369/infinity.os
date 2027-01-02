//! Isolated CPU host worker. No write access to model or account state.
#![allow(dead_code)]
extern crate alloc;
#[path = "../src/ariaes.rs"]
mod ariaes;
#[path = "../src/perspective.rs"]
mod perspective;
#[path = "../src/spatial_transfer.rs"]
mod spatial_transfer;
#[path = "../src/vision.rs"]
mod vision;
#[path = "../src/walk.rs"]
mod walk;
include!(concat!(env!("OUT_DIR"), "/module.rs"));

use std::io::{self, Read, Write};

// ------------------------=
// FUNC: unpack
// DESC: Read one little-endian unsigned header field or reject a truncated artifact.
// ------------------=
fn unpack(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?) as usize)
}

// ------------------------=
// FUNC: structure
// DESC: Load the same indexed camera tables, rods and branches as the joint decoder.
// ------------------=
fn structure(bytes: &[u8]) -> Option<geometry::Structure<'_>> {
    if !bytes.starts_with(b"ORBR09\0\0") {
        return None;
    }
    let end = 16 + unpack(bytes, 12)?;
    let table = bytes.get(end..)?;
    if !table.starts_with(b"ORBR08\0\0") {
        return None;
    }
    let mut model = geometry::Structure::load(
        table.get(24..24 + unpack(table, 20)?)?,
        unpack(table, 8)?,
        unpack(table, 12)?,
        unpack(table, 16)?,
    )
    .ok()?;
    model.extend(&bytes[16..end]).ok()?;
    model.walk = Some(unpack(bytes, 8)?);
    model.joint = true;
    Some(model)
}

// ------------------------=
// FUNC: main
// DESC: Process a bounded batch of image pairs and emit baseline and review evidence.
// ------------------=
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = std::fs::read(std::env::args_os().nth(1).ok_or("missing model")?)?;
    let model = structure(&bytes).ok_or("unsupported geometry")?;
    let mut cache = geometry::Cache::default();
    let mut input = io::stdin().lock();
    let mut output = io::BufWriter::new(io::stdout().lock());
    let mut frames = Vec::new();
    input
        .by_ref()
        .take(16384 * 288 + 1)
        .read_to_end(&mut frames)?;
    if frames.len() % 288 != 0 || frames.iter().any(|v| *v > 3) {
        return Err("invalid frame".into());
    }
    for group in frames.as_chunks::<288>().0.chunks(32) {
        model.prepare(&mut cache, group);
        for pair in group {
            let row = model.review(&mut cache, pair[..144].try_into()?, pair[144..].try_into()?);
            for v in row {
                output.write_all(&v.to_le_bytes())?;
            }
        }
    }
    output.flush()?;
    Ok(())
}
