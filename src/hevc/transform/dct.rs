//! Inverse DCT-II / DST-VII and transform-skip residual derivation,
//! ITU-T H.265 clause 8.6.4.2 ("Transformation process for scaled transform
//! coefficients") and the final bit-depth shift of clause 8.6.2.
//!
//! Written from the specification text alone. No code, table layout or
//! butterfly schedule was taken from any existing decoder. The matrices
//! themselves are built in `matrix`, which is the only place the standard's
//! tabulated cosine appears.

#[path = "dct_matrix.rs"]
mod matrix;

#[cfg(test)]
pub(crate) use matrix::{DCT_MATRIX, DST_MATRIX};
pub(in crate::hevc) use matrix::{M4, M8, M16, M32, MDST};

use super::loops::{Sink, inverse};
use super::{Coeffs, SHIFT_1};

#[cfg(any(test, feature = "bench"))]
#[path = "dct_in_place.rs"]
mod in_place;
#[cfg(any(test, feature = "bench"))]
pub use in_place::inverse_transform;

/// Lowest bit depth this module accepts; below it `bdShift` would be undefined.
const MIN_BIT_DEPTH: u8 = 8;
/// Highest bit depth this module accepts (H.265 range extensions cap).
const MAX_BIT_DEPTH: u8 = 16;

/// `bdShift` of clause 8.6.2, or `None` when the bit depth is out of range.
const fn bd_shift_of(bit_depth: u8) -> Option<u32> {
    if bit_depth >= MIN_BIT_DEPTH && bit_depth <= MAX_BIT_DEPTH {
        Some(20 - bit_depth as u32)
    } else {
        None
    }
}

/// Inverse transforms the block of scaled coefficients `c` (clauses 8.6.4.2
/// and 8.6.2) and adds the residual to the prediction in `dst`, whose rows are
/// `stride` apart and which must hold the whole block.
///
/// `n` is 4, 8, 16 or 32, `dst7` selects the DST-VII of 4x4 luma blocks and
/// `bit_depth` is 8 to 16. `bounds` is `(rows, cols)`, a top-left rectangle
/// outside which every coefficient is zero.
pub fn add_inverse(
    c: &Coeffs,
    n: usize,
    dst7: bool,
    bit_depth: u8,
    bounds: (usize, usize),
    dst: &mut [u16],
    stride: usize,
) {
    let bd_shift = 20 - u32::from(bit_depth);
    if bounds == (1, 1) && !dst7 {
        // The first basis function is 64 throughout.
        let g = (i32::from(c[0]) * 64 + (1 << (SHIFT_1 - 1))) >> SHIFT_1;
        let r = (g * 64 + (1 << (bd_shift - 1))) >> bd_shift;
        add_each(n, bit_depth, dst, stride, |_| r);
        return;
    }
    #[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
    {
        let max = ((1u32 << bit_depth) - 1) as u16;
        let to = &mut super::stages::AddTo { dst, stride, max };
        super::stages::inverse(c, n, dst7, bd_shift, bounds, to);
    }
    #[cfg(not(all(target_arch = "wasm32", target_feature = "simd128")))]
    {
        let max = (1i32 << bit_depth) - 1;
        inverse(
            c,
            n,
            dst7,
            bd_shift,
            bounds,
            &mut AddTo { dst, stride, max },
        );
    }
}

/// Adds the residual to the samples of a block.
#[cfg(not(all(target_arch = "wasm32", target_feature = "simd128")))]
struct AddTo<'a> {
    dst: &'a mut [u16],
    stride: usize,
    max: i32,
}

#[cfg(not(all(target_arch = "wasm32", target_feature = "simd128")))]
impl Sink for AddTo<'_> {
    #[inline(always)]
    fn row<const N: usize>(&mut self, y: usize, r: &[i32; N]) {
        let max = self.max;
        if let Some(row) = self.dst[y * self.stride..].first_chunk_mut::<N>() {
            for (v, r) in row.iter_mut().zip(r) {
                *v = (i32::from(*v) + r).clamp(0, max) as u16;
            }
        }
    }
}

/// Stores the residual as it is.
struct StoreTo<'a>(&'a mut [i32]);

impl Sink for StoreTo<'_> {
    fn row<const N: usize>(&mut self, y: usize, r: &[i32; N]) {
        self.0[y * N..][..N].copy_from_slice(r);
    }
}

/// Applies the two-dimensional inverse transform (clause 8.6.4.2) followed by
/// the final `bdShift` of clause 8.6.2, from `src` into `dst`, so that the
/// decoder's coefficient buffer keeps its zeros.
///
/// `src` holds the scaled transform coefficients d[x][y] at `src[y * n + x]`
/// and `dst` receives the residual samples r[x][y]. `bounds` is `(rows, cols)`,
/// a top-left rectangle of `src` outside which every coefficient is zero.
/// `tr_type` is 0 for DCT-II and 1 for the 4x4 DST-VII. A coefficient outside
/// `coeffMin..=coeffMax`, which the scaling of clause 8.6.3 never gives, is
/// clipped to it first.
///
/// Nothing is written when either slice is shorter than `n * n`. When `n` is
/// not 4, 8, 16 or 32, `tr_type` is 1 and `n` is not 4, or `bit_depth` is
/// outside 8..=16, the first `n * n` entries of `src` are copied as they are.
pub fn inverse_transform_into(
    src: &[i32],
    dst: &mut [i32],
    n: usize,
    tr_type: u8,
    bit_depth: u8,
    bounds: (usize, usize),
) {
    if n > 32 || src.len() < n * n || dst.len() < n * n {
        return;
    }
    let Some(bd_shift) = bd_shift_of(bit_depth) else {
        dst[..n * n].copy_from_slice(&src[..n * n]);
        return;
    };
    let known = matches!((tr_type, n), (1, 4) | (0, 4 | 8 | 16 | 32));
    if !known {
        dst[..n * n].copy_from_slice(&src[..n * n]);
        return;
    }
    let mut c = [0i16; 1024];
    for (c, &v) in c.iter_mut().zip(&src[..n * n]) {
        *c = v.clamp(-32768, 32767) as i16;
    }
    inverse(&c, n, tr_type == 1, bd_shift, bounds, &mut StoreTo(dst));
}

/// Adds the residual of a block with `transform_skip_flag` (clause 8.6.2) to
/// the prediction in `dst`. `rotate` is `transform_skip_rotation_enabled_flag`,
/// always false for the Main profiles.
pub fn add_skipped(
    c: &Coeffs,
    n: usize,
    bit_depth: u8,
    rotate: bool,
    dst: &mut [u16],
    stride: usize,
) {
    let (ts_shift, bd_shift) = (5 + n.trailing_zeros(), 20 - u32::from(bit_depth));
    let round = 1i32 << (bd_shift - 1);
    add_each(n, bit_depth, dst, stride, |at| {
        // Reading d[n-1-x][n-1-y] into r[x][y] is a reversal of the block:
        // (n-1-y) * n + (n-1-x) == n * n - 1 - (y * n + x).
        let at = if rotate { n * n - 1 - at } else { at };
        ((i32::from(c[at]) << ts_shift) + round) >> bd_shift
    });
}

/// Adds the residual of a block with `cu_transquant_bypass_flag`, which is its
/// coefficient levels, to the prediction in `dst`. `rotate` is `rotateCoeffs`.
pub fn add_bypassed(
    c: &Coeffs,
    n: usize,
    bit_depth: u8,
    rotate: bool,
    dst: &mut [u16],
    stride: usize,
) {
    if rotate {
        add_each(n, bit_depth, dst, stride, |at| i32::from(c[n * n - 1 - at]));
    } else {
        add_each(n, bit_depth, dst, stride, |at| i32::from(c[at]));
    }
}

/// Adds `residual(y * n + x)` to every sample of a block.
fn add_each(
    n: usize,
    bit_depth: u8,
    dst: &mut [u16],
    stride: usize,
    residual: impl Fn(usize) -> i32,
) {
    let max = (1i32 << bit_depth) - 1;
    for (y, row) in dst.chunks_mut(stride).take(n).enumerate() {
        for (x, v) in row[..n].iter_mut().enumerate() {
            *v = (i32::from(*v) + residual(y * n + x)).clamp(0, max) as u16;
        }
    }
}

#[cfg(test)]
#[path = "dct_ref.rs"]
mod reference;

#[cfg(test)]
#[path = "dct_tests.rs"]
mod tests;
