//! Lossless coding: every coding unit with `cu_transquant_bypass_flag`.
//!
//! Each 16x16 coding tree block splits into four 8x8 coding units, and each
//! of those into four 4x4 prediction blocks (`PART_NxN`), so every block is
//! predicted from samples at most four away. The residual is the source minus
//! the prediction, coded as it is: no transform, no quantisation, and so no
//! loss. In 4:4:4 the chroma blocks reuse the luma mode (`intra_chroma_pred_mode`
//! 4), which suits RGB coded as G, B, R, whose planes share their edges.

use super::cabac::Writer;
use super::modes::{Coded, candidates, write_chroma_dm, write_luma};
use super::pic::Pic;
use super::residual::write_residual;
use crate::hevc::cabac::off;
use crate::hevc::decode::residual_ctx::scan_index;
use crate::hevc::intra::{Refs, predict};

/// `log2` of the coding tree block.
pub const CTB_LOG2: usize = 4;

/// The modes tried for each 4x4 block: planar, DC, horizontal, vertical and
/// the two diagonals either side of them.
const TRIED: [u8; 6] = [0, 1, 10, 26, 18, 34];

/// One 4x4 prediction block, decided: its mode and the residual of each component.
struct Block {
    mode: u8,
    coded: Coded,
    resid: [[i32; 16]; 3],
    cbf: [bool; 3],
}

/// Codes the coding tree block at `(x0, y0)`.
pub fn ctu(w: &mut Writer, pic: &mut Pic, x0: usize, y0: usize) {
    if x0 + 16 <= pic.width && y0 + 16 <= pic.height {
        // Every coding unit is 8x8, one level down: a neighbour, where there is one, is deeper.
        let inc = usize::from(pic.available(x0 as isize - 1, y0 as isize))
            + usize::from(pic.available(x0 as isize, y0 as isize - 1));
        w.decision(off::SPLIT_CU + inc, 1);
    }
    for (dx, dy) in [(0, 0), (8, 0), (0, 8), (8, 8)] {
        let (x, y) = (x0 + dx, y0 + dy);
        if x < pic.width && y < pic.height {
            cu(w, pic, x, y);
        }
    }
}

/// Decides and codes one 8x8 coding unit.
fn cu(w: &mut Writer, pic: &mut Pic, x0: usize, y0: usize) {
    let comps = if pic.cat == 0 { 1 } else { 3 };
    let mut blocks: [Option<Block>; 4] = [None, None, None, None];
    for (k, slot) in blocks.iter_mut().enumerate() {
        let (x, y) = (x0 + (k & 1) * 4, y0 + (k >> 1) * 4);
        let b = decide(pic, x, y, comps);
        pic.mark(x, y, 4, b.mode);
        *slot = Some(b);
    }
    let blocks = blocks.map(|b| b.unwrap_or_else(empty));
    w.decision(off::TQ_BYPASS, 1);
    w.decision(off::PART_MODE, 0); // PART_NxN
    write_luma(w, &blocks.each_ref().map(|b| b.coded));
    if comps == 3 {
        for _ in 0..4 {
            write_chroma_dm(w);
        }
        for c in 1..3 {
            w.decision(off::CBF_CHROMA, u32::from(blocks.iter().any(|b| b.cbf[c])));
        }
    }
    let cat = pic.cat;
    for b in &blocks {
        if comps == 3 {
            for c in 1..3 {
                if blocks.iter().any(|b| b.cbf[c]) {
                    w.decision(off::CBF_CHROMA + 1, u32::from(b.cbf[c]));
                }
            }
        }
        w.decision(off::CBF_LUMA, u32::from(b.cbf[0]));
        for c in 0..comps {
            if b.cbf[c] {
                write_residual(w, &b.resid[c], 2, c, scan_index(cat, 2, c, b.mode));
            }
        }
    }
}

fn empty() -> Block {
    Block {
        mode: 1,
        coded: Coded::Mpm(0),
        resid: [[0; 16]; 3],
        cbf: [false; 3],
    }
}

/// Picks the mode of the 4x4 block at `(x, y)` by the sum of absolute
/// residuals over every component, plus the bins the mode itself costs.
fn decide(pic: &Pic, x: usize, y: usize, comps: usize) -> Block {
    let cands = candidates(pic, x, y);
    let mut refs = [Refs::new(4), Refs::new(4), Refs::new(4)];
    for (c, r) in refs.iter_mut().enumerate().take(comps) {
        pic.refs(c, x, y, 4, r);
    }
    let mut src = [[0i32; 16]; 3];
    for (c, s) in src.iter_mut().enumerate().take(comps) {
        let p = &pic.planes[c];
        for j in 0..4 {
            for i in 0..4 {
                s[j * 4 + i] = i32::from(p.data[(y + j) * p.width + x + i]);
            }
        }
    }
    let mut best = empty();
    let mut best_cost = u32::MAX;
    let mut pred = [0u16; 16];
    for &mode in &TRIED {
        let coded = Coded::of(mode, cands);
        let mut cost = 4 * coded.bits();
        let mut resid = [[0i32; 16]; 3];
        for c in 0..comps {
            predict(&refs[c], mode, c, 8, &mut pred, 4);
            for ((r, &s), &p) in resid[c].iter_mut().zip(&src[c]).zip(&pred) {
                *r = s - i32::from(p);
                cost += r.unsigned_abs();
            }
        }
        if cost < best_cost {
            best_cost = cost;
            let cbf = resid.map(|r| r.iter().any(|&v| v != 0));
            best = Block {
                mode,
                coded,
                resid,
                cbf,
            };
        }
    }
    best
}
