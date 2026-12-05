//! Native, allocation-free Qwen3 tensor primitives. No external inference runtime.
pub mod bonsai;
pub mod gguf;
pub mod metrics;
pub mod pump;
pub mod quant;
pub mod service;
pub mod tokenizer;
pub mod transformer;
pub mod workers;
