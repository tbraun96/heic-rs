//! CABAC entropy decoding.

mod arith;
pub mod ctx;
#[cfg(any(test, feature = "bench"))]
pub mod encoder;
mod engine;
pub mod tables;

pub use arith::{Arith, PEEK};
pub use ctx::{NUM_CTX, off};
pub use engine::Cabac;
pub use engine::initial_contexts;

#[cfg(test)]
#[path = "engine_reference.rs"]
mod reference;
#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
