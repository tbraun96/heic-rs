//! `residual_coding()` (clause 7.3.8.11), written: the mirror image of the
//! decoder's parser, sharing its context derivations.

use super::cabac::Writer;
use crate::hevc::cabac::off;
use crate::hevc::decode::residual_ctx::{SigCtx, last_ctx};
use crate::hevc::scan::{SUB_RASTER, scan_order, sub_scan};

/// Writes the residual of one `n`x`n` block whose levels are `c`, in raster
/// order (`c[y * n + x]`). The block must have at least one non-zero level.
///
/// Sign data hiding and transform skip are never used, so neither is coded.
pub fn write_residual(w: &mut Writer, c: &[i32], log2: usize, c_idx: usize, scan_idx: usize) {
    match log2 {
        2 => write_n::<16>(w, c, log2, c_idx, scan_idx),
        3 => write_n::<64>(w, c, log2, c_idx, scan_idx),
        4 => write_n::<256>(w, c, log2, c_idx, scan_idx),
        _ => write_n::<1024>(w, c, log2, c_idx, scan_idx),
    }
}

/// [`write_residual`] for a block of `L` levels, so that the scratch is no larger than the block.
fn write_n<const L: usize>(w: &mut Writer, c: &[i32], log2: usize, c_idx: usize, scan_idx: usize) {
    let n = 1usize << log2;
    let sb_log2 = log2 - 2;
    let sb_n = 1usize << sb_log2;
    let sb_scan = scan_order(sb_log2, scan_idx);
    let pos_scan = sub_scan(scan_idx);
    let num_sb = sb_n * sb_n;
    // Levels in scan order, sixteen to a sub-block, and which of them are non-zero.
    let mut sc = [0i32; L];
    let mut nz = [0u16; 64];
    let mut last_sb = 0usize;
    for i in 0..num_sb {
        let (bx, by) = (sb_scan[i][0] as usize * 4, sb_scan[i][1] as usize * 4);
        let mut mask = 0u16;
        for m in 0..16 {
            let v = c[(by + pos_scan[m][1] as usize) * n + bx + pos_scan[m][0] as usize];
            sc[i * 16 + m] = v;
            mask |= u16::from(v != 0) << m;
        }
        nz[i] = mask;
        if mask != 0 {
            last_sb = i;
        }
    }
    let last_pos = 15 - nz[last_sb].leading_zeros() as usize;
    let mut ax = sb_scan[last_sb][0] as usize * 4 + pos_scan[last_pos][0] as usize;
    let mut ay = sb_scan[last_sb][1] as usize * 4 + pos_scan[last_pos][1] as usize;
    if scan_idx == 2 {
        core::mem::swap(&mut ax, &mut ay);
    }
    write_last(w, ax, ay, log2, c_idx);

    let mut csbf = [0u8; 64];
    let raster = &SUB_RASTER[scan_idx];
    let mut c1 = 1i32;
    for i in (0..=last_sb).rev() {
        let (xs, ys) = (sb_scan[i][0] as usize, sb_scan[i][1] as usize);
        let mut infer_dc = false;
        let coded = if i < last_sb && i > 0 {
            let mut ctx = 0usize;
            if xs + 1 < sb_n {
                ctx += csbf[ys * sb_n + xs + 1] as usize;
            }
            if ys + 1 < sb_n {
                ctx += csbf[(ys + 1) * sb_n + xs] as usize;
            }
            let coded = nz[i] != 0;
            w.decision(
                off::CSBF + ctx.min(1) + if c_idx > 0 { 2 } else { 0 },
                u32::from(coded),
            );
            infer_dc = true;
            coded
        } else {
            true
        };
        csbf[ys * sb_n + xs] = u8::from(coded);
        if !coded {
            continue;
        }
        let sig = SigCtx::new(&csbf, log2, c_idx, xs, ys, sb_n, scan_idx, false);
        let mut pos = [0u8; 16];
        let mut num = 0usize;
        let mut first = 16usize;
        if i == last_sb {
            pos[0] = last_pos as u8;
            num = 1;
            first = last_pos;
        }
        for m in (0..first).rev() {
            let significant = (nz[i] >> m) & 1 != 0;
            if m > 0 || !infer_dc {
                w.decision(
                    off::SIG + sig.at(m, raster[m] as usize),
                    u32::from(significant),
                );
                if significant {
                    infer_dc = false;
                }
            }
            if significant {
                pos[num] = m as u8;
                num += 1;
            }
        }
        write_levels(w, &sc[i * 16..i * 16 + 16], &pos[..num], i, c_idx, &mut c1);
    }
}

/// Writes `last_sig_coeff_x/y_prefix` and their suffixes.
fn write_last(w: &mut Writer, x: usize, y: usize, log2: usize, c_idx: usize) {
    let (ctx_offset, ctx_shift) = last_ctx(log2, c_idx);
    let c_max = (log2 << 1) - 1;
    let split = |v: usize| -> (usize, u32, usize) {
        if v < 4 {
            return (v, 0, 0);
        }
        let msb = usize::BITS - 1 - v.leading_zeros();
        let prefix = 2 * msb as usize + ((v >> (msb - 1)) & 1);
        let bits = msb - 1;
        (prefix, bits, v - (1usize << bits) * (2 + (prefix & 1)))
    };
    let px = split(x);
    let py = split(y);
    for (p, base) in [(px.0, off::LAST_X), (py.0, off::LAST_Y)] {
        for k in 0..p {
            w.decision(base + ctx_offset + (k >> ctx_shift), 1);
        }
        if p < c_max {
            w.decision(base + ctx_offset + (p >> ctx_shift), 0);
        }
    }
    for (_, bits, suffix) in [px, py] {
        if bits > 0 {
            w.bypass_bits(suffix as u32, bits);
        }
    }
}

/// Writes the greater1, greater2, sign and remainder bins of one sub-block.
fn write_levels(w: &mut Writer, sc: &[i32], sig: &[u8], i: usize, c_idx: usize, c1: &mut i32) {
    let mut ctx_set = if i > 0 && c_idx == 0 { 2 } else { 0 };
    if *c1 == 0 {
        ctx_set += 1;
    }
    *c1 = 1;
    let num = sig.len();
    let base = off::GT1 + ctx_set * 4 + if c_idx > 0 { 16 } else { 0 };
    let mut abs = [0u32; 16];
    let mut signs = 0u32;
    for (k, &m) in sig.iter().enumerate() {
        let v = sc[m as usize];
        abs[k] = v.unsigned_abs();
        signs = (signs << 1) | u32::from(v < 0);
    }
    let mut last_gt1 = usize::MAX;
    for (k, &a) in abs.iter().enumerate().take(num.min(8)) {
        let bin = a > 1;
        w.decision(base + (*c1).min(3) as usize, u32::from(bin));
        if bin {
            *c1 = 0;
            if last_gt1 == usize::MAX {
                last_gt1 = k;
            }
        } else if *c1 > 0 && *c1 < 3 {
            *c1 += 1;
        }
    }
    if last_gt1 != usize::MAX {
        let ctx = off::GT2 + ctx_set + if c_idx > 0 { 4 } else { 0 };
        w.decision(ctx, u32::from(abs[last_gt1] > 2));
    }
    w.bypass_bits(signs, num as u32);
    let mut rice = 0u32;
    for (k, &level) in abs.iter().enumerate().take(num) {
        let (base_level, threshold) = if k < 8 {
            let gt1 = u32::from(level > 1);
            if k == last_gt1 {
                (2 + u32::from(level > 2), 3)
            } else {
                (1 + gt1, 2)
            }
        } else {
            (1, 1)
        };
        if base_level == threshold {
            write_remaining(w, level - base_level, rice);
        }
        if level > 3 << rice {
            rice = (rice + 1).min(4);
        }
    }
}

/// Writes `coeff_abs_level_remaining` with Rice parameter `rice` (clause 9.3.3.11).
#[inline]
fn write_remaining(w: &mut Writer, value: u32, rice: u32) {
    if value < 3 << rice {
        let prefix = value >> rice;
        // `prefix` ones and a zero, then the suffix: at most 4 + 4 bits.
        let code = ((((1u32 << prefix) - 1) << 1) << rice) | (value & ((1u32 << rice) - 1));
        w.bypass_bits(code, prefix + 1 + rice);
        return;
    }
    let mut extra = 0u32;
    while value >= ((1u32 << (extra + 1)) + 2) << rice {
        extra += 1;
    }
    let prefix = 3 + extra;
    let suffix = value - (((1u32 << extra) + 2) << rice);
    w.bypass_bits(((1u32 << prefix) - 1) << 1, prefix + 1);
    w.bypass_bits(suffix, extra + rice);
}
