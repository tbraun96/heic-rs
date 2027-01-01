//! The two stages of the inverse transform (clause 8.6.4.2) in lanes.
//!
//! The coefficients are taken two rows or columns at a time, so that one
//! multiply-and-add instruction does four times two products. The even basis
//! functions of the DCT are symmetric and the odd ones antisymmetric: with
//! `e` the sum over the even coefficients and `o` the one over the odd,
//! output `i` is `e + o` and its mirror image `e - o`, for half the products.

use super::dct::{M4, M8, M16, M32, MDST};
use super::{Coeffs, SHIFT_1};
use crate::hevc::lanes::{Factors, I16x8, I32x4, Pairs};

/// Two basis functions of an `N`-point DCT at a time, over the first half of
/// their length (the other half mirrors it), four values to an entry.
///
/// `V` is `N / 8`, the entries to half a function, and `Q` is `N / 4`, the
/// number of such twos among the even functions and among the odd ones.
struct Basis<const V: usize, const Q: usize> {
    /// Functions `4k` and `4k + 2`.
    even: [[Pairs; V]; Q],
    /// Functions `4k + 1` and `4k + 3`.
    odd: [[Pairs; V]; Q],
}

/// Values `4 * at` to `4 * at + 3` of two functions.
const fn four<const N: usize>(a: &[i16; N], b: &[i16; N], at: usize) -> Pairs {
    let i = 4 * at;
    Pairs::new(
        [a[i], a[i + 1], a[i + 2], a[i + 3]],
        [b[i], b[i + 1], b[i + 2], b[i + 3]],
    )
}

/// The functions `4k + first` and `4k + first + 2` of `m`.
const fn twos<const N: usize, const V: usize, const Q: usize>(
    m: &[[i16; N]; N],
    first: usize,
) -> [[Pairs; V]; Q] {
    let mut out = [[Pairs::new([0; 4], [0; 4]); V]; Q];
    let mut at = 0;
    while at < Q * V {
        let k = at / V;
        out[k][at % V] = four(&m[4 * k + first], &m[4 * k + first + 2], at % V);
        at += 1;
    }
    out
}

static B8: Basis<1, 2> = Basis {
    even: twos(&M8, 0),
    odd: twos(&M8, 1),
};
static B16: Basis<2, 4> = Basis {
    even: twos(&M16, 0),
    odd: twos(&M16, 1),
};
static B32: Basis<4, 8> = Basis {
    even: twos(&M32, 0),
    odd: twos(&M32, 1),
};

static DCT_4: [Pairs; 2] = [four(&M4[0], &M4[1], 0), four(&M4[2], &M4[3], 0)];
static DST_4: [Pairs; 2] = [four(&MDST[0], &MDST[1], 0), four(&MDST[2], &MDST[3], 0)];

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
    to: &mut AddTo<'_>,
) {
    match n {
        4 if dst7 => stages_4(c, &MDST, &DST_4, bd_shift, to),
        4 => stages_4(c, &M4, &DCT_4, bd_shift, to),
        8 => stages::<8, 1, 2>(c, &M8, &B8, bd_shift, bounds, to),
        16 => stages::<16, 2, 4>(c, &M16, &B16, bd_shift, bounds, to),
        _ => stages::<32, 4, 8>(c, &M32, &B32, bd_shift, bounds, to),
    }
}

/// The block whose samples the residual is added to.
pub struct AddTo<'a> {
    /// The plane from the block's first sample on.
    pub dst: &'a mut [u16],
    pub stride: usize,
    /// The largest sample value.
    pub max: u16,
}

impl AddTo<'_> {
    /// Adds the four samples of row `y` of a 4x4 block.
    #[inline(always)]
    fn four(&mut self, y: usize, r: I32x4) {
        if let Some(row) = self.dst[y * self.stride..].first_chunk_mut() {
            r.add_to_four(row, self.max);
        }
    }

    /// Adds the eight samples from column `x` of row `y`.
    #[inline(always)]
    fn eight(&mut self, x: usize, y: usize, low: I32x4, high: I32x4) {
        if let Some(row) = self.dst[y * self.stride + x..].first_chunk_mut() {
            low.add_to_row(high, row, self.max);
        }
    }
}

/// Eight coefficients from position `at`.
#[inline(always)]
fn row(c: &Coeffs, at: usize) -> I16x8 {
    match c[at & 1023..].first_chunk() {
        Some(v) => I16x8::load(v),
        None => I16x8::zero(),
    }
}

fn stages_4(c: &Coeffs, m: &[[i16; 4]; 4], basis: &[Pairs; 2], bd_shift: u32, to: &mut AddTo<'_>) {
    // Coefficient rows 0 and 1, and 2 and 3, by column.
    let (a, b) = (Pairs::zip_halves(row(c, 0)), Pairs::zip_halves(row(c, 8)));
    let round = I32x4::splat(1 << (SHIFT_1 - 1));
    let column = |y: usize| {
        let sum = a.mul_add(Factors::new(m[0][y], m[1][y]), round);
        b.mul_add(Factors::new(m[2][y], m[3][y]), sum).shr(SHIFT_1)
    };
    let g = [column(0).narrow(column(1)), column(2).narrow(column(3))];
    let round = I32x4::splat(1 << (bd_shift - 1));
    for (i, g) in g.into_iter().enumerate() {
        let [f0, f1, f2, f3] = g.neighbour_factors();
        let first = basis[1].mul_add(f1, basis[0].mul_add(f0, round));
        let second = basis[1].mul_add(f3, basis[0].mul_add(f2, round));
        to.four(2 * i, first.shr(bd_shift));
        to.four(2 * i + 1, second.shr(bd_shift));
    }
}

/// Both stages for an `N`-point DCT with the matrix `m`.
fn stages<const N: usize, const V: usize, const Q: usize>(
    c: &Coeffs,
    m: &[[i16; N]; N],
    basis: &Basis<V, Q>,
    bd_shift: u32,
    (rows, cols): (usize, usize),
    to: &mut AddTo<'_>,
) {
    const { assert!(V == N / 8 && Q == N / 4) }
    let (row_twos, col_twos) = (rows.div_ceil(4).min(Q), cols.div_ceil(4).min(Q));
    let mut g = [[I16x8::zero(); V]; N];
    for v in 0..col_twos.div_ceil(2).min(V) {
        columns::<N, V, Q>(c, m, row_twos, v, &mut g);
    }
    let round = I32x4::splat(1 << (bd_shift - 1));
    for (y, g) in g.iter().enumerate() {
        let (mut e, mut o) = ([round; V], [I32x4::splat(0); V]);
        let mut add = |k: usize, even: Factors, odd: Factors| {
            for i in 0..V {
                e[i] = basis.even[k][i].mul_add(even, e[i]);
                o[i] = basis.odd[k][i].mul_add(odd, o[i]);
            }
        };
        for k in (0..col_twos).step_by(2) {
            let [e0, e1, o0, o1] = g[k / 2].even_and_odd_factors();
            add(k, e0, o0);
            if k + 1 < col_twos {
                add(k + 1, e1, o1);
            }
        }
        // Lanes 0 to N / 2, and the mirrored rest.
        let out = |i: usize| {
            if i < V {
                (e[i] + o[i]).shr(bd_shift)
            } else {
                let i = 2 * V - 1 - i;
                (e[i] - o[i]).shr(bd_shift).reverse()
            }
        };
        for x in 0..V {
            to.eight(8 * x, y, out(2 * x), out(2 * x + 1));
        }
    }
}

/// The first stage for the eight columns from `8 * v`.
#[inline(always)]
fn columns<const N: usize, const V: usize, const Q: usize>(
    c: &Coeffs,
    m: &[[i16; N]; N],
    row_twos: usize,
    v: usize,
    g: &mut [[I16x8; V]; N],
) {
    let none = [Pairs::new([0; 4], [0; 4]); 2];
    let mut src = [[none; 2]; Q];
    for (k, s) in src.iter_mut().enumerate().take(row_twos) {
        let r = |j: usize| row(c, (4 * k + j) * N + 8 * v);
        *s = [Pairs::zip(r(0), r(2)), Pairs::zip(r(1), r(3))];
    }
    let (round, zero) = (I32x4::splat(1 << (SHIFT_1 - 1)), I32x4::splat(0));
    for y in 0..N / 2 {
        let (mut e, mut o) = ([round; 2], [zero; 2]);
        for ([even, odd], m) in src.iter().zip(m.chunks_exact(4)).take(row_twos) {
            let by = Factors::new(m[0][y], m[2][y]);
            e = [even[0].mul_add(by, e[0]), even[1].mul_add(by, e[1])];
            let by = Factors::new(m[1][y], m[3][y]);
            o = [odd[0].mul_add(by, o[0]), odd[1].mul_add(by, o[1])];
        }
        let low = |v: I32x4| v.shr(SHIFT_1);
        g[y][v] = low(e[0] + o[0]).narrow(low(e[1] + o[1]));
        g[N - 1 - y][v] = low(e[0] - o[0]).narrow(low(e[1] - o[1]));
    }
}
