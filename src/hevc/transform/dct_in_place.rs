//! The inverse transform in place, for the tests and the benchmarks.

use super::inverse_transform_into;
use crate::hevc::transform::extent::extent;

/// [`inverse_transform_into`] of `block` onto itself, its non-zero rectangle
/// searched for.
///
/// `block` is left untouched when `n` is not 4, 8, 16 or 32, when `tr_type` is
/// 1 and `n` is not 4, when `bit_depth` is outside 8..=16, or when `block` is
/// shorter than `n * n`.
pub fn inverse_transform(block: &mut [i32], n: usize, tr_type: u8, bit_depth: u8) {
    if n > 32 || block.len() < n * n {
        return;
    }
    let mut src = [0i32; 1024];
    src[..n * n].copy_from_slice(&block[..n * n]);
    let bounds = extent(&src, n);
    inverse_transform_into(&src, block, n, tr_type, bit_depth, bounds);
}
