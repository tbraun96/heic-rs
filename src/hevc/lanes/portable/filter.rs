//! The operations of the deblocking filter.

use super::I32x4;
use core::array::from_fn;

impl I32x4 {
    /// Four samples.
    #[inline(always)]
    pub fn load_four(v: &[u16; 4]) -> I32x4 {
        I32x4(v.map(i32::from))
    }

    /// The lanes as samples, which they have to be in the range of.
    #[inline(always)]
    pub fn store_four(self, v: &mut [u16; 4]) {
        *v = self.0.map(|v| v as u16);
    }

    /// Column `j` of four rows of eight samples, for every `j`.
    #[inline(always)]
    pub fn columns(rows: [[u16; 8]; 4]) -> [I32x4; 8] {
        from_fn(|j| I32x4(from_fn(|i| i32::from(rows[i][j]))))
    }

    /// The four rows of eight samples with the columns `c`.
    #[inline(always)]
    pub fn rows(c: [I32x4; 8]) -> [[u16; 8]; 4] {
        from_fn(|i| from_fn(|j| c[j].0[i] as u16))
    }

    /// Lanes 0 and 3.
    #[inline(always)]
    pub fn ends(self) -> (i32, i32) {
        (self.0[0], self.0[3])
    }

    #[inline(always)]
    pub fn abs(self) -> I32x4 {
        I32x4(self.0.map(i32::wrapping_abs))
    }

    /// Every lane limited to the range from `low` to `high`.
    #[inline(always)]
    pub fn clip(self, low: I32x4, high: I32x4) -> I32x4 {
        I32x4(from_fn(|i| self.0[i].max(low.0[i]).min(high.0[i])))
    }

    /// The lane of `a` where that of `self` is below `limit`, else that of `b`.
    #[inline(always)]
    pub fn if_below(self, limit: I32x4, a: I32x4, b: I32x4) -> I32x4 {
        I32x4(from_fn(|i| {
            if self.0[i] < limit.0[i] {
                a.0[i]
            } else {
                b.0[i]
            }
        }))
    }

    /// Column `j` of four rows of four samples, for every `j`.
    #[inline(always)]
    pub fn columns_4(rows: [[u16; 4]; 4]) -> [I32x4; 4] {
        from_fn(|j| I32x4(from_fn(|i| i32::from(rows[i][j]))))
    }

    /// The four rows of two samples with the columns `self` and `b`.
    #[inline(always)]
    pub fn rows_2(self, b: I32x4) -> [[u16; 2]; 4] {
        from_fn(|i| [self.0[i] as u16, b.0[i] as u16])
    }
}
