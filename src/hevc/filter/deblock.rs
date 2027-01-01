//! Deblocking filter for intra-coded pictures, ITU-T H.265 clause 8.7.2.
//!
//! Every filtered edge of an intra-only picture has boundary strength 2, so the
//! derivation of clause 8.7.2.4 collapses to the constant [`BS`].

use super::FilterInfo;
use crate::hevc::picture::Picture;

#[path = "deblock_chroma.rs"]
mod chroma;
#[path = "deblock_luma.rs"]
mod luma;

use luma::luma_strip;

/// `beta'` of Table 8-12, indexed by `Q` in `0..=51`.
const BETA_TABLE: [i32; 52] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18,
    20, 22, 24, 26, 28, 30, 32, 34, 36, 38, 40, 42, 44, 46, 48, 50, 52, 54, 56, 58, 60, 62, 64,
];

/// `tc'` of Table 8-12, indexed by `Q` in `0..=53`.
const TC_TABLE: [i32; 54] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 3,
    3, 3, 3, 4, 4, 4, 5, 5, 6, 6, 7, 8, 9, 10, 11, 13, 14, 16, 18, 20, 22, 24,
];

/// Boundary strength of every filtered edge of an intra-only picture.
const BS: i32 = 2;

/// `Clip3(lo, hi, v)` of clause 5.8, with no panicking path.
#[inline]
pub(super) fn clip3(lo: i32, hi: i32, v: i32) -> i32 {
    v.max(lo).min(hi)
}

/// Applies the in-loop deblocking filter of clause 8.7.2 to `pic` in place.
///
/// The clause filters every vertical edge of the picture before any
/// horizontal edge, so the horizontal pass reads samples the vertical pass
/// already modified. Each plane is filtered here one strip of eight rows at a
/// time instead, while the strip is still in the cache: the vertical edges
/// crossing the strip, then the horizontal edge on top of it. That gives the
/// same samples. The horizontal edge reads and writes at most four rows on
/// either side of it, all of them in this strip or the one before, whose
/// vertical edges are filtered by then; and the vertical edges of a strip
/// read and write that strip only, which no horizontal edge before it
/// reaches.
pub fn deblock(pic: &mut Picture, info: &FilterInfo) {
    for by in 0..pic.min8_h {
        luma_strip(pic, info, true, by);
        luma_strip(pic, info, false, by);
    }
    for strip in 0..chroma::strips(pic) {
        chroma::strip(pic, info, true, strip);
        chroma::strip(pic, info, false, strip);
    }
}

#[cfg(test)]
#[path = "deblock_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "deblock_lines_tests.rs"]
mod lines_tests;

#[cfg(test)]
#[path = "deblock_strip_tests.rs"]
mod strip_tests;
