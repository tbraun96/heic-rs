//! The two stages of the inverse transform (clause 8.6.4.2) as plain loops,
//! for the targets whose compiler makes good vector code of them.
//!
//! A coefficient adds its multiple of one basis function to a row or column,
//! so the zero ones, which are most of them, cost a test each. The even basis
//! functions of the DCT are symmetric and the odd ones antisymmetric: with
//! `e` the sum over the even coefficients and `o` the one over the odd,
//! output `i` is `e + o` and its mirror image `e - o`, for half the products.

use super::dct::{M4, M8, M16, M32, MDST};
use super::{Coeffs, SHIFT_1};

/// What takes the residual.
pub trait Sink {
    /// Row `y` of the block.
    fn row<const N: usize>(&mut self, y: usize, r: &[i32; N]);
}

/// Inverse transforms an `n` x `n` block of coefficients that are all zero
/// outside the top-left `bounds` (rows and columns) into `to`.
///
/// `n` is 4, 8, 16 or 32, and `dst7` selects the DST-VII of 4x4 luma blocks.
#[inline(always)]
pub fn inverse(
    c: &Coeffs,
    n: usize,
    dst7: bool,
    bd_shift: u32,
    bounds: (usize, usize),
    to: &mut impl Sink,
) {
    match n {
        4 if dst7 => stages_4(c, &MDST, bd_shift, to),
        4 => stages_4(c, &M4, bd_shift, to),
        8 => stages::<8, 4>(c, &M8, bd_shift, bounds, to),
        16 => stages::<16, 8>(c, &M16, bd_shift, bounds, to),
        _ => stages::<32, 16>(c, &M32, bd_shift, bounds, to),
    }
}

/// `round` plus the sum over `j` of `c[j] * m[j][i]`, shifted right by
/// `shift`, for every `i`.
#[inline(always)]
fn product_4(m: &[[i16; 4]; 4], c: [i16; 4], shift: u32) -> [i32; 4] {
    let mut sum = [1i32 << (shift - 1); 4];
    for (row, c) in m.iter().zip(c) {
        for (s, &m) in sum.iter_mut().zip(row) {
            *s += i32::from(m) * i32::from(c);
        }
    }
    sum.map(|v| v >> (shift & 31))
}

/// Both stages for a block of 4, which is too small to look for zeros in.
fn stages_4(c: &Coeffs, m: &[[i16; 4]; 4], bd_shift: u32, to: &mut impl Sink) {
    // g[x][y]: the output of the first stage for column x.
    let mut g = [[0i16; 4]; 4];
    for (x, g) in g.iter_mut().enumerate() {
        let col = [c[x], c[4 + x], c[8 + x], c[12 + x]];
        for (g, v) in g.iter_mut().zip(product_4(m, col, SHIFT_1)) {
            *g = clip(v);
        }
    }
    for y in 0..4 {
        to.row(
            y,
            &product_4(m, [g[0][y], g[1][y], g[2][y], g[3][y]], bd_shift),
        );
    }
}

/// `Clip3(coeffMin, coeffMax, v)`.
#[inline(always)]
fn clip(v: i32) -> i16 {
    v.clamp(-32768, 32767) as i16
}

/// Adds `c` times the first half of a basis function to `sum`.
#[inline(always)]
fn add_times<const N: usize, const H: usize>(sum: &mut [i32; H], m: &[i16; N], c: i16) {
    if c != 0 {
        for i in 0..H {
            sum[i] += i32::from(m[i]) * i32::from(c);
        }
    }
}

/// `round` plus the sum over the `count` first `j` of `c(j) * m[j][i]`,
/// shifted right by `shift`, for every `i`. `H` is half of `N`.
#[inline(always)]
fn product<const N: usize, const H: usize>(
    m: &[[i16; N]; N],
    count: usize,
    c: impl Fn(usize) -> i16,
    shift: u32,
) -> [i32; N] {
    let (mut even, mut odd) = ([1i32 << (shift - 1); H], [0i32; H]);
    for (k, m) in m.chunks_exact(2).take(count.div_ceil(2)).enumerate() {
        add_times(&mut even, &m[0], c(2 * k));
        add_times(&mut odd, &m[1], c(2 * k + 1));
    }
    let mut out = [0i32; N];
    let (low, high) = out.split_at_mut(H);
    for i in 0..H {
        low[i] = (even[i] + odd[i]) >> (shift & 31);
    }
    for i in 0..H {
        high[i] = (even[H - 1 - i] - odd[H - 1 - i]) >> (shift & 31);
    }
    out
}

/// Both stages for an `N`-point DCT; `H` is half of `N`.
fn stages<const N: usize, const H: usize>(
    c: &Coeffs,
    m: &[[i16; N]; N],
    bd_shift: u32,
    (rows, cols): (usize, usize),
    to: &mut impl Sink,
) {
    const { assert!(2 * H == N) }
    // g[x][y]: the output of the first stage for column x.
    let mut g = [[0i16; N]; N];
    for (x, g) in g.iter_mut().enumerate().take(cols) {
        let col = product::<N, H>(m, rows, |j| c[(j * N + x) & 1023], SHIFT_1);
        for (g, v) in g.iter_mut().zip(col) {
            *g = clip(v);
        }
    }
    #[allow(clippy::needless_range_loop)] // `y` is a position in every `g[j]`
    for y in 0..N {
        to.row(y, &product::<N, H>(m, cols, |j| g[j % N][y], bd_shift));
    }
}
