//! Orbit CPU inference. No allocator, host services, GPU, or external model runtime.
#![no_std]
pub mod anchors;
pub mod orbit;
pub mod specialist;
extern crate alloc;
pub mod dialogue;
pub mod general;
mod decimal;
pub mod horizon;
