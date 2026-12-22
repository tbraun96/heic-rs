//! One transform block of the lossy encoder: predict, transform, quantise,
//! and reconstruct exactly as the decoder will.

use super::fwd::{forward, quantise};
use super::pic::{Pic, Plane};
use crate::hevc::intra::{Refs, filter_refs, predict, smooths};
use crate::hevc::transform::{inverse_transform_into, scale_within};

/// Samples in the largest block coded: 16x16.
pub const MAX: usize = 256;

/// What coding one block cost and left behind.
#[derive(Clone, Copy, Default)]
pub struct Outcome {
    /// Whether any level is non-zero: the block's coded block flag.
    pub cbf: bool,
    /// An estimate of the bins its levels take.
    pub bits: u32,
    /// Squared error of the reconstruction against the source.
    pub ssd: u64,
}

/// The reference samples of one block, as gathered and as smoothed: which of
/// the two a mode predicts from depends on the mode, but neither set does.
pub struct BlockRefs {
    raw: Refs,
    smoothed: Option<Refs>,
    c: usize,
    cat: u8,
}

impl BlockRefs {
    /// The references of the `n`x`n` block at `(x, y)` of component `c`, from
    /// the reconstruction so far.
    pub fn gather(pic: &Pic, c: usize, x: usize, y: usize, n: usize) -> BlockRefs {
        let mut raw = Refs::new(n);
        pic.refs(c, x, y, n, &mut raw);
        // Planar (mode 0) is smoothed for every size that smooths at all.
        let smoothed = smooths(n, 0, c, pic.cat, false)
            .then(|| filter_refs(&raw, 0, c, 8, pic.cat, false, false));
        BlockRefs {
            raw,
            smoothed,
            c,
            cat: pic.cat,
        }
    }

    /// The prediction of the block by `mode`, into `pred`.
    pub fn predict(&self, mode: u8, pred: &mut [u16]) {
        let refs = match &self.smoothed {
            Some(s) if smooths(self.raw.n, mode, self.c, self.cat, false) => s,
            _ => &self.raw,
        };
        predict(refs, mode, self.c, 8, pred, self.raw.n);
    }
}

/// Codes the block at `(x, y)` of component `c` with `mode` at `qp`: its
/// levels go to `levels` and its reconstruction into `pic`.
#[allow(clippy::too_many_arguments)]
pub fn code(
    pic: &mut Pic,
    src: &Plane,
    c: usize,
    (x, y, n): (usize, usize, usize),
    mode: u8,
    qp: i32,
    levels: &mut [i32],
) -> Outcome {
    let count = n * n;
    let mut pred = [0u16; MAX];
    BlockRefs::gather(pic, c, x, y, n).predict(mode, &mut pred);
    let mut resid = [0i32; MAX];
    for j in 0..n {
        let s = &src.data[(y + j) * src.width + x..(y + j) * src.width + x + n];
        for (i, &v) in s.iter().enumerate() {
            resid[j * n + i] = i32::from(v) - i32::from(pred[j * n + i]);
        }
    }
    let dst = c == 0 && n == 4;
    forward(&resid[..count], &mut levels[..count], n, dst);
    let (nz, sum) = quantise(&mut levels[..count], n, qp);
    let plane = &mut pic.planes[c];
    let stride = plane.width;
    let mut ssd = 0u64;
    if nz > 0 {
        let (mut rows, mut cols) = (0usize, 0usize);
        for (k, &l) in levels[..count].iter().enumerate() {
            if l != 0 {
                rows = rows.max(k / n + 1);
                cols = cols.max(k % n + 1);
            }
        }
        let mut deq = [0i32; MAX];
        deq[..count].copy_from_slice(&levels[..count]);
        scale_within(&mut deq[..count], n, qp, 8, None, (rows, cols));
        inverse_transform_into(
            &deq[..count],
            &mut resid[..count],
            n,
            u8::from(dst),
            8,
            (rows, cols),
        );
    } else {
        resid[..count].fill(0);
    }
    for j in 0..n {
        let row = (y + j) * stride + x;
        let srow = (y + j) * src.width + x;
        for i in 0..n {
            let v = (i32::from(pred[j * n + i]) + resid[j * n + i]).clamp(0, 255);
            plane.data[row + i] = v as u8;
            let e = i64::from(src.data[srow + i]) - i64::from(v);
            ssd += (e * e) as u64;
        }
    }
    Outcome {
        cbf: nz > 0,
        bits: if nz == 0 { 1 } else { 4 + 4 * nz + sum },
        ssd,
    }
}
