//! The sample loops of SAO: one row of one coding tree block at a time.
//!
//! Each row is a handful of slices of equal length and one operation per
//! sample with no branch in it, which is the shape the compiler turns into
//! vector instructions.

/// Adds `off` to `v` and clips to `0..=max`, without leaving 16 bits at any
/// bit depth: only one of the two saturating steps does anything.
#[inline(always)]
fn apply(v: u16, off: i16, max: u16) -> u16 {
    v.saturating_add(off.max(0) as u16)
        .saturating_sub(off.min(0).unsigned_abs())
        .min(max)
}

/// The offset of category `k` in `0..4`, and zero for any other `k`.
#[inline(always)]
fn pick(k: i16, offsets: &[i16; 4]) -> i16 {
    let mut off = 0;
    for (i, &o) in offsets.iter().enumerate() {
        off |= if k == i as i16 { o } else { 0 };
    }
    off
}

/// Sign of `a - b`.
#[inline(always)]
fn sign(a: u16, b: u16) -> i16 {
    i16::from(a > b) - i16::from(a < b)
}

/// Band offset (clause 8.7.3.2, `SaoTypeIdx` 1) of the samples `src`. The four
/// bands from `position` on go round from the last of the 32 to the first.
pub(super) fn band(
    dst: &mut [u16],
    src: &[u16],
    shift: u32,
    position: u8,
    offsets: &[i16; 4],
    max: u16,
) {
    let position = i16::from(position);
    for (d, &v) in dst.iter_mut().zip(src) {
        let k = ((v >> (shift & 15)) as i16 - position) & 31;
        *d = apply(v, pick(k, offsets), max);
    }
}

/// Edge offset (clause 8.7.3.2, `SaoTypeIdx` 2) of the samples `src`, whose
/// two neighbours along the edge class are at the same index of `a` and `b`.
pub(super) fn edge(
    dst: &mut [u16],
    src: &[u16],
    a: &[u16],
    b: &[u16],
    offsets: &[i16; 4],
    max: u16,
) {
    // `edgeIdx` by the sum of the two signs: a valley (-2) takes the first
    // offset and a peak (2) the last; a sum of zero takes none.
    let [o0, o1, o2, o3] = *offsets;
    for ((d, &v), (&a, &b)) in dst.iter_mut().zip(src).zip(a.iter().zip(b)) {
        let s = sign(v, a) + sign(v, b);
        let off = (if s == -2 { o0 } else { 0 })
            | (if s == -1 { o1 } else { 0 })
            | (if s == 1 { o2 } else { 0 })
            | (if s == 2 { o3 } else { 0 });
        *d = apply(v, off, max);
    }
}
