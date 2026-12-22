//! Distortion measures for mode decision.

/// The sum of absolute Hadamard-transformed differences of an `n`x`n` block,
/// in 4x4 pieces: a cheap stand-in for the bits a residual will cost after
/// the transform. `a` and `b` are `n` samples a row; `n` is 8 or 16.
///
/// Four rows at a time across the whole width, so that each step of the
/// transform is one operation on `n` lanes, which the compiler vectorises.
pub fn satd(a: &[i32], b: &[u16], n: usize) -> u32 {
    match n {
        16 => satd_n::<16>(a, b),
        8 => satd_n::<8>(a, b),
        _ => satd_n::<4>(a, b),
    }
}

fn satd_n<const N: usize>(a: &[i32], b: &[u16]) -> u32 {
    let mut total = 0u32;
    for band in 0..N / 4 {
        // Vertical butterflies over four rows, every column at once.
        let mut d = [[0i32; N]; 4];
        for (j, row) in d.iter_mut().enumerate() {
            let at = (band * 4 + j) * N;
            for (o, (&x, &y)) in row.iter_mut().zip(a[at..at + N].iter().zip(&b[at..at + N])) {
                *o = x - i32::from(y);
            }
        }
        let mut v = [[0i32; N]; 4];
        for i in 0..N {
            let (s0, s1) = (d[0][i] + d[1][i], d[2][i] + d[3][i]);
            let (d0, d1) = (d[0][i] - d[1][i], d[2][i] - d[3][i]);
            v[0][i] = s0 + s1;
            v[1][i] = s0 - s1;
            v[2][i] = d0 + d1;
            v[3][i] = d0 - d1;
        }
        // Horizontal butterflies within each group of four columns.
        for row in &v {
            for q in row.chunks_exact(4) {
                let (s0, s1) = (q[0] + q[1], q[2] + q[3]);
                let (d0, d1) = (q[0] - q[1], q[2] - q[3]);
                total += (s0 + s1).unsigned_abs() + (s0 - s1).unsigned_abs();
                total += (d0 + d1).unsigned_abs() + (d0 - d1).unsigned_abs();
            }
        }
    }
    total / 2
}

#[cfg(test)]
mod tests {
    use super::satd;

    /// Against the definition: H d H for each 4x4 piece, summed, halved.
    #[test]
    fn matches_the_direct_transform() {
        const H: [[i32; 4]; 4] = [[1, 1, 1, 1], [1, -1, 1, -1], [1, 1, -1, -1], [1, -1, -1, 1]];
        for n in [4usize, 8, 16] {
            let a: alloc::vec::Vec<i32> = (0..n * n).map(|i| ((i * 73 + 5) % 251) as i32).collect();
            let b: alloc::vec::Vec<u16> =
                (0..n * n).map(|i| ((i * 31 + 17) % 241) as u16).collect();
            let mut want = 0u32;
            for by in (0..n).step_by(4) {
                for bx in (0..n).step_by(4) {
                    let d = |j: usize, i: usize| {
                        a[(by + j) * n + bx + i] - i32::from(b[(by + j) * n + bx + i])
                    };
                    for hu in &H {
                        for hv in &H {
                            let mut s = 0;
                            for (j, &u) in hu.iter().enumerate() {
                                for (i, &v) in hv.iter().enumerate() {
                                    s += u * d(j, i) * v;
                                }
                            }
                            want += s.unsigned_abs();
                        }
                    }
                }
            }
            assert_eq!(satd(&a, &b, n), want / 2, "n {n}");
        }
    }
}
