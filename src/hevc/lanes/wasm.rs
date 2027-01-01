//! The lanes as WebAssembly vectors.

use core::arch::wasm32::*;
use core::ops::{Add, Sub};

/// Eight 16-bit lanes, signed unless an operation says otherwise.
#[derive(Clone, Copy)]
pub struct I16x8(v128);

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

impl I16x8 {
    #[inline(always)]
    pub fn load(v: &[i16; 8]) -> I16x8 {
        I16x8(i16x8(v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7]))
    }

    #[inline(always)]
    pub fn zero() -> I16x8 {
        I16x8(i16x8_splat(0))
    }

    /// Lanes 0 and 2, and 4 and 6; then 1 and 3, and 5 and 7.
    #[inline(always)]
    pub fn even_and_odd_factors(self) -> [Factors; 4] {
        I16x8(i16x8_shuffle::<0, 2, 4, 6, 1, 3, 5, 7>(self.0, self.0)).neighbour_factors()
    }

    /// Every lane with its neighbour: 0 and 1, 2 and 3, and so on.
    #[inline(always)]
    pub fn neighbour_factors(self) -> [Factors; 4] {
        [
            Factors(i32x4_shuffle::<0, 0, 0, 0>(self.0, self.0)),
            Factors(i32x4_shuffle::<1, 1, 1, 1>(self.0, self.0)),
            Factors(i32x4_shuffle::<2, 2, 2, 2>(self.0, self.0)),
            Factors(i32x4_shuffle::<3, 3, 3, 3>(self.0, self.0)),
        ]
    }
}

/// Two factors for [`Pairs::mul_add`], four times.
#[derive(Clone, Copy)]
pub struct Factors(v128);

impl Factors {
    #[inline(always)]
    pub fn new(a: i16, b: i16) -> Factors {
        Factors(i32x4_splat(i32::from(a) & 0xffff | i32::from(b) << 16))
    }
}

/// Four pairs of signed 16-bit numbers, side by side.
#[derive(Clone, Copy)]
pub struct Pairs(v128);

impl Pairs {
    /// The pairs `(a[i], b[i])`.
    pub const fn new(a: [i16; 4], b: [i16; 4]) -> Pairs {
        Pairs(i16x8(a[0], b[0], a[1], b[1], a[2], b[2], a[3], b[3]))
    }

    /// The pairs of the first four lanes of `a` and `b`, and of the last four.
    #[inline(always)]
    pub fn zip(a: I16x8, b: I16x8) -> [Pairs; 2] {
        [
            Pairs(i16x8_shuffle::<0, 8, 1, 9, 2, 10, 3, 11>(a.0, b.0)),
            Pairs(i16x8_shuffle::<4, 12, 5, 13, 6, 14, 7, 15>(a.0, b.0)),
        ]
    }

    /// The pairs of lanes `i` and `4 + i` of `v`.
    #[inline(always)]
    pub fn zip_halves(v: I16x8) -> Pairs {
        Pairs(i16x8_shuffle::<0, 4, 1, 5, 2, 6, 3, 7>(v.0, v.0))
    }

    /// `sum` plus, for every pair, its first number times the first factor and
    /// its second number times the second.
    #[inline(always)]
    pub fn mul_add(self, by: Factors, sum: I32x4) -> I32x4 {
        I32x4(i32x4_add(sum.0, i32x4_dot_i16x8(self.0, by.0)))
    }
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

    /// The lanes in reverse order.
    #[inline(always)]
    pub fn reverse(self) -> I32x4 {
        I32x4(i32x4_shuffle::<3, 2, 1, 0>(self.0, self.0))
    }

    /// The lanes of `self`, then those of `b`, clipped to 16 bits.
    #[inline(always)]
    pub fn narrow(self, b: I32x4) -> I16x8 {
        I16x8(i16x8_narrow_i32x4(self.0, b.0))
    }

    /// Adds `self` and `high` to the eight samples of `row`, clips the sums to
    /// `0..=max` and stores them back.
    #[inline(always)]
    pub fn add_to_row(self, high: I32x4, row: &mut [u16; 8], max: u16) {
        let v = load_row(row);
        let low = i32x4_add(u32x4_extend_low_u16x8(v), self.0);
        let high = i32x4_add(u32x4_extend_high_u16x8(v), high.0);
        store_row(
            u16x8_min(u16x8_narrow_i32x4(low, high), u16x8_splat(max)),
            row,
        );
    }

    /// [`Self::add_to_row`] for four samples.
    #[inline(always)]
    pub fn add_to_four(self, row: &mut [u16; 4], max: u16) {
        let [a, b, c, d] = *row;
        let four = u64::from(a) | u64::from(b) << 16 | u64::from(c) << 32 | u64::from(d) << 48;
        let sum = i32x4_add(u32x4_extend_low_u16x8(u64x2_splat(four)), self.0);
        let sum = u16x8_min(u16x8_narrow_i32x4(sum, sum), u16x8_splat(max));
        let four = u64x2_extract_lane::<0>(sum);
        *row = [
            four as u16,
            (four >> 16) as u16,
            (four >> 32) as u16,
            (four >> 48) as u16,
        ];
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
