//! Lossy coding: 4:2:0 or monochrome, one quantised transform per coding unit.
//!
//! Each 16x16 coding tree block is coded either as one 16x16 coding unit or
//! as four 8x8 ones, whichever costs less in squared error plus `lambda`
//! times an estimate of the bins; a block that the single 16x16 unit
//! reproduces exactly is never split. A coding unit has one luma mode, picked
//! by SATD over planar, DC, nine angular modes and the most probable modes;
//! chroma takes the luma mode. The transform block is the coding unit.
//! Deblocking is left on, which costs the encoder nothing.

use super::cabac::Writer;
use super::cost::satd;
use super::lossy_tu::{BlockRefs, MAX, Outcome, code};
use super::modes::{Coded, candidates, write_chroma_dm, write_luma};
use super::pic::{Pic, Plane};
use super::residual::write_residual;
use crate::hevc::cabac::off;
use crate::hevc::decode::residual_ctx::scan_index;
use crate::hevc::filter::chroma_qp_from_luma;

/// `log2` of the coding tree block.
pub const CTB_LOG2: usize = 4;
/// `log2` of the largest transform block.
pub const MAX_TB_LOG2: usize = 4;

/// The modes every coding unit tries, besides its most probable ones.
const TRIED: [u8; 7] = [0, 1, 2, 10, 18, 26, 34];

/// The fixed inputs of one picture's lossy coding.
pub struct Lossy<'a> {
    pub src: &'a [Plane],
    pub qp: i32,
    qpc: i32,
    /// Lagrange multipliers for squared error and for SATD, in 1/256ths.
    lambda: u64,
    lambda_satd: u32,
}

impl<'a> Lossy<'a> {
    /// Settings for coding `src` at luma QP `qp`.
    pub fn new(src: &'a [Plane], qp: u8) -> Lossy<'a> {
        let lambda = lambda_256(i32::from(qp));
        Lossy {
            src,
            qp: i32::from(qp),
            qpc: chroma_qp_from_luma(i32::from(qp), 1),
            lambda,
            lambda_satd: (isqrt(lambda << 8)) as u32,
        }
    }
}

/// `0.57 * 2^((QP - 12) / 3)`, the conventional intra multiplier, times 256,
/// in integers: a power of two times one of the three cube roots of 2^0..2.
fn lambda_256(qp: i32) -> u64 {
    const ROOTS: [u64; 3] = [256, 323, 406]; // 2^(r/3), times 256
    let k = (qp - 12).div_euclid(3);
    let r = (qp - 12).rem_euclid(3) as usize;
    // 0.57 * 256 = 146; times the root, which carries another 256.
    let v = 146 * ROOTS[r];
    let v = if k >= 0 { v << k } else { v >> (-k) };
    (v >> 8).max(1)
}

/// The integer square root of `v`.
fn isqrt(v: u64) -> u64 {
    if v < 2 {
        return v;
    }
    let mut x = v;
    let mut y = x.div_ceil(2);
    while y < x {
        x = y;
        y = (x + v / x) / 2;
    }
    x
}

/// A coding unit, decided and reconstructed, waiting to be written.
struct Unit {
    log2: usize,
    mode: u8,
    coded: Coded,
    levels: [[i32; MAX]; 3],
    cbf: [bool; 3],
    cost: u64,
}

/// Codes the coding tree block at `(x0, y0)`.
pub fn ctu(w: &mut Writer, pic: &mut Pic, l: &Lossy<'_>, x0: usize, y0: usize) {
    if x0 + 16 > pic.width || y0 + 16 > pic.height {
        for (dx, dy) in [(0, 0), (8, 0), (0, 8), (8, 8)] {
            if x0 + dx < pic.width && y0 + dy < pic.height {
                let u = unit(pic, l, x0 + dx, y0 + dy, 3);
                pic.set_depth(x0 + dx, y0 + dy, 8, 1);
                write_unit(w, pic, &u);
            }
        }
        return;
    }
    let before = pic.snapshot(x0, y0, 16);
    let whole = unit(pic, l, x0, y0, 4);
    let exact = whole.cost == 0;
    let mut split: Option<[Unit; 4]> = None;
    if !exact {
        let after = pic.snapshot(x0, y0, 16);
        pic.restore(&before);
        let quarters =
            [(0, 0), (8, 0), (0, 8), (8, 8)].map(|(dx, dy)| unit(pic, l, x0 + dx, y0 + dy, 3));
        let cost: u64 = quarters.iter().map(|u| u.cost).sum::<u64>() + 3 * l.lambda / 256;
        if cost < whole.cost {
            split = Some(quarters);
        } else {
            pic.restore(&after);
        }
    }
    let inc = [
        (x0 as isize - 1, y0 as isize),
        (x0 as isize, y0 as isize - 1),
    ]
    .iter()
    .filter(|&&(x, y)| pic.available(x, y) && pic.depth_at(x as usize, y as usize) > 0)
    .count();
    w.decision(off::SPLIT_CU + inc, u32::from(split.is_some()));
    match split {
        Some(quarters) => {
            pic.set_depth(x0, y0, 16, 1);
            for u in &quarters {
                write_unit(w, pic, u);
            }
        }
        None => {
            pic.set_depth(x0, y0, 16, 0);
            write_unit(w, pic, &whole);
        }
    }
}

/// Decides, codes and reconstructs the coding unit of `1 << log2` at `(x, y)`.
fn unit(pic: &mut Pic, l: &Lossy<'_>, x: usize, y: usize, log2: usize) -> Unit {
    let n = 1usize << log2;
    let cands = candidates(pic, x, y);
    let (mode, coded) = best_mode(pic, l, x, y, n, cands);
    let mut u = Unit {
        log2,
        mode,
        coded,
        levels: [[0; MAX]; 3],
        cbf: [false; 3],
        cost: 0,
    };
    let mut out = [Outcome::default(); 3];
    out[0] = code(pic, &l.src[0], 0, (x, y, n), mode, l.qp, &mut u.levels[0]);
    if pic.cat == 1 {
        for c in 1..3 {
            out[c] = code(
                pic,
                &l.src[c],
                c,
                (x / 2, y / 2, n / 2),
                mode,
                l.qpc,
                &mut u.levels[c],
            );
        }
    }
    pic.mark(x, y, n, mode);
    u.cbf = out.map(|o| o.cbf);
    let ssd: u64 = out.iter().map(|o| o.ssd).sum();
    let bits: u32 = out.iter().map(|o| o.bits).sum::<u32>() + coded.bits();
    u.cost = if ssd == 0 {
        0
    } else {
        ssd + ((u64::from(bits) * l.lambda) >> 8)
    };
    u
}

/// The luma mode of the `n`x`n` unit at `(x, y)` with the least SATD plus mode bins.
fn best_mode(
    pic: &Pic,
    l: &Lossy<'_>,
    x: usize,
    y: usize,
    n: usize,
    cands: [u8; 3],
) -> (u8, Coded) {
    let src = &l.src[0];
    let mut block = [0i32; MAX];
    for j in 0..n {
        for i in 0..n {
            block[j * n + i] = i32::from(src.data[(y + j) * src.width + x + i]);
        }
    }
    let mut pred = [0u16; MAX];
    let mut best = (u32::MAX, 1u8);
    let refs = BlockRefs::gather(pic, 0, x, y, n);
    for &mode in TRIED
        .iter()
        .chain(cands.iter().filter(|c| !TRIED.contains(c)))
    {
        refs.predict(mode, &mut pred);
        let bits = Coded::of(mode, cands).bits();
        let cost = satd(&block[..n * n], &pred[..n * n], n) + ((bits * l.lambda_satd) >> 8);
        if cost < best.0 {
            best = (cost, mode);
        }
    }
    (best.1, Coded::of(best.1, cands))
}

/// Writes one coding unit's syntax: its modes, transform tree and residuals.
fn write_unit(w: &mut Writer, pic: &Pic, u: &Unit) {
    if u.log2 == 3 {
        w.decision(off::PART_MODE, 1); // PART_2Nx2N
    }
    write_luma(w, &[u.coded]);
    let chroma = pic.cat == 1;
    if chroma {
        write_chroma_dm(w);
    }
    w.decision(off::SPLIT_TRANSFORM + 5 - u.log2, 0);
    if chroma {
        w.decision(off::CBF_CHROMA, u32::from(u.cbf[1]));
        w.decision(off::CBF_CHROMA, u32::from(u.cbf[2]));
    }
    w.decision(off::CBF_LUMA + 1, u32::from(u.cbf[0]));
    for c in 0..3 {
        if u.cbf[c] {
            let log2 = if c == 0 { u.log2 } else { u.log2 - 1 };
            write_residual(
                w,
                &u.levels[c],
                log2,
                c,
                scan_index(pic.cat, log2, c, u.mode),
            );
        }
    }
}
