//! The operations of the deblocking filter.

use super::{I32x4, load_half, load_row, store_half, store_row};
use core::arch::wasm32::*;

impl I32x4 {
    /// Four samples.
    #[inline(always)]
    pub fn load_four(v: &[u16; 4]) -> I32x4 {
        I32x4(u32x4_extend_low_u16x8(load_half(v)))
    }

    /// The lanes as samples, which they have to be in the range of.
    #[inline(always)]
    pub fn store_four(self, v: &mut [u16; 4]) {
        store_half(u16x8_narrow_i32x4(self.0, self.0), v);
    }

    /// Column `j` of four rows of eight samples, for every `j`.
    #[inline(always)]
    pub fn columns(rows: [[u16; 8]; 4]) -> [I32x4; 8] {
        let [a, b, c, d] = [&rows[0], &rows[1], &rows[2], &rows[3]].map(load_row);
        let ab = i16x8_shuffle::<0, 8, 1, 9, 2, 10, 3, 11>(a, b);
        let cd = i16x8_shuffle::<0, 8, 1, 9, 2, 10, 3, 11>(c, d);
        let c01 = i32x4_shuffle::<0, 4, 1, 5>(ab, cd);
        let c23 = i32x4_shuffle::<2, 6, 3, 7>(ab, cd);
        let ab = i16x8_shuffle::<4, 12, 5, 13, 6, 14, 7, 15>(a, b);
        let cd = i16x8_shuffle::<4, 12, 5, 13, 6, 14, 7, 15>(c, d);
        let c45 = i32x4_shuffle::<0, 4, 1, 5>(ab, cd);
        let c67 = i32x4_shuffle::<2, 6, 3, 7>(ab, cd);
        let (low, high) = (u32x4_extend_low_u16x8, u32x4_extend_high_u16x8);
        [
            I32x4(low(c01)),
            I32x4(high(c01)),
            I32x4(low(c23)),
            I32x4(high(c23)),
            I32x4(low(c45)),
            I32x4(high(c45)),
            I32x4(low(c67)),
            I32x4(high(c67)),
        ]
    }

    /// The four rows of eight samples with the columns `c`.
    #[inline(always)]
    pub fn rows(c: [I32x4; 8]) -> [[u16; 8]; 4] {
        // Two columns, line by line.
        let two = |a: I32x4, b: I32x4| {
            let v = u16x8_narrow_i32x4(a.0, b.0);
            i16x8_shuffle::<0, 4, 1, 5, 2, 6, 3, 7>(v, v)
        };
        let (c01, c23) = (two(c[0], c[1]), two(c[2], c[3]));
        let (c45, c67) = (two(c[4], c[5]), two(c[6], c[7]));
        let (p01, q01) = (
            i32x4_shuffle::<0, 4, 1, 5>(c01, c23),
            i32x4_shuffle::<0, 4, 1, 5>(c45, c67),
        );
        let (p23, q23) = (
            i32x4_shuffle::<2, 6, 3, 7>(c01, c23),
            i32x4_shuffle::<2, 6, 3, 7>(c45, c67),
        );
        let mut rows = [[0; 8]; 4];
        store_row(i64x2_shuffle::<0, 2>(p01, q01), &mut rows[0]);
        store_row(i64x2_shuffle::<1, 3>(p01, q01), &mut rows[1]);
        store_row(i64x2_shuffle::<0, 2>(p23, q23), &mut rows[2]);
        store_row(i64x2_shuffle::<1, 3>(p23, q23), &mut rows[3]);
        rows
    }

    /// Lanes 0 and 3.
    #[inline(always)]
    pub fn ends(self) -> (i32, i32) {
        (
            i32x4_extract_lane::<0>(self.0),
            i32x4_extract_lane::<3>(self.0),
        )
    }

    #[inline(always)]
    pub fn abs(self) -> I32x4 {
        I32x4(i32x4_abs(self.0))
    }

    /// Every lane limited to the range from `low` to `high`.
    #[inline(always)]
    pub fn clip(self, low: I32x4, high: I32x4) -> I32x4 {
        I32x4(i32x4_min(i32x4_max(self.0, low.0), high.0))
    }

    /// The lane of `a` where that of `self` is below `limit`, else that of `b`.
    #[inline(always)]
    pub fn if_below(self, limit: I32x4, a: I32x4, b: I32x4) -> I32x4 {
        I32x4(v128_bitselect(a.0, b.0, i32x4_lt(self.0, limit.0)))
    }

    /// Column `j` of four rows of four samples, for every `j`.
    #[inline(always)]
    pub fn columns_4(rows: [[u16; 4]; 4]) -> [I32x4; 4] {
        let [a, b, c, d] = [&rows[0], &rows[1], &rows[2], &rows[3]].map(load_half);
        let ab = i16x8_shuffle::<0, 8, 1, 9, 2, 10, 3, 11>(a, b);
        let cd = i16x8_shuffle::<0, 8, 1, 9, 2, 10, 3, 11>(c, d);
        let c01 = i32x4_shuffle::<0, 4, 1, 5>(ab, cd);
        let c23 = i32x4_shuffle::<2, 6, 3, 7>(ab, cd);
        [
            I32x4(u32x4_extend_low_u16x8(c01)),
            I32x4(u32x4_extend_high_u16x8(c01)),
            I32x4(u32x4_extend_low_u16x8(c23)),
            I32x4(u32x4_extend_high_u16x8(c23)),
        ]
    }

    /// The four rows of two samples with the columns `self` and `b`.
    #[inline(always)]
    pub fn rows_2(self, b: I32x4) -> [[u16; 2]; 4] {
        let v = v128_or(self.0, i32x4_shl(b.0, 16));
        let two = |v: u32| [v as u16, (v >> 16) as u16];
        [
            two(u32x4_extract_lane::<0>(v)),
            two(u32x4_extract_lane::<1>(v)),
            two(u32x4_extract_lane::<2>(v)),
            two(u32x4_extract_lane::<3>(v)),
        ]
    }
}
