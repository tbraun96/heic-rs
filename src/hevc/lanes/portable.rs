//! The lanes as arrays, for every target without its own version.

mod filter;
#[cfg(test)]
mod transform;
mod turn;

use core::array::from_fn;
use core::ops::{Add, Sub};
#[cfg(test)]
pub use transform::{Factors, I16x8, Pairs};

pub use turn::transposed;

/// Four signed 32-bit lanes.
#[derive(Clone, Copy)]
pub struct I32x4([i32; 4]);

impl I32x4 {
    #[inline(always)]
    pub fn splat(v: i32) -> I32x4 {
        I32x4([v; 4])
    }

    #[cfg(test)]
    pub fn to_array(self) -> [i32; 4] {
        self.0
    }

    /// Every lane shifted right arithmetically by `n`, below 32.
    #[inline(always)]
    pub fn shr(self, n: u32) -> I32x4 {
        I32x4(self.0.map(|v| v >> (n & 31)))
    }
}

impl Add for I32x4 {
    type Output = I32x4;
    #[inline(always)]
    fn add(self, b: I32x4) -> I32x4 {
        I32x4(from_fn(|i| self.0[i].wrapping_add(b.0[i])))
    }
}

impl Sub for I32x4 {
    type Output = I32x4;
    #[inline(always)]
    fn sub(self, b: I32x4) -> I32x4 {
        I32x4(from_fn(|i| self.0[i].wrapping_sub(b.0[i])))
    }
}
