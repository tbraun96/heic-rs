//! Intra sample prediction: the planar, DC and angular predictors of
//! clauses 8.4.4.2.5 and 8.4.4.2.6.
//!
//! The predictors are generic over the block size. `predict` dispatches on
//! `Refs::n` once, so every loop below has a trip count the compiler can see:
//! the 4x4 bodies unroll completely and the angular reference window is
//! exactly as long as the size needs, instead of the 32x32 worst case.

use super::Refs;
use super::turn::turn_over;

/// `intraPredAngle` indexed by `predModeIntra - 2`, for modes 2 to 34.
const ANG: [i32; 33] = [
    32, 26, 21, 17, 13, 9, 5, 2, 0, -2, -5, -9, -13, -17, -21, -26, -32, -26, -21, -17, -13, -9,
    -5, -2, 0, 2, 5, 9, 13, 17, 21, 26, 32,
];

/// `invAngle` indexed by `predModeIntra - 11`, for the modes 11 to 25 that
/// have a negative `intraPredAngle`.
const INV: [i32; 15] = [
    -4096, -1638, -910, -630, -482, -390, -315, -256, -315, -390, -482, -630, -910, -1638, -4096,
];

/// The deepest samples for which a prediction's sums fit in 16 bits: at most
/// 64 times a sample, and 32.
const NARROW_DEPTH: u8 = 10;

/// `(a * wa + b * wb + round) >> shift`, in 16-bit numbers when `NARROW` says
/// that the sum fits: twice as many go through a vector at once.
#[inline(always)]
fn blend<const NARROW: bool>(
    (a, wa): (u16, u16),
    (b, wb): (u16, u16),
    round: u16,
    shift: u32,
) -> u16 {
    if NARROW {
        let sum = a.wrapping_mul(wa).wrapping_add(b.wrapping_mul(wb));
        sum.wrapping_add(round) >> (shift & 15)
    } else {
        let sum = u32::from(a) * u32::from(wa) + u32::from(b) * u32::from(wb);
        ((sum + u32::from(round)) >> (shift & 31)) as u16
    }
}

/// Produces the nTbS x nTbS prediction block (clauses 8.4.4.2.5 to 8.4.4.2.6).
///
/// `out` receives predSamples[x][y] at `out[y * out_stride + x]`. It is left
/// untouched when `r.n` is not 4, 8, 16 or 32.
pub fn predict(
    r: &Refs,
    mode: u8,
    c_idx: usize,
    bit_depth: u8,
    out: &mut [u16],
    out_stride: usize,
) {
    if bit_depth <= NARROW_DEPTH {
        predict_as::<true>(r, mode, c_idx, bit_depth, out, out_stride);
    } else {
        predict_as::<false>(r, mode, c_idx, bit_depth, out, out_stride);
    }
}

/// [`predict`] for one width of its sums.
fn predict_as<const NARROW: bool>(
    r: &Refs,
    mode: u8,
    c_idx: usize,
    bd: u8,
    out: &mut [u16],
    st: usize,
) {
    match r.n {
        4 => predict_n::<4, 13, NARROW>(r, mode, c_idx, bd, out, st),
        8 => predict_n::<8, 25, NARROW>(r, mode, c_idx, bd, out, st),
        16 => predict_n::<16, 49, NARROW>(r, mode, c_idx, bd, out, st),
        32 => predict_n::<32, 97, NARROW>(r, mode, c_idx, bd, out, st),
        _ => {}
    }
}

/// [`predict`] for one block size `N`; `L` is the angular window, `3N + 1`.
fn predict_n<const N: usize, const L: usize, const NARROW: bool>(
    r: &Refs,
    mode: u8,
    c_idx: usize,
    bd: u8,
    out: &mut [u16],
    st: usize,
) {
    match mode {
        0 => planar::<N, NARROW>(r, out, st),
        2..=34 => angular::<N, L, NARROW>(r, mode, c_idx, bd, out, st),
        _ => dc::<N>(r, c_idx, out, st),
    }
}

/// The `N` reference samples from index `at` of [`Refs::buf`].
#[inline(always)]
fn run<const N: usize>(r: &Refs, at: usize) -> [u16; N] {
    r.buf[at..].first_chunk().copied().unwrap_or([0; N])
}

/// Planar prediction, clause 8.4.4.2.5.
fn planar<const N: usize, const NARROW: bool>(r: &Refs, out: &mut [u16], st: usize) {
    let shift = N.trailing_zeros() + 1;
    let top: [u16; N] = run(r, 2 * N + 1);
    let (right, below) = (r.buf[3 * N + 1], r.buf[N - 1]);
    let weights: [u16; N] = core::array::from_fn(|x| x as u16 + 1);
    for (y, row) in out.chunks_mut(st).take(N).enumerate() {
        let Some(row) = row.first_chunk_mut::<N>() else {
            return;
        };
        let (left, y) = (r.buf[2 * N - 1 - y], y as u16 + 1);
        let n = N as u16;
        for ((o, &t), &x) in row.iter_mut().zip(&top).zip(&weights) {
            *o = if NARROW {
                let across = left.wrapping_mul(n - x).wrapping_add(right.wrapping_mul(x));
                let down = t.wrapping_mul(n - y).wrapping_add(below.wrapping_mul(y));
                across.wrapping_add(down).wrapping_add(n) >> (shift & 15)
            } else {
                let times = |v: u16, w: u16| u32::from(v) * u32::from(w);
                let across = times(left, n - x) + times(right, x);
                let down = times(t, n - y) + times(below, y);
                ((across + down + u32::from(n)) >> (shift & 31)) as u16
            };
        }
    }
}

/// DC prediction with the luma boundary smoothing, clause 8.4.4.2.6.
fn dc<const N: usize>(r: &Refs, c_idx: usize, out: &mut [u16], st: usize) {
    let ni = N as i32;
    let sh = N.trailing_zeros() + 1;
    let mut sum = ni;
    for i in 0..N as isize {
        sum += r.top(i) as i32 + r.left(i) as i32;
    }
    let d = sum >> sh;
    for y in 0..N {
        for o in out[y * st..y * st + N].iter_mut() {
            *o = d as u16;
        }
    }
    if c_idx == 0 && N < 32 {
        for (x, o) in out[..N].iter_mut().enumerate() {
            *o = ((r.top(x as isize) as i32 + 3 * d + 2) >> 2) as u16;
        }
        for y in 1..N {
            out[y * st] = ((r.left(y as isize) as i32 + 3 * d + 2) >> 2) as u16;
        }
        out[0] = ((r.left(0) as i32 + 2 * d + r.top(0) as i32 + 2) >> 2) as u16;
    }
}

/// Angular prediction for modes 2 to 34, clause 8.4.4.2.6.
///
/// `rf[N + i]` holds ref[i] for i in -N ..= 2N, so `L` must be `3N + 1`. The
/// horizontal modes are the vertical ones with the axes exchanged: they are
/// predicted in rows all the same and turned over at the end.
fn angular<const N: usize, const L: usize, const NARROW: bool>(
    r: &Refs,
    mode: u8,
    c_idx: usize,
    bd: u8,
    out: &mut [u16],
    st: usize,
) {
    const { assert!(L == 3 * N + 1) }
    let ni = N as i32;
    let a = ANG[mode as usize - 2];
    let vert = mode >= 18;
    let mut rf = [0u16; L];
    let corner = &r.buf[..4 * N + 1];
    if vert {
        rf[N..].copy_from_slice(&corner[2 * N..]);
    } else {
        for (v, &s) in rf[N..].iter_mut().zip(corner[..2 * N + 1].iter().rev()) {
            *v = s;
        }
    }
    let lim = (ni * a) >> 5;
    if lim < -1 {
        let inv = INV[mode as usize - 11];
        for x in lim..0 {
            let i = (x * inv + 128) >> 8;
            let side = if vert { 2 * ni - i } else { 2 * ni + i };
            rf[(ni + x) as usize] = r.buf[side as usize];
        }
    }
    let mut turned = [[0u16; N]; N];
    for m in 0..N {
        let t = (m as i32 + 1) * a;
        let (idx, f) = (t >> 5, (t & 31) as u16);
        let b = (ni + 1 + idx) as usize;
        let row = if vert {
            match out[m * st..].first_chunk_mut::<N>() {
                Some(row) => row,
                None => return,
            }
        } else {
            &mut turned[m]
        };
        if f == 0 {
            row.copy_from_slice(&rf[b..b + N]);
        } else {
            let (s0, s1) = (&rf[b..b + N], &rf[b + 1..b + 1 + N]);
            for (o, (&v0, &v1)) in row.iter_mut().zip(s0.iter().zip(s1)) {
                *o = blend::<NARROW>((v0, 32 - f), (v1, f), 16, 5);
            }
        }
    }
    if !vert {
        turn_over(&turned, out, st);
    }
    if c_idx == 0 && N < 32 && (mode == 26 || mode == 10) {
        let (c, hi) = (r.top(-1) as i32, (1i32 << bd) - 1);
        if mode == 26 {
            let p = r.top(0) as i32;
            for y in 0..N {
                let v = p + ((r.left(y as isize) as i32 - c) >> 1);
                out[y * st] = v.max(0).min(hi) as u16;
            }
        } else {
            let p = r.left(0) as i32;
            for (x, o) in out[..N].iter_mut().enumerate() {
                let v = p + ((r.top(x as isize) as i32 - c) >> 1);
                *o = v.max(0).min(hi) as u16;
            }
        }
    }
}

#[cfg(test)]
#[path = "pred_tests.rs"]
pub(super) mod tests;
