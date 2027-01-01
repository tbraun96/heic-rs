//! The arithmetic decoder proper (clause 9.3.4.3), without the context variables.
//!
//! `ivlOffset` is kept in the upper bits of a 64-bit word, scaled by
//! `1 << SCALE`, with the stream bits that follow it waiting beneath. Every
//! comparison the specification makes on `ivlOffset` is made on the whole word
//! against the scaled range, which is the same comparison because the waiting
//! bits are below the scaled range's resolution. The word takes six bytes at a
//! time, so nearly every bin is decoded without looking at the stream.
//!
//! An [`Arith`] is small and `Copy`: a loop that decodes many bins works on a
//! local copy, which the compiler can hold in registers, and puts it back.

use super::tables::{NEXT_CTX, RANGE_LPS, RECIPROCAL, RECIPROCAL_SHIFT};

/// Position of the lowest bit of `ivlOffset` in `value`.
const SCALE: u32 = 54;

/// Most bypass bins [`Arith::peek`] works out at once.
pub const PEEK: u32 = 16;

/// The registers of the arithmetic decoder and its place in the stream.
#[derive(Clone, Copy)]
pub struct Arith<'a> {
    data: &'a [u8],
    /// Index of the next byte to fetch.
    next: usize,
    range: u32,
    /// `ivlOffset << SCALE`, plus the stream bits that follow it.
    value: u64,
    /// How many valid stream bits `value` holds beneath `ivlOffset`.
    spare: i32,
}

/// Six bytes of `data` from `at`, the first one highest, zeros past the end.
#[cold]
fn last_bytes(data: &[u8], at: usize) -> u64 {
    (at..at + 6).fold(0, |w, i| {
        (w << 8) | u64::from(data.get(i).copied().unwrap_or(0))
    })
}

impl<'a> Arith<'a> {
    /// `initialization` (clause 9.3.2.5) at byte `at` of `data`.
    pub fn new(data: &'a [u8], at: usize) -> Arith<'a> {
        let mut a = Arith {
            data,
            next: at,
            range: 510,
            value: 0,
            spare: -9,
        };
        a.refill();
        a
    }

    /// `ivlOffset`.
    pub fn offset(&self) -> u32 {
        (self.value >> SCALE) as u32
    }

    /// `ivlCurrRange`.
    #[cfg(test)]
    pub fn range(&self) -> u32 {
        self.range
    }

    /// How many bits of `data` `ivlOffset` has taken in.
    #[inline]
    pub fn bit_pos(&self) -> usize {
        self.next * 8 - self.spare as usize
    }

    /// Fetches six bytes when `ivlOffset` itself has run short of bits.
    #[inline(always)]
    fn refill(&mut self) {
        if self.spare < 0 {
            let w = match self.data.get(self.next..self.next + 8) {
                Some(&[a, b, c, d, e, f, g, h]) => {
                    u64::from_be_bytes([a, b, c, d, e, f, g, h]) >> 16
                }
                _ => last_bytes(self.data, self.next),
            };
            // The first missing bit is bit `SCALE - 1 - spare`, and the first new one bit 47.
            self.value |= w << ((SCALE as i32 - 48 - self.spare) & 63);
            self.next += 6;
            self.spare += 48;
        }
    }

    /// Takes `n` more bits into `ivlOffset`.
    #[inline(always)]
    fn shift(&mut self, n: u32) {
        self.value <<= n & 63;
        self.spare -= n as i32;
        self.refill();
    }

    /// `DecodeDecision`: one bin with the context variable `ctx`.
    ///
    /// Whether the bin is the most or the least probable symbol is as good as
    /// random to a branch predictor, so both outcomes are computed and the
    /// right one selected with a mask, and the renormalisation (no shift, one
    /// shift, or up to six after the least probable symbol) is one shift by a
    /// count worked out from the new range.
    #[inline(always)]
    pub fn decision(&mut self, ctx: &mut u8) -> u32 {
        let s = *ctx & 127;
        let quarter = (self.range >> 6) & 3;
        let lps = u32::from(RANGE_LPS[usize::from(s >> 1) << 2 | quarter as usize]);
        let mps_range = self.range - lps;
        let scaled = u64::from(mps_range) << SCALE;
        let is_lps = u32::from(self.value >= scaled);
        self.value -= scaled & u64::from(is_lps).wrapping_neg();
        let range = mps_range ^ ((mps_range ^ lps) & is_lps.wrapping_neg());
        *ctx = NEXT_CTX[((is_lps as usize) << 7) | usize::from(s)];
        // The range is never zero: `| 1` tells the compiler so, and changes no
        // count. It ends at 256 or more: no shift or one after the most
        // probable symbol, at least one after the least.
        let shift = (range | 1).leading_zeros() - 23;
        self.range = range << shift;
        self.shift(shift);
        u32::from(s & 1) ^ is_lps
    }

    /// `DecodeBypass`: one bin with the equiprobable model.
    #[inline(always)]
    pub fn bypass(&mut self) -> u32 {
        self.shift(1);
        let scaled = u64::from(self.range) << SCALE;
        // Bypass bins are equiprobable, so a branch here mispredicts half the
        // time; a mask does the conditional subtraction instead.
        let bit = u32::from(self.value >= scaled);
        self.value -= scaled & u64::from(bit).wrapping_neg();
        bit
    }

    /// The next [`PEEK`] bypass bins, first one highest, without taking them.
    ///
    /// Decoding bypass bins one by one is long division: `n` of them are the
    /// quotient of `ivlOffset`, extended by the next `n` bits, and the range.
    /// The range has 255 possible values, so the division is a multiplication.
    #[inline(always)]
    pub fn peek(&mut self) -> u32 {
        if self.spare < PEEK as i32 {
            self.top_up();
        }
        let dividend = self.value >> (SCALE - PEEK);
        let reciprocal = u64::from(RECIPROCAL[(self.range & 255) as usize]);
        ((dividend * reciprocal) >> RECIPROCAL_SHIFT) as u32
    }

    /// Takes the first `n` of the bins `peeked` from [`Self::peek`].
    #[inline(always)]
    pub fn take(&mut self, peeked: u32, n: u32) {
        let bins = u64::from(peeked >> ((PEEK - n) & 31));
        self.value -= (bins * u64::from(self.range)) << ((SCALE - n) & 63);
        self.value <<= n & 63;
        self.spare -= n as i32;
    }

    /// Fetches four bytes, for when up to fifteen bits are still waiting.
    #[inline(always)]
    fn top_up(&mut self) {
        let w = match self.data.get(self.next..self.next + 4) {
            Some(&[a, b, c, d]) => u64::from(u32::from_be_bytes([a, b, c, d])),
            _ => last_bytes(self.data, self.next) >> 16,
        };
        self.value |= w << ((SCALE as i32 - 32 - self.spare) & 63);
        self.next += 4;
        self.spare += 32;
    }

    /// Decodes `n` bypass bins as an unsigned integer, most significant first.
    #[inline(always)]
    pub fn bypass_bits(&mut self, mut n: u32) -> u32 {
        let mut v = 0u32;
        while n > 0 {
            let some = n.min(PEEK);
            let bins = self.peek();
            self.take(bins, some);
            v = (v << some) | (bins >> ((PEEK - some) & 31));
            n -= some;
        }
        v
    }

    /// `DecodeTerminate`: true when the bin is 1, which takes no bits.
    #[inline]
    pub fn terminate(&mut self) -> bool {
        self.range -= 2;
        if self.value >= u64::from(self.range) << SCALE {
            return true;
        }
        if self.range < 256 {
            self.range <<= 1;
            self.shift(1);
        }
        false
    }
}
