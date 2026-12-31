//! Orbit CPU inference. No allocator, host services, GPU, or external model runtime.
#![no_std]
pub mod anchors;
pub mod orbit;
pub mod specialist;
extern crate alloc;
mod decimal;
pub mod dialogue;
pub mod evidence;
pub mod general;
pub mod horizon;
pub mod relations;
mod trace;
mod transfer;
mod geometry;
