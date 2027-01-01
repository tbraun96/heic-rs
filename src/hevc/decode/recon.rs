//! Block reconstruction: intra prediction plus the inverse-transformed residual.

use super::refs::gather_refs;
use super::state::Dec;
use crate::hevc::intra::{Refs, filter_refs, predict, smooths};
use crate::hevc::transform::{Coeffs, add_bypassed, add_inverse, add_skipped};

/// How the coefficients that residual coding left become a residual.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Residual {
    /// There is none: the block is its prediction.
    None,
    /// By the inverse transform, or as they are in a coding unit that
    /// bypasses transform and quantisation.
    Transformed,
    /// `transform_skip_flag` is set.
    Skipped,
}

/// Predicts one transform block in the picture and adds its residual.
///
/// `x` and `y` are in the coordinates of component `c_idx`.
pub fn reconstruct(
    d: &mut Dec<'_>,
    x: usize,
    y: usize,
    log2: usize,
    c_idx: usize,
    mode: u8,
    residual: Residual,
) {
    let n = 1usize << log2;
    let bd = if c_idx == 0 {
        d.sps.bit_depth_y
    } else {
        d.sps.bit_depth_c
    };
    let mut raw = Refs::new(n);
    gather_refs(d, x, y, n, c_idx, &mut raw);
    let refs = if smooths(n, mode, c_idx, d.cat, d.sps.intra_smoothing_disabled) {
        &filter_refs(
            &raw,
            mode,
            c_idx,
            bd,
            d.cat,
            d.sps.strong_intra_smoothing,
            d.sps.intra_smoothing_disabled,
        )
    } else {
        &raw
    };
    let plane = match c_idx {
        0 => &mut d.pic.y,
        1 => &mut d.pic.cb,
        _ => &mut d.pic.cr,
    };
    let how = Adding {
        residual,
        bypass: d.tq_bypass,
        rotate: d.sps.transform_skip_rotation && n == 4,
        dst7: c_idx == 0 && n == 4,
        bounds: d.coeff_bounds,
    };
    let stride = plane.stride;
    if x + n <= plane.width && y + n <= plane.height {
        let dst = &mut plane.data[y * stride + x..];
        predict(refs, mode, c_idx, bd, dst, stride);
        how.add(&mut d.coeffs, n, bd, dst, stride);
        return;
    }
    // The block is not wholly in the picture: work it out aside and copy what
    // is. One that starts right of or below the picture has nothing in it
    // (reported by s17sh70x2jfl031ag against 0.1.3).
    let mut aside = [0u16; 1024];
    predict(refs, mode, c_idx, bd, &mut aside, n);
    how.add(&mut d.coeffs, n, bd, &mut aside, n);
    let w = n.min(plane.width.saturating_sub(x));
    let h = n.min(plane.height.saturating_sub(y));
    if w > 0 {
        for (j, row) in aside.chunks_exact(n).take(h).enumerate() {
            plane.data[(y + j) * stride + x..][..w].copy_from_slice(&row[..w]);
        }
    }
}

/// The residual of one block: where it comes from.
struct Adding {
    residual: Residual,
    bypass: bool,
    rotate: bool,
    dst7: bool,
    bounds: (usize, usize),
}

impl Adding {
    /// Adds the residual to the `n`x`n` samples at the start of `dst` and
    /// clears the coefficients again.
    #[inline(always)]
    fn add(&self, c: &mut Coeffs, n: usize, bd: u8, dst: &mut [u16], stride: usize) {
        if self.residual == Residual::None {
            return;
        }
        if self.bypass {
            add_bypassed(c, n, bd, self.rotate, dst, stride);
        } else if self.residual == Residual::Skipped {
            add_skipped(c, n, bd, self.rotate, dst, stride);
        } else {
            add_inverse(c, n, self.dst7, bd, self.bounds, dst, stride);
        }
        // The rows the coefficients reach, whole.
        match self.bounds.0 * n {
            0..=16 => c[..16].fill(0),
            17..=32 => c[..32].fill(0),
            33..=64 => c[..64].fill(0),
            count => c[..count].fill(0),
        }
    }
}
