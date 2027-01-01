//! Eight 16-bit or four 32-bit numbers worked on at once.
//!
//! The sample loops that the compiler does not vectorise well on its own are
//! written with these two types. On WebAssembly with `simd128` each operation
//! is one instruction; everywhere else it is a loop over an array, which the
//! compiler turns into whatever the target has. Both give the same numbers,
//! so the loops themselves exist once and every test covers them.

#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
mod wasm;
#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
pub use wasm::{Factors, I16x8, I32x4, Pairs, transposed};

#[cfg(not(all(target_arch = "wasm32", target_feature = "simd128")))]
mod portable;
#[cfg(all(test, not(all(target_arch = "wasm32", target_feature = "simd128"))))]
pub use portable::{Factors, I16x8, Pairs};
#[cfg(not(all(target_arch = "wasm32", target_feature = "simd128")))]
pub use portable::{I32x4, transposed};

#[cfg(test)]
mod tests;
