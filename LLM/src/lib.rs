//! Ariaes CPU inference. No allocator, host services, GPU, or external model runtime.
#![no_std]
pub mod anchors;
pub mod ariaes;
mod continuation;
mod vision;
mod meaning;
mod induction;
mod spatial_transfer;
mod composition;
mod concepts;
mod fluid;
mod structure;
mod walk;
mod perspective;
mod solid;
pub mod specialist;
extern crate alloc;
mod decimal;
pub mod dialogue;
pub mod evidence;
pub mod general;
mod geometry;
pub mod horizon;
mod quantity;
pub mod relations;
mod trace;
mod transfer;
