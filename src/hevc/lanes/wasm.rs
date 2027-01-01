//! The lanes as WebAssembly vectors.

mod filter;
mod transform;
mod turn;

use core::arch::wasm32::*;
use core::ops::{Add, Sub};
pub use transform::{Factors, I16x8, Pairs};

pub use turn::transposed;

/// Four signed 32-bit lanes.
#[derive(Clone, Copy)]
pub struct I32x4(v128);

/// Eight samples; the compiler makes one load of it.
#[inline(always)]
fn load_row(v: &[u16; 8]) -> v128 {
    u16x8(v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7])
}

/// Stores eight samples, as one instruction.
#[inline(always)]
fn store_row(v: v128, row: &mut [u16; 8]) {
    *row = [
        u16x8_extract_lane::<0>(v),
        u16x8_extract_lane::<1>(v),
        u16x8_extract_lane::<2>(v),
        u16x8_extract_lane::<3>(v),
        u16x8_extract_lane::<4>(v),
        u16x8_extract_lane::<5>(v),
        u16x8_extract_lane::<6>(v),
        u16x8_extract_lane::<7>(v),
    ];
}

/// Four samples in the lower half.
#[inline(always)]
fn load_half(v: &[u16; 4]) -> v128 {
    let [a, b, c, d] = v.map(u64::from);
    u64x2_splat(a | b << 16 | c << 32 | d << 48)
}

/// Stores the lower half.
#[inline(always)]
fn store_half(v: v128, row: &mut [u16; 4]) {
    let v = u64x2_extract_lane::<0>(v);
    *row = [
        v as u16,
        (v >> 16) as u16,
        (v >> 32) as u16,
        (v >> 48) as u16,
    ];
}

impl I32x4 {
    #[inline(always)]
    pub fn splat(v: i32) -> I32x4 {
        I32x4(i32x4_splat(v))
    }

    #[cfg(test)]
    pub fn to_array(self) -> [i32; 4] {
        [
            i32x4_extract_lane::<0>(self.0),
            i32x4_extract_lane::<1>(self.0),
            i32x4_extract_lane::<2>(self.0),
            i32x4_extract_lane::<3>(self.0),
        ]
    }

    /// Every lane shifted right arithmetically by `n`, below 32.
    #[inline(always)]
    pub fn shr(self, n: u32) -> I32x4 {
        I32x4(i32x4_shr(self.0, n))
    }
}

impl Add for I32x4 {
    type Output = I32x4;
    #[inline(always)]
    fn add(self, b: I32x4) -> I32x4 {
        I32x4(i32x4_add(self.0, b.0))
    }
}

impl Sub for I32x4 {
    type Output = I32x4;
    #[inline(always)]
    fn sub(self, b: I32x4) -> I32x4 {
        I32x4(i32x4_sub(self.0, b.0))
    }
}
