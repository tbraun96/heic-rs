//! Which blocks around the one being decoded may be predicted from: the
//! availability process for z-scan order blocks (clause 6.4.1).
//!
//! The clause compares addresses in z-scan order over the whole picture, and
//! then slices and tiles. A block only ever asks about blocks beside it, which
//! are in its own coding tree block or in one that touches it. In the same
//! one, the order within a coding tree block decides; for the others the
//! answer is the same for every block, and is worked out once.

use super::geom::Geometry;
use crate::hevc::filter::FilterInfo;
use crate::hevc::ps::Sps;

/// The z-scan order of the 4x4 blocks of a 64x64 coding tree block, `[y][x]`.
static ORDER: [[u8; 16]; 16] = order();

const fn order() -> [[u8; 16]; 16] {
    let mut out = [[0u8; 16]; 16];
    let mut z = 0;
    while z < 256 {
        // Bit `i` of x is bit `2i` of the address, and of y bit `2i + 1`.
        let x = z & 1 | z >> 1 & 2 | z >> 2 & 4 | z >> 3 & 8;
        let y = z >> 1 & 1 | z >> 2 & 2 | z >> 3 & 4 | z >> 4 & 8;
        out[y][x] = z as u8;
        z += 1;
    }
    out
}

/// What is around one coding tree block.
#[derive(Clone, Copy, Debug, Default)]
pub struct Near {
    /// Position of the coding tree block, in coding tree blocks.
    x: usize,
    y: usize,
    log2: usize,
    width: usize,
    height: usize,
    /// Whether the coding tree blocks above it, from the left one to the right
    /// one, and the one on its left are available.
    above: [bool; 3],
    left: bool,
}

impl Near {
    /// Around the coding tree block at raster address `rs`, whose slice
    /// address is in `fi` already.
    pub fn new(sps: &Sps, geo: &Geometry, fi: &FilterInfo, rs: usize) -> Near {
        let (x, y) = (rs % geo.w_ctbs, rs / geo.w_ctbs);
        let ctb = |dx: isize, dy: isize| {
            let (Some(x), Some(y)) = (x.checked_add_signed(dx), y.checked_add_signed(dy)) else {
                return false;
            };
            let a = y * geo.w_ctbs + x;
            x < geo.w_ctbs
                && geo.rs_to_ts[a] < geo.rs_to_ts[rs]
                && geo.tile_id[a] == geo.tile_id[rs]
                && fi.slice_addr[a] == fi.slice_addr[rs]
        };
        Near {
            x,
            y,
            log2: geo.ctb_log2,
            width: sps.width,
            height: sps.height,
            above: [ctb(-1, -1), ctb(0, -1), ctb(1, -1)],
            left: ctb(-1, 0),
        }
    }

    /// True when the coding tree block above and to the right is available.
    pub fn above_right(&self) -> bool {
        self.above[2]
    }

    /// True when the block covering `(xn, yn)` is available for prediction
    /// from the block at `(xc, yc)` of this coding tree block. The two are at
    /// most one coding tree block apart. A position left of or above the
    /// picture is a wrapped negative number.
    #[inline(always)]
    pub fn available(&self, (xc, yc): (usize, usize), xn: usize, yn: usize) -> bool {
        if xn >= self.width || yn >= self.height {
            return false;
        }
        let (x, y) = (xn >> self.log2, yn >> self.log2);
        if y == self.y {
            if x != self.x {
                return x < self.x && self.left;
            }
            // Within one coding tree block of any size the order is that of
            // the same corner of the largest.
            let mask = (1 << self.log2) - 1;
            let z = |x: usize, y: usize| ORDER[((y & mask) >> 2) & 15][((x & mask) >> 2) & 15];
            return z(xn, yn) <= z(xc, yc);
        }
        y < self.y && self.above.get(x + 1 - self.x).is_some_and(|&a| a)
    }
}

#[cfg(test)]
#[path = "near_tests.rs"]
mod tests;
