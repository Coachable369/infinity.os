//! Exercises production output options without a kernel or image model.
#![allow(dead_code)]
#[path="../kernel/runtime/ai/image_service.rs"] pub mod image_service;
mod runtime {pub mod ai {pub use crate::image_service;}}
#[path="../kernel/runtime/ai/image_generation/options.rs"] mod options;
