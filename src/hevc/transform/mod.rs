//! Inverse transforms (clause 8.6.4).
mod dct;
mod loops;
#[cfg(any(test, all(target_arch = "wasm32", target_feature = "simd128")))]
mod stages;

/// The coefficients of one block: `d[x][y]` at `y * n + x`.
pub type Coeffs = [i16; 1024];

/// Right shift of the first stage (clause 8.6.4.2).
const SHIFT_1: u32 = 7;
#[cfg(feature = "bench")]
pub use dct::inverse_transform;
pub(in crate::hevc) use dct::{M4, M8, M16, M32, MDST};
pub use dct::{add_bypassed, add_inverse, add_skipped, inverse_transform_into};

mod dequant;
#[cfg(feature = "bench")]
pub use dequant::scale;
pub use dequant::{Scale, scale_within};

#[cfg(any(test, feature = "bench"))]
mod extent;
