//! Turning a square of samples over.

use core::array::from_fn;

/// The square with its rows and columns exchanged.
#[inline(always)]
pub fn transposed(rows: [[u16; 8]; 8]) -> [[u16; 8]; 8] {
    from_fn(|y| from_fn(|x| rows[x][y]))
}
