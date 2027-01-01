//! Turning a square of samples over.

use super::{load_row, store_row};
use core::arch::wasm32::*;

/// The first and the second halves of `a` and `b`, 16 bits alternating.
#[inline(always)]
fn zip_16(a: v128, b: v128) -> [v128; 2] {
    [
        i16x8_shuffle::<0, 8, 1, 9, 2, 10, 3, 11>(a, b),
        i16x8_shuffle::<4, 12, 5, 13, 6, 14, 7, 15>(a, b),
    ]
}

/// The same for 32 bits.
#[inline(always)]
fn zip_32(a: v128, b: v128) -> [v128; 2] {
    [
        i32x4_shuffle::<0, 4, 1, 5>(a, b),
        i32x4_shuffle::<2, 6, 3, 7>(a, b),
    ]
}

/// The same for 64 bits.
#[inline(always)]
fn zip_64(a: v128, b: v128) -> [v128; 2] {
    [i64x2_shuffle::<0, 2>(a, b), i64x2_shuffle::<1, 3>(a, b)]
}

/// The square with its rows and columns exchanged.
#[inline(always)]
pub fn transposed(rows: [[u16; 8]; 8]) -> [[u16; 8]; 8] {
    let r = |i: usize| load_row(&rows[i]);
    let [a0, a1] = zip_16(r(0), r(1));
    let [b0, b1] = zip_16(r(2), r(3));
    let [c0, c1] = zip_16(r(4), r(5));
    let [d0, d1] = zip_16(r(6), r(7));
    let ([a0, a1], [a2, a3]) = (zip_32(a0, b0), zip_32(a1, b1));
    let ([c0, c1], [c2, c3]) = (zip_32(c0, d0), zip_32(c1, d1));
    let mut out = [[0; 8]; 8];
    for (two, (a, c)) in out
        .chunks_exact_mut(2)
        .zip([(a0, c0), (a1, c1), (a2, c2), (a3, c3)])
    {
        let [first, second] = zip_64(a, c);
        store_row(first, &mut two[0]);
        store_row(second, &mut two[1]);
    }
    out
}
