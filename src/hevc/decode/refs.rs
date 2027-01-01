//! Reference sample gathering and substitution (clauses 8.4.4.2.1 and .2.2).

use super::state::Dec;
use crate::hevc::intra::Refs;
use crate::hevc::picture::Plane;

/// The runs of reference samples of a block, in the order [`Refs`] holds them:
/// below the left neighbour, left, the corner, above, and right of that.
const RUNS: usize = 5;

/// Collects the neighbouring samples of a transform block into `r` and
/// substitutes the unavailable ones.
///
/// `x` and `y` are in the coordinates of component `c_idx`, `n` is `nTbS`.
/// Every one of the `4 * n + 1` reference samples is written, whatever `r`
/// held.
///
/// The `n` samples of a run touch the block across one side of a square of
/// the same size on the same grid, or of two such squares one beside the
/// other where chroma is half as wide as it is high. The z-scan order runs
/// through such a square without leaving it, so it is before the block or
/// after it as a whole, and it is in one coding tree block and so in one
/// slice and tile: clause 6.4.1 has one answer for the run, but for the part
/// of it outside the picture.
pub fn gather_refs(d: &Dec<'_>, x: usize, y: usize, n: usize, c_idx: usize, r: &mut Refs) {
    let (sub, depth) = if c_idx == 0 {
        ((1, 1), d.sps.bit_depth_y)
    } else {
        ((d.sps.sub_w, d.sps.sub_h), d.sps.bit_depth_c)
    };
    let plane = match c_idx {
        0 => &d.pic.y,
        1 => &d.pic.cb,
        _ => &d.pic.cr,
    };
    let at = (x * sub.0, y * sub.1);
    // How many of the `n` samples from `(x, y)` down or to the right there are.
    let count = |x: usize, y: usize, ahead: usize| {
        if ahead > 0 && d.near.available(at, x * sub.0, y * sub.1) {
            ahead.min(n)
        } else {
            0
        }
    };
    // A block that starts right of or below the picture has no neighbours in
    // the plane (reported by s17sh70x2jfl031ag against 0.1.3).
    let (inside_x, inside_y) = (x <= plane.width, y <= plane.height);
    let down = |y: usize| {
        if x > 0 && inside_x {
            count(x - 1, y, plane.height.saturating_sub(y))
        } else {
            0
        }
    };
    let along = |x: usize| {
        if y > 0 && inside_y {
            count(x, y - 1, plane.width.saturating_sub(x))
        } else {
            0
        }
    };
    let corner = x > 0
        && y > 0
        && inside_x
        && inside_y
        && d.near.available(at, (x - 1) * sub.0, (y - 1) * sub.1);
    let counts = [
        down(y + n),
        down(y),
        usize::from(corner),
        along(x),
        along(x + n),
    ];
    r.n = n;
    match n {
        4 => gather_n::<4>(plane, x, y, &counts, r),
        8 => gather_n::<8>(plane, x, y, &counts, r),
        16 => gather_n::<16>(plane, x, y, &counts, r),
        _ => gather_n::<32>(plane, x, y, &counts, r),
    }
    if counts != [n, n, 1, n, n] {
        substitute_runs(r, n, &counts, depth);
    }
}

/// Copies the samples that `counts` says each run has.
fn gather_n<const N: usize>(
    plane: &Plane,
    x: usize,
    y: usize,
    counts: &[usize; RUNS],
    r: &mut Refs,
) {
    let (st, data) = (plane.stride, &plane.data[..]);
    let (left, top) = r.buf.split_at_mut(2 * N);
    let (below, left) = left.split_at_mut(N);
    for (run, y, &count) in [(below, y + N, &counts[0]), (left, y, &counts[1])] {
        if count > 0 {
            // `p[-1][y]` from the last entry of the run back.
            let column = data[y * st + x - 1..].chunks(st).take(count);
            for (o, row) in run[..N].iter_mut().rev().zip(column) {
                *o = row[0];
            }
        }
    }
    let above = y.wrapping_sub(1).wrapping_mul(st);
    if counts[2] > 0 {
        top[0] = data[above + x - 1];
    }
    for (at, x, &count) in [(1, x, &counts[3]), (1 + N, x + N, &counts[4])] {
        if count == N {
            top[at..][..N].copy_from_slice(&data[above + x..][..N]);
        } else if count > 0 {
            top[at..][..count].copy_from_slice(&data[above + x..][..count]);
        }
    }
}

/// Reference sample substitution (clause 8.4.4.2.2): an unavailable sample
/// takes the value of the one before it, and the unavailable ones at the start
/// that of the first available one.
#[inline(never)]
fn substitute_runs(r: &mut Refs, n: usize, counts: &[usize; RUNS], bit_depth: u8) {
    let total = 4 * n + 1;
    // The left runs are held from their far end, so what they lack is in front.
    let ranges = [
        (n - counts[0], n),
        (2 * n - counts[1], 2 * n),
        (2 * n, 2 * n + counts[2]),
        (2 * n + 1, 2 * n + 1 + counts[3]),
        (3 * n + 1, 3 * n + 1 + counts[4]),
    ];
    let mut done = 0;
    for (start, end) in ranges.into_iter().filter(|(start, end)| start < end) {
        let v = if done == 0 {
            r.buf[start]
        } else {
            r.buf[done - 1]
        };
        r.buf[done..start].fill(v);
        done = end;
    }
    let v = if done == 0 {
        1u16 << (bit_depth - 1)
    } else {
        r.buf[done - 1]
    };
    r.buf[done..total].fill(v);
}

/// [`substitute_runs`] with the availability of every sample on its own, as
/// the encoder keeps it.
pub(in crate::hevc) fn substitute(r: &mut Refs, avail: &[bool; 129], total: usize, bit_depth: u8) {
    if avail[..total].iter().all(|&a| !a) {
        let mid = 1u16 << (bit_depth - 1);
        r.buf[..total].fill(mid);
        return;
    }
    if !avail[0] {
        // Search from p[-1][2n-1] upwards, then along the top row.
        if let Some(i) = avail[..total].iter().position(|&a| a) {
            r.buf[0] = r.buf[i];
        }
    }
    let mut last = r.buf[0];
    for (v, &a) in r.buf[..total].iter_mut().zip(avail[..total].iter()) {
        if a {
            last = *v;
        } else {
            *v = last;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_runs_are_substituted_as_single_samples_are() {
        for n in [4usize, 8, 16, 32] {
            for pick in 0..3u32.pow(5) {
                let part = |i: u32, full: usize| match pick / 3u32.pow(i) % 3 {
                    0 => 0,
                    1 => full.div_ceil(2),
                    _ => full,
                };
                let counts = [part(0, n), part(1, n), part(2, 1), part(3, n), part(4, n)];
                let mut avail = [false; 129];
                avail[n - counts[0]..n].fill(true);
                avail[2 * n - counts[1]..2 * n].fill(true);
                avail[2 * n..2 * n + counts[2]].fill(true);
                avail[2 * n + 1..2 * n + 1 + counts[3]].fill(true);
                avail[3 * n + 1..3 * n + 1 + counts[4]].fill(true);
                let mut a = Refs::new(n);
                for (i, v) in a.buf.iter_mut().enumerate() {
                    *v = i as u16 + 1;
                }
                let mut b = a.clone();
                substitute(&mut a, &avail, 4 * n + 1, 10);
                substitute_runs(&mut b, n, &counts, 10);
                assert_eq!(a.buf, b.buf, "n {n}, counts {counts:?}");
            }
        }
    }
}
