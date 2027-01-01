//! The luma half of the deblocking filter, clauses 8.7.2.5.3, .6 and .7.

use super::super::FilterInfo;
use super::{BETA_TABLE, BS, TC_TABLE, clip3};
use crate::hevc::lanes::I32x4;
use crate::hevc::picture::{Picture, edge};

/// The samples of a four-line segment by tap: lane `i` of `t[j]` is tap `j`
/// (`p3,p2,p1,p0,q0,q1,q2,q3`) of line `i`.
///
/// Every line of a segment is filtered with the same decisions, so laid out
/// this way each step of the filter is one operation on all four.
pub(super) type Taps = [I32x4; 8];

/// Twice every lane.
#[inline(always)]
fn twice(v: I32x4) -> I32x4 {
    v + v
}

/// The strong filter for one side of the edge, which the other side mirrors:
/// the new `p2`, `p1` and `p0` from `[p3, p2, p1, p0, q0, q1]`.
#[inline(always)]
fn strong([p3, p2, p1, p0, q0, q1]: [I32x4; 6], tc: i32) -> [I32x4; 3] {
    let (two, four, by) = (I32x4::splat(2), I32x4::splat(4), I32x4::splat(2 * tc));
    let near = |v: I32x4, was: I32x4| v.clip(was - by, was + by);
    let mid = p1 + p0 + q0;
    [
        near((twice(p3 + p2) + p2 + mid + four).shr(3), p2),
        near((p2 + mid + two).shr(2), p1),
        near((p2 + twice(mid) + q1 + four).shr(3), p0),
    ]
}

/// Filters the four lines of a luma segment, clause 8.7.2.5.7, with the
/// strong filter or else the weak one, which changes `p1` only with `dep` and
/// `q1` only with `deq`.
#[inline(always)]
pub(super) fn filter_lines(
    t: &Taps,
    is_strong: bool,
    dep: bool,
    deq: bool,
    tc: i32,
    max: i32,
) -> Taps {
    let [p3, p2, p1, p0, q0, q1, q2, q3] = *t;
    if is_strong {
        let [np2, np1, np0] = strong([p3, p2, p1, p0, q0, q1], tc);
        let [nq2, nq1, nq0] = strong([q3, q2, q1, q0, p0, p1], tc);
        return [p3, np2, np1, np0, nq0, nq1, nq2, q3];
    }
    let zero = I32x4::splat(0);
    let (tc_low, tc_high, max) = (I32x4::splat(-tc), I32x4::splat(tc), I32x4::splat(max));
    let (a, b) = (q0 - p0, q1 - p1);
    // 9 * a - 3 * b
    let raw = twice(twice(twice(a))) + a - twice(b) - b;
    let raw = (raw + I32x4::splat(8)).shr(4);
    let d = raw.clip(tc_low, tc_high);
    // Whether a line is filtered depends on its own samples: each works out its
    // new values and keeps them or its old ones, rather than branching.
    let limit = I32x4::splat(10 * tc);
    let keep = |new: I32x4, old: I32x4| raw.abs().if_below(limit, new.clip(zero, max), old);
    let side = |v2: I32x4, v1: I32x4, v0: I32x4, d: I32x4| {
        let half = ((v2 + v0 + I32x4::splat(1)).shr(1) - v1 + d).shr(1);
        v1 + half.clip(I32x4::splat(-(tc >> 1)), I32x4::splat(tc >> 1))
    };
    let np1 = if dep {
        keep(side(p2, p1, p0, d), p1)
    } else {
        p1
    };
    let nq1 = if deq {
        keep(side(q2, q1, q0, zero - d), q1)
    } else {
        q1
    };
    [p3, p2, np1, keep(p0 + d, p0), keep(q0 - d, q0), nq1, q2, q3]
}

/// How one four-line segment of an edge is to be filtered.
#[derive(Clone, Copy)]
struct Strength {
    beta: i32,
    tc: i32,
    /// The largest sample value.
    max: i32,
    /// The samples on the P and on the Q side keep their values.
    keep: (bool, bool),
}

/// Filters four lines of luma across an edge, if their samples ask for it.
///
/// Sample `j` of line `i`, `j` from `p3` to `q3`, is at `i * stride + j` of
/// `data` for a vertical edge, `VER`, and at `j * stride + i` for a horizontal
/// one.
#[inline(always)]
fn luma_segment<const VER: bool>(data: &mut [u16], stride: usize, by: Strength) {
    let Strength {
        beta,
        tc,
        max,
        keep,
    } = by;
    let t: Taps = if VER {
        let line = |i: usize| data[i * stride..].first_chunk().copied().unwrap_or([0; 8]);
        I32x4::columns([line(0), line(1), line(2), line(3)])
    } else {
        core::array::from_fn(|j| {
            let row = data[j * stride..].first_chunk().copied();
            I32x4::load_four(&row.unwrap_or([0; 4]))
        })
    };
    let (dp0, dp3) = (t[1] - twice(t[2]) + t[3]).abs().ends();
    let (dq0, dq3) = (t[6] - twice(t[5]) + t[4]).abs().ends();
    let (dpq0, dpq3) = (dp0 + dq0, dp3 + dq3);
    if dpq0 + dpq3 >= beta {
        return;
    }
    let flat = ((t[0] - t[3]).abs() + (t[4] - t[7]).abs()).ends();
    let step = (t[3] - t[4]).abs().ends();
    let smooth = |dpq: i32, flat: i32, step: i32| {
        2 * dpq < (beta >> 2) && flat < (beta >> 3) && step < ((5 * tc + 1) >> 1)
    };
    let is_strong = smooth(dpq0, flat.0, step.0) && smooth(dpq3, flat.1, step.1);
    let thr = (beta + (beta >> 1)) >> 3;
    let (dep, deq) = (dp0 + dp3 < thr, dq0 + dq3 < thr);
    let mut o = filter_lines(&t, is_strong, dep, deq, tc, max);
    if keep.0 {
        o[..4].copy_from_slice(&t[..4]);
    }
    if keep.1 {
        o[4..].copy_from_slice(&t[4..]);
    }
    if VER {
        for (i, line) in I32x4::rows(o).iter().enumerate() {
            data[i * stride..][..8].copy_from_slice(line);
        }
    } else {
        for (j, tap) in o.into_iter().enumerate().take(7).skip(1) {
            if let Some(row) = data[j * stride..].first_chunk_mut() {
                tap.store_four(row);
            }
        }
    }
}

/// Filters the luma edge on the left side (`VER`) or the top of the 8x8 cell
/// `(bx, by)`, one four-line segment after the other.
fn luma_cell<const VER: bool>(pic: &mut Picture, info: &FilterInfo, bx: usize, by: usize) {
    let (x, y) = (bx * 8, by * 8);
    let (w, h) = (pic.y.width, pic.y.height);
    let (e, elen) = if VER { (x, w) } else { (y, h) };
    if e == 0 || e + 3 >= elen {
        return;
    }
    let qc = info.ctb_of(x, y);
    let Some(cf) = info.ctb.get(qc) else {
        return;
    };
    let pc = if VER {
        info.ctb_of(x - 1, y)
    } else {
        info.ctb_of(x, y - 1)
    };
    if cf.deblock_disabled || !info.may_cross(pc, qc) {
        return;
    }
    let (beta_offset, tc_offset) = (
        i32::from(cf.beta_offset_div2) << 1,
        i32::from(cf.tc_offset_div2) << 1,
    );
    let scale = 1i32 << info.bit_depth_y.saturating_sub(8);
    let (stride, grid) = (pic.y.stride, pic.min4_w);
    // From one segment to the next, and from the Q side to the P side, in
    // samples and in 4x4 blocks.
    let (next, over, next_4, over_4) = if VER {
        (4 * stride, 4, grid, 1)
    } else {
        (4, 4 * stride, 1, grid)
    };
    for seg in 0..2 {
        if if VER {
            y + 4 * seg + 3 >= h
        } else {
            x + 4 * seg + 3 >= w
        } {
            return;
        }
        let q = 2 * by * grid + 2 * bx + seg * next_4;
        let p = q - over_4;
        let keep = (info.exempt(pic.cu_flags[p]), info.exempt(pic.cu_flags[q]));
        if keep == (true, true) {
            continue;
        }
        let qpl = (i32::from(pic.qp_y[q]) + i32::from(pic.qp_y[p]) + 1) >> 1;
        let strength = Strength {
            beta: BETA_TABLE[clip3(0, 51, qpl + beta_offset) as usize] * scale,
            tc: TC_TABLE[clip3(0, 53, qpl + 2 * (BS - 1) + tc_offset) as usize] * scale,
            max: (1i32 << info.bit_depth_y) - 1,
            keep,
        };
        let first = y * stride + x + seg * next - over;
        luma_segment::<VER>(&mut pic.y.data[first..], stride, strength);
    }
}

/// Filters the marked luma edges of one direction in the eight rows of 8x8
/// cells `by`: the vertical edges crossing them, or the horizontal edge on
/// top of them.
pub(super) fn luma_strip(pic: &mut Picture, info: &FilterInfo, ver: bool, by: usize) {
    for bx in 0..pic.min8_w {
        let edges = pic.edges[by * pic.min8_w + bx];
        if ver && edges & edge::VER != 0 {
            luma_cell::<true>(pic, info, bx, by);
        } else if !ver && edges & edge::HOR != 0 {
            luma_cell::<false>(pic, info, bx, by);
        }
    }
}
