//! Residual coding syntax (clause 7.3.8.11) and its context derivations (9.3.4.2).

use super::recon::Residual;
use super::residual_ctx::{SigCtx, last_position, scan_index};
use super::residual_levels::{Block, decode_levels};
use super::state::Dec;
use crate::hevc::cabac::off;
use crate::hevc::error::{Error, Result};
use crate::hevc::scan::{scan_order, scan_pos};
use crate::hevc::transform::Scale;

/// Parses one `residual_coding()` into `d.coeffs`, scaled (clause 8.6.3)
/// unless the coding unit bypasses it.
pub fn residual_coding(
    d: &mut Dec<'_>,
    log2_size: usize,
    c_idx: usize,
    pred_mode: u8,
) -> Result<Residual> {
    let n = 1usize << log2_size;
    debug_assert!(d.coeffs.iter().all(|&c| c == 0), "coefficients left over");
    let chroma = c_idx > 0;
    let mut ts = false;
    if d.pps.transform_skip && !d.tq_bypass && log2_size <= d.pps.log2_max_transform_skip {
        let ctx = if chroma { off::TS_CHROMA } else { off::TS_LUMA };
        ts = d.cab.decision(ctx) != 0;
    }
    let scale = (!d.tq_bypass).then(|| {
        let (qp, depth) = if chroma {
            (d.qp_chroma(c_idx), d.sps.bit_depth_c)
        } else {
            (d.qp_luma(), d.sps.bit_depth_y)
        };
        Scale::new(n, qp, depth, d.factors(log2_size, c_idx, ts))
    });
    let scan_idx = scan_index(d.cat, log2_size, c_idx, pred_mode);
    // The registers of the arithmetic decoder, in locals for the whole block.
    let mut a = d.cab.arith;
    let ctx = &mut d.cab.ctx;
    let (mut last_x, mut last_y) = last_position(&mut a, ctx, log2_size, c_idx);
    if scan_idx == 2 {
        core::mem::swap(&mut last_x, &mut last_y);
    }
    if last_x >= n || last_y >= n {
        return Err(Error::InvalidData(
            "last significant coefficient outside block",
        ));
    }
    let sb_log2 = log2_size - 2;
    let sb_scan = scan_order(sb_log2, scan_idx);
    let last_sb = scan_pos(sb_log2, scan_idx, last_x >> 2, last_y >> 2);
    let last_pos = scan_pos(2, scan_idx, last_x & 3, last_y & 3);
    // `coded_sub_block_flag`: bit `x` of entry `y`. The ninth entry and bit
    // are the sub-blocks outside the transform block, which are never coded.
    let mut csbf = [0u16; 9];
    let flat = ts || d.tq_bypass;
    let mut block = Block {
        coeffs: &mut d.coeffs,
        stat_coeff: d
            .sps
            .persistent_rice
            .then_some(&mut d.stat_coeff[usize::from(chroma) * 2 + usize::from(flat)]),
        scale,
        hides_signs: d.pps.sign_data_hiding && !d.tq_bypass,
        chroma,
        log2_size,
        scan_idx,
        all_ones: true,
    };
    let (mut rows, mut cols) = (0, 0);
    for i in (0..=last_sb).rev() {
        let (xs, ys) = (
            usize::from(sb_scan[i][0] & 7),
            usize::from(sb_scan[i][1] & 7),
        );
        let right = usize::from((csbf[ys] >> (xs + 1)) & 1);
        let below = usize::from((csbf[ys + 1] >> xs) & 1);
        let inner = i < last_sb && i > 0;
        if inner && a.decision(&mut ctx[off::CSBF + (right | below) + 2 * usize::from(chroma)]) == 0
        {
            continue;
        }
        csbf[ys] |= 1 << xs;
        rows = rows.max(ys + 1);
        cols = cols.max(xs + 1);
        let sig = SigCtx::new(
            right | (below << 1),
            log2_size,
            chroma,
            xs + ys == 0,
            scan_idx,
            d.sps.transform_skip_context && flat,
        );
        // Significant scan positions of this sub-block, highest first.
        let mut pos = [0u8; 16];
        let (mut num, mut first) = (0usize, 16usize);
        if i == last_sb {
            pos[0] = last_pos as u8;
            (num, first) = (1, last_pos);
        }
        // The next position is stored in any case and counted when it is
        // significant, which is as good as random and so no branch.
        for m in (1..first).rev() {
            pos[num & 15] = m as u8;
            num += a.decision(&mut ctx[off::SIG + sig.at(m)]) as usize;
        }
        // The last one is inferred when the sub-block is coded for nothing else.
        if first > 0 {
            pos[num & 15] = 0;
            num += if inner && num == 0 {
                1
            } else {
                a.decision(&mut ctx[off::SIG + sig.at(0)]) as usize
            };
        }
        if num > 0 {
            decode_levels(&mut a, ctx, &mut block, &pos, num, i > 0, (xs, ys))?;
        }
    }
    d.cab.arith = a;
    d.coeff_bounds = if last_x + last_y == 0 {
        (1, 1)
    } else {
        (4 * rows, 4 * cols)
    };
    Ok(if ts {
        Residual::Skipped
    } else {
        Residual::Transformed
    })
}
