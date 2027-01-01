//! The chroma half of the deblocking filter, clause 8.7.2.5.5.
//!
//! Chroma is only ever filtered with the short two-tap form — there is no
//! strong filter and no `dE` derivation — so it shares nothing with the luma
//! path but the tables, which stay in the parent module.

use super::super::{FilterInfo, chroma_qp_from_luma};
use super::{BS, TC_TABLE, clip3};
use crate::hevc::lanes::I32x4;
use crate::hevc::picture::{Picture, edge};

/// Filters four lines across an edge in one chroma plane.
///
/// Sample `j` of line `i`, `j` from `p1` to `q1`, is at `i * stride + j` of
/// `data` for a vertical edge, `VER`, and at `j * stride + i` for a horizontal
/// one. `keep` says that the P and the Q side keep their values.
#[inline(always)]
fn lines<const VER: bool>(data: &mut [u16], stride: usize, tc: i32, max: i32, keep: (bool, bool)) {
    let row = |k: usize| data[k * stride..].first_chunk().copied().unwrap_or([0; 4]);
    let rows = [row(0), row(1), row(2), row(3)];
    let [p1, p0, q0, q1] = if VER {
        I32x4::columns_4(rows)
    } else {
        rows.map(|r| I32x4::load_four(&r))
    };
    let step = q0 - p0;
    let d = (step + step + step + step + p1 - q1 + I32x4::splat(4)).shr(3);
    let d = d.clip(I32x4::splat(-tc), I32x4::splat(tc));
    let (zero, max) = (I32x4::splat(0), I32x4::splat(max));
    let p = if keep.0 { p0 } else { (p0 + d).clip(zero, max) };
    let q = if keep.1 { q0 } else { (q0 - d).clip(zero, max) };
    if VER {
        for (i, two) in p.rows_2(q).iter().enumerate() {
            data[i * stride + 1..][..2].copy_from_slice(two);
        }
    } else {
        for (j, v) in [(1, p), (2, q)] {
            if let Some(row) = data[j * stride..].first_chunk_mut() {
                v.store_four(row);
            }
        }
    }
}

/// Filters one four-line chroma segment of both chroma planes: the one from
/// `(x, y)` down for a vertical edge, `VER`, or to the right for a horizontal
/// one.
fn segment<const VER: bool>(pic: &mut Picture, info: &FilterInfo, x: usize, y: usize) {
    let (qx, qy) = (x * info.sub_w, y * info.sub_h);
    let (px, py) = if VER { (qx - 1, qy) } else { (qx, qy - 1) };
    let qc = info.ctb_of(qx, qy);
    let Some(cf) = info.ctb.get(qc) else {
        return;
    };
    if cf.deblock_disabled || !info.may_cross(info.ctb_of(px, py), qc) {
        return;
    }
    let q = (qy >> 2) * pic.min4_w + (qx >> 2);
    let p = (py >> 2) * pic.min4_w + (px >> 2);
    let keep = (info.exempt(pic.cu_flags[p]), info.exempt(pic.cu_flags[q]));
    if keep == (true, true) {
        return;
    }
    let qpl = (i32::from(pic.qp_y[q]) + i32::from(pic.qp_y[p]) + 1) >> 1;
    let scale = 1i32 << info.bit_depth_c.saturating_sub(8);
    let max = (1i32 << info.bit_depth_c) - 1;
    let tc_offset = i32::from(cf.tc_offset_div2) << 1;
    for (plane, offset) in [
        (&mut pic.cb, info.chroma_qp_offsets[0]),
        (&mut pic.cr, info.chroma_qp_offsets[1]),
    ] {
        let qpc = chroma_qp_from_luma(qpl + offset, info.chroma_array_type);
        let qtc = clip3(0, 53, qpc + 2 * (BS - 1) + tc_offset);
        let tc = TC_TABLE[qtc as usize] * scale;
        if tc == 0 {
            continue;
        }
        let stride = plane.stride;
        let first = y * stride + x - if VER { 2 } else { 2 * stride };
        lines::<VER>(&mut plane.data[first..], stride, tc, max, keep);
    }
}

/// How many strips of eight chroma rows [`strip`] divides the picture into.
pub(super) fn strips(pic: &Picture) -> usize {
    pic.cb.height.div_ceil(8)
}

/// Filters the marked chroma edges of one direction in strip `strip` of eight
/// chroma rows: the vertical edges crossing it, or the horizontal edge on top
/// of it.
pub(super) fn strip(pic: &mut Picture, info: &FilterInfo, ver: bool, strip: usize) {
    if info.chroma_array_type == 0 || info.sub_w == 0 || info.sub_h == 0 {
        return;
    }
    let kind = if ver { edge::VER } else { edge::HOR };
    let (sw, sh) = (info.sub_w, info.sub_h);
    let (cw, ch) = (pic.cb.width, pic.cb.height);
    let (elen, slen) = if ver { (cw, ch) } else { (ch, cw) };
    // Vertical edges: every one, over the strip's rows. Horizontal: the one
    // on top of the strip, over every column.
    let (edges, segments) = if ver {
        (
            (8..elen).step_by(8),
            (8 * strip..slen.min(8 * strip + 8)).step_by(4),
        )
    } else {
        let e = 8 * strip;
        ((e.max(8)..elen.min(e + 1)).step_by(8), (0..slen).step_by(4))
    };
    for e in edges {
        if e + 1 >= elen {
            break;
        }
        for s in segments.clone() {
            if s + 3 >= slen {
                break;
            }
            let (x, y) = if ver { (e, s) } else { (s, e) };
            let cell = ((y * sh) >> 3) * pic.min8_w + ((x * sw) >> 3);
            if pic.edges.get(cell).map_or(0u8, |v| *v) & kind == 0 {
                continue;
            }
            if ver {
                segment::<true>(pic, info, x, y);
            } else {
                segment::<false>(pic, info, x, y);
            }
        }
    }
}
