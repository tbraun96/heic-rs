//! Filtering of the neighbouring reference samples, clause 8.4.4.2.3.

use super::Refs;

/// Whether clause 8.4.4.2.3 filters the reference samples of an `n`x`n` block
/// at all; where it does not, [`filter_refs`] returns them unchanged.
pub fn smooths(
    n: usize,
    mode: u8,
    c_idx: usize,
    chroma_array_type: u8,
    disable_smoothing: bool,
) -> bool {
    if disable_smoothing || (c_idx != 0 && chroma_array_type != 3) {
        return false;
    }
    let m = mode as i32;
    let thresh = match n {
        8 => 7,
        16 => 1,
        _ => 0,
    };
    let dist = core::cmp::min((m - 26).abs(), (m - 10).abs());
    !(mode == 1 || mode > 34 || n == 4 || dist <= thresh)
}

/// Filters the neighbouring reference samples (clause 8.4.4.2.3).
///
/// `mode` is predModeIntra (0 planar, 1 DC, 2..=34 angular), `c_idx` 0 for luma,
/// `chroma_array_type` is 0..=3, `strong_smoothing` is
/// `strong_intra_smoothing_enabled_flag`, `disable_smoothing` is
/// `intra_smoothing_disabled_flag` from the SPS range extension.
pub fn filter_refs(
    r: &Refs,
    mode: u8,
    c_idx: usize,
    bit_depth: u8,
    chroma_array_type: u8,
    strong_smoothing: bool,
    disable_smoothing: bool,
) -> Refs {
    let n = r.n;
    if !smooths(n, mode, c_idx, chroma_array_type, disable_smoothing) {
        return r.clone();
    }
    let at = |i: usize| i32::from(r.buf[i]);
    // The corner, and the far ends of the left column and of the top row.
    let (c, le, te) = (at(2 * n), at(0), at(4 * n));
    // `1 << (bit_depth - 5)`, written so a nonsensical small bit depth cannot
    // underflow the shift amount.
    let lim = (1i32 << bit_depth) >> 5;
    let bilin = strong_smoothing
        && c_idx == 0
        && n == 32
        && (c + te - 2 * at(3 * n)).abs() < lim
        && (c + le - 2 * at(n)).abs() < lim;
    let mut o = Refs::new(n);
    o.buf[0] = le as u16;
    o.buf[4 * n] = te as u16;
    if bilin {
        o.buf[2 * n] = c as u16;
        for i in 1..64 {
            let (near, far) = (64 - i as i32, i as i32);
            o.buf[64 - i] = ((near * c + far * le + 32) >> 6) as u16;
            o.buf[64 + i] = ((near * c + far * te + 32) >> 6) as u16;
        }
        return o;
    }
    // In the order of `buf` every sample but the two ends, the corner too, has
    // its neighbours along the edge of the block on either side of it.
    let (from, to) = (&r.buf[..4 * n + 1], &mut o.buf[1..4 * n]);
    for (v, w) in to.iter_mut().zip(from.windows(3)) {
        *v = ((u32::from(w[0]) + 2 * u32::from(w[1]) + u32::from(w[2]) + 2) >> 2) as u16;
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hevc::intra::pred::tests::rnd_refs;

    /// Clause 8.4.4.2.3 with `p[-1][y]` and `p[x][-1]` as it names them.
    fn by_clause(r: &Refs, bd: u8, strong: bool) -> Refs {
        let (n, mut o) = (r.n as isize, r.clone());
        let (l, t) = (|y| i32::from(r.left(y)), |x| i32::from(r.top(x)));
        let (c, last) = (t(-1), 2 * n - 1);
        let flat = |end: i32, mid: i32| (c + end - 2 * mid).abs() < 1 << (bd - 5);
        if strong && n == 32 && flat(t(63), t(31)) && flat(l(63), l(31)) {
            for i in 0..63i32 {
                let mix = |end: i32| (((63 - i) * c + (i + 1) * end + 32) >> 6) as u16;
                o.set_left(i as isize, mix(l(63)));
                o.set_top(i as isize, mix(t(63)));
            }
            return o;
        }
        let of = |a: i32, b: i32, c: i32| ((a + 2 * b + c + 2) >> 2) as u16;
        o.set_top(-1, of(l(0), c, t(0)));
        for i in 0..last {
            o.set_left(i, of(l(i + 1), l(i), l(i - 1)));
            o.set_top(i, of(t(i + 1), t(i), t(i - 1)));
        }
        o
    }

    #[test]
    fn the_filters_are_those_of_the_clause() {
        for seed in 1..400u32 {
            let (bd, n) = (
                [8, 10, 12, 16][seed as usize % 4],
                [8, 16, 32][seed as usize % 3],
            );
            let mut r = rnd_refs(n, bd, seed * 7919);
            if seed % 2 == 0 {
                // Smooth enough for the strong filter.
                r.buf.iter_mut().for_each(|v| *v = (*v >> (bd - 2)) + 90);
            }
            for strong in [false, true] {
                let got = filter_refs(&r, 0, 0, bd, 1, strong, false);
                let want = by_clause(&r, bd, strong);
                let len = 4 * n + 1;
                assert_eq!(
                    got.buf[..len],
                    want.buf[..len],
                    "seed {seed} strong {strong}"
                );
            }
        }
    }
}
