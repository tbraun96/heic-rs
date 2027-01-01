//! Scaling of transform coefficients (clause 8.6.3).

#[cfg(any(test, feature = "bench"))]
use super::extent::extent;

/// `levelScale[]` from clause 8.6.3.
pub const LEVEL_SCALE: [i64; 6] = [40, 45, 51, 57, 64, 72];

/// Smallest representable scaled coefficient, `CoeffMinY` / `CoeffMinC`.
pub const COEFF_MIN: i64 = -32768;
/// Largest representable scaled coefficient, `CoeffMaxY` / `CoeffMaxC`.
pub const COEFF_MAX: i64 = 32767;

/// Scales `levels` in place, turning `TransCoeffLevel` into `d[x][y]`.
///
/// `qp` is `Qp'Y` or `Qp'Cb` / `Qp'Cr`, `n` the transform block size and
/// `factors` the `ScalingFactor` block, or `None` for a flat factor of 16.
///
/// Only the rectangle that holds the non-zero levels is touched: a zero level
/// scales to `(0 + (1 << (bdShift - 1))) >> bdShift`, which is zero for every
/// `bdShift` in range, so the rest of the block is already its own result.
///
/// `levels` is left untouched when it is shorter than `n * n`, when `n` is
/// not a transform size, or when `factors` is present but shorter than `n * n`.
#[cfg(any(test, feature = "bench"))]
pub fn scale(levels: &mut [i32], n: usize, qp: i32, bit_depth: u8, factors: Option<&[u8]>) {
    if n == 0 || levels.len() < n * n {
        return;
    }
    let bounds = extent(levels, n);
    scale_within(levels, n, qp, bit_depth, factors, bounds);
}

/// The scaling of one transform block, settled up to the level and the factor.
#[derive(Clone, Copy)]
pub struct Scale<'a> {
    /// `levelScale[qP % 6] << (qP / 6)`, times the flat factor if there is one.
    mul: i64,
    round: i64,
    bd_shift: u32,
    factors: Option<&'a [u8]>,
}

impl<'a> Scale<'a> {
    /// For an `n` x `n` block, `n` being 4 to 32, at quantiser `qp` and a bit
    /// depth of 8 to 16.
    #[inline]
    pub fn new(n: usize, qp: i32, bit_depth: u8, factors: Option<&'a [u8]>) -> Scale<'a> {
        let qp = qp.max(0) as usize;
        let bd_shift = u32::from(bit_depth) + n.trailing_zeros() - 5;
        // m[x][y] is 16 for every coefficient without a list.
        let flat = if factors.is_none() { 16 } else { 1 };
        Scale {
            mul: (LEVEL_SCALE[qp % 6] * flat) << (qp / 6),
            round: 1i64 << (bd_shift - 1),
            bd_shift,
            factors,
        }
    }

    /// `d[x][y]` of the level at position `at` of the block.
    #[inline(always)]
    pub fn apply(&self, level: i32, at: usize) -> i32 {
        let m = match self.factors {
            Some(f) => i64::from(f.get(at).copied().unwrap_or(16)),
            None => 1,
        };
        let t = i64::from(level) * m * self.mul + self.round;
        (t >> self.bd_shift).clamp(COEFF_MIN, COEFF_MAX) as i32
    }
}

/// [`scale`] of the levels in the top-left `rows` x `cols` rectangle of the
/// block, `bounds`, outside which every level is zero.
pub fn scale_within(
    levels: &mut [i32],
    n: usize,
    qp: i32,
    bit_depth: u8,
    factors: Option<&[u8]>,
    (rows, cols): (usize, usize),
) {
    let count = n * n;
    if !matches!(n, 4 | 8 | 16 | 32)
        || !(4..=16).contains(&bit_depth)
        || levels.len() < count
        || factors.is_some_and(|f| f.len() < count)
    {
        return;
    }
    let scale = Scale::new(n, qp, bit_depth, factors);
    for (y, row) in levels.chunks_exact_mut(n).take(rows).enumerate() {
        for (x, v) in row.iter_mut().take(cols).enumerate() {
            *v = scale.apply(*v, y * n + x);
        }
    }
}

#[cfg(test)]
#[path = "dequant_tests.rs"]
mod tests;
