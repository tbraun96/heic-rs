//! The lanes as arrays, for every target without its own version.

use core::array::from_fn;
use core::ops::{Add, Sub};

/// Eight 16-bit lanes, signed unless an operation says otherwise.
#[derive(Clone, Copy)]
pub struct I16x8([i16; 8]);

/// Four signed 32-bit lanes.
#[derive(Clone, Copy)]
pub struct I32x4([i32; 4]);

/// The lanes of both.
#[inline(always)]
fn join(a: I32x4, b: I32x4) -> [i32; 8] {
    let ([a, b, c, d], [e, f, g, h]) = (a.0, b.0);
    [a, b, c, d, e, f, g, h]
}

impl I16x8 {
    #[inline(always)]
    pub fn load(v: &[i16; 8]) -> I16x8 {
        I16x8(*v)
    }

    #[inline(always)]
    pub fn zero() -> I16x8 {
        I16x8([0; 8])
    }

    /// Lanes 0 and 2, and 4 and 6; then 1 and 3, and 5 and 7.
    #[inline(always)]
    pub fn even_and_odd_factors(self) -> [Factors; 4] {
        let v = self.0;
        [(0, 2), (4, 6), (1, 3), (5, 7)].map(|(a, b)| Factors::new(v[a], v[b]))
    }

    /// Every lane with its neighbour: 0 and 1, 2 and 3, and so on.
    #[inline(always)]
    pub fn neighbour_factors(self) -> [Factors; 4] {
        let v = self.0;
        [(0, 1), (2, 3), (4, 5), (6, 7)].map(|(a, b)| Factors::new(v[a], v[b]))
    }
}

/// Two factors for [`Pairs::mul_add`].
#[derive(Clone, Copy)]
pub struct Factors(i16, i16);

impl Factors {
    #[inline(always)]
    pub fn new(a: i16, b: i16) -> Factors {
        Factors(a, b)
    }
}

/// Four pairs of signed 16-bit numbers.
#[derive(Clone, Copy)]
pub struct Pairs([i16; 4], [i16; 4]);

impl Pairs {
    /// The pairs `(a[i], b[i])`.
    pub const fn new(a: [i16; 4], b: [i16; 4]) -> Pairs {
        Pairs(a, b)
    }

    /// The pairs of the first four lanes of `a` and `b`, and of the last four.
    #[inline(always)]
    pub fn zip(a: I16x8, b: I16x8) -> [Pairs; 2] {
        let half = |v: I16x8, at: usize| from_fn(|i| v.0[at + i]);
        [Pairs(half(a, 0), half(b, 0)), Pairs(half(a, 4), half(b, 4))]
    }

    /// The pairs of lanes `i` and `4 + i` of `v`.
    #[inline(always)]
    pub fn zip_halves(v: I16x8) -> Pairs {
        Pairs(from_fn(|i| v.0[i]), from_fn(|i| v.0[4 + i]))
    }

    /// `sum` plus, for every pair, its first number times the first factor and
    /// its second number times the second.
    #[inline(always)]
    pub fn mul_add(self, by: Factors, sum: I32x4) -> I32x4 {
        let mut out = sum.0;
        for (o, v) in out.iter_mut().zip(self.0) {
            *o = o.wrapping_add(i32::from(v) * i32::from(by.0));
        }
        for (o, v) in out.iter_mut().zip(self.1) {
            *o = o.wrapping_add(i32::from(v) * i32::from(by.1));
        }
        I32x4(out)
    }
}

impl I32x4 {
    #[inline(always)]
    pub fn splat(v: i32) -> I32x4 {
        I32x4([v; 4])
    }

    #[cfg(test)]
    pub fn to_array(self) -> [i32; 4] {
        self.0
    }

    /// Every lane shifted right arithmetically by `n`, below 32.
    #[inline(always)]
    pub fn shr(self, n: u32) -> I32x4 {
        I32x4(self.0.map(|v| v >> (n & 31)))
    }

    /// The lanes in reverse order.
    #[inline(always)]
    pub fn reverse(self) -> I32x4 {
        let [a, b, c, d] = self.0;
        I32x4([d, c, b, a])
    }

    /// The lanes of `self`, then those of `b`, clipped to 16 bits.
    #[inline(always)]
    pub fn narrow(self, b: I32x4) -> I16x8 {
        let clip = |v: i32| v.clamp(-32768, 32767) as i16;
        I16x8(from_fn(|i| {
            clip(if i < 4 { self.0[i] } else { b.0[i - 4] })
        }))
    }

    /// Adds `self` and `high` to the eight samples of `row`, clips the sums to
    /// `0..=max` and stores them back.
    #[inline(always)]
    pub fn add_to_row(self, high: I32x4, row: &mut [u16; 8], max: u16) {
        for (v, r) in row.iter_mut().zip(join(self, high)) {
            *v = (i32::from(*v) + r).clamp(0, i32::from(max)) as u16;
        }
    }

    /// [`Self::add_to_row`] for four samples.
    #[inline(always)]
    pub fn add_to_four(self, row: &mut [u16; 4], max: u16) {
        for (v, r) in row.iter_mut().zip(self.0) {
            *v = (i32::from(*v) + r).clamp(0, i32::from(max)) as u16;
        }
    }
}

impl Add for I32x4 {
    type Output = I32x4;
    #[inline(always)]
    fn add(self, b: I32x4) -> I32x4 {
        I32x4(from_fn(|i| self.0[i].wrapping_add(b.0[i])))
    }
}

impl Sub for I32x4 {
    type Output = I32x4;
    #[inline(always)]
    fn sub(self, b: I32x4) -> I32x4 {
        I32x4(from_fn(|i| self.0[i].wrapping_sub(b.0[i])))
    }
}
