//! The forward transforms and quantisation of the lossy encoder.
//!
//! The standard defines only the decoder, so these are the encoder's own
//! choice: the transpose of the decoder's integer matrices (clause 8.6.4.2),
//! applied rows then columns with the shifts that put the coefficients on
//! the scale the decoder's inverse expects, and a dead-zone quantiser that
//! rounds a third of a step towards zero, as intra coding conventionally does.

use crate::hevc::transform::{M4, M8, M16, M32, MDST};

/// `1 << 14` divided by `levelScale[]`: the quantiser's step multipliers.
const QUANT: [i64; 6] = [26214, 23302, 20560, 18396, 16384, 14564];

/// Forward-transforms the `n`x`n` residual `r` into `c`, both in raster
/// order; `dst` selects the 4x4 DST-VII of intra luma.
pub fn forward(r: &[i32], c: &mut [i32], n: usize, dst: bool) {
    match (n, dst) {
        (4, true) => two_stage::<4>(r, c, &MDST),
        (4, false) => two_stage::<4>(r, c, &M4),
        (8, _) => two_stage::<8>(r, c, &M8),
        (16, _) => two_stage::<16>(r, c, &M16),
        _ => two_stage::<32>(r, c, &M32),
    }
}

fn two_stage<const N: usize>(r: &[i32], c: &mut [i32], m: &[[i16; N]; N]) {
    let log2 = N.trailing_zeros();
    let (s1, s2) = (log2 - 1, log2 + 6);
    let (rnd1, rnd2) = (1i32 << (s1 - 1).min(31), 1i32 << (s2 - 1));
    let rnd1 = if s1 == 0 { 0 } else { rnd1 };
    // Horizontal: t[y][k] = sum over x of m[k][x] * r[y][x].
    let mut t = [[0i32; N]; N];
    for (y, row) in t.iter_mut().enumerate() {
        let src = &r[y * N..y * N + N];
        for (k, o) in row.iter_mut().enumerate() {
            let mut acc = 0i32;
            for (&a, &b) in m[k].iter().zip(src) {
                acc += i32::from(a) * b;
            }
            *o = (acc + rnd1) >> s1;
        }
    }
    // Vertical: c[l][k] = sum over y of m[l][y] * t[y][k].
    for l in 0..N {
        let mut acc = [0i32; N];
        for (y, trow) in t.iter().enumerate() {
            let w = i32::from(m[l][y]);
            for (a, &v) in acc.iter_mut().zip(trow) {
                *a += w * v;
            }
        }
        for (o, a) in c[l * N..l * N + N].iter_mut().zip(acc) {
            *o = (a + rnd2) >> s2;
        }
    }
}

/// Quantises the `n`x`n` coefficients `c` in place at `qp` (8-bit samples);
/// returns how many levels are non-zero and the sum of their magnitudes.
pub fn quantise(c: &mut [i32], n: usize, qp: i32) -> (u32, u32) {
    let log2 = n.trailing_zeros() as i32;
    let qbits = 14 + qp / 6 + (7 - log2);
    let scale = QUANT[(qp % 6) as usize];
    let offset = 171i64 << (qbits - 9);
    let (mut nz, mut sum) = (0u32, 0u32);
    for v in c[..n * n].iter_mut() {
        let mag = ((i64::from(v.unsigned_abs()) * scale + offset) >> qbits).min(32767) as i32;
        nz += u32::from(mag != 0);
        sum += mag as u32;
        *v = if *v < 0 { -mag } else { mag };
    }
    (nz, sum)
}

#[cfg(test)]
mod tests {
    use super::{forward, quantise};
    use crate::hevc::transform::{inverse_transform_into, scale_within};

    /// Forward and quantise at QP 4 (a step of one), then the decoder's own
    /// scaling and inverse, gives the residual back to within rounding.
    #[test]
    fn forward_then_inverse_is_close_to_identity() {
        for n in [4usize, 8, 16, 32] {
            for dst in [false, true] {
                if dst && n != 4 {
                    continue;
                }
                let r: alloc::vec::Vec<i32> = (0..n * n)
                    .map(|i| ((i * 37 + 11) % 61) as i32 - 30)
                    .collect();
                let mut c = alloc::vec![0i32; n * n];
                forward(&r, &mut c, n, dst);
                quantise(&mut c, n, 4);
                scale_within(&mut c, n, 4, 8, None, (n, n));
                let mut back = alloc::vec![0i32; n * n];
                inverse_transform_into(&c, &mut back, n, u8::from(dst), 8, (n, n));
                for (a, b) in r.iter().zip(&back) {
                    assert!((a - b).abs() <= 2, "n {n} dst {dst}: {a} vs {b}");
                }
            }
        }
    }
}
