//! The horizontal modes' last step: turning a block over.

use crate::hevc::lanes;

/// Writes column `x` of the block at the start of `out` from row `x` of `from`.
#[inline(always)]
pub(super) fn turn_over<const N: usize>(from: &[[u16; N]; N], out: &mut [u16], st: usize) {
    if N == 4 {
        for (y, row) in out.chunks_mut(st).take(N).enumerate() {
            for (o, from) in row[..N].iter_mut().zip(from) {
                *o = from[y];
            }
        }
        return;
    }
    // Squares of eight by eight, each turned over in place.
    for y in (0..N).step_by(8) {
        for x in (0..N).step_by(8) {
            let square =
                core::array::from_fn(|i| from[x + i][y..].first_chunk().copied().unwrap_or([0; 8]));
            for (i, row) in lanes::transposed(square).iter().enumerate() {
                out[(y + i) * st + x..][..8].copy_from_slice(row);
            }
        }
    }
}
