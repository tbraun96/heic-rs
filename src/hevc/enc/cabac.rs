//! The CABAC arithmetic encoder (clause 9.3.4.4), writing bytes directly.
//!
//! The coder keeps `low` scaled up by a running bit count instead of emitting
//! one bit at a time. Whole bytes leave the register once twelve or more
//! bits are pending; a byte of `0xff` is held back, because a later carry can
//! still turn it into `0x00` and increment the byte before it. One context
//! decision is a table lookup for the LPS range, one for the next state, and
//! a count of leading zeros for the renormalisation shift.

use crate::hevc::cabac::tables::{NEXT_CTX, RANGE_TAB_LPS};
use crate::hevc::cabac::{NUM_CTX, initial_contexts};
use alloc::vec::Vec;

/// A CABAC encoder for one slice segment's data.
pub struct Writer {
    low: u32,
    range: u32,
    bits_left: i32,
    buffered: u32,
    pending: u32,
    out: Vec<u8>,
    ctx: [u8; NUM_CTX],
}

impl Writer {
    /// A writer whose contexts are initialised for an I slice at `qp`.
    pub fn new(qp: i32, capacity: usize) -> Writer {
        Writer {
            low: 0,
            range: 510,
            bits_left: 23,
            buffered: 0xff,
            pending: 0,
            out: Vec::with_capacity(capacity),
            ctx: initial_contexts(qp),
        }
    }

    /// Encodes one context-coded bin with context `idx`.
    ///
    /// Without a branch on the bin: the MPS range is never below 128, so
    /// whichever sub-range is kept, counting its leading zeros gives the
    /// renormalisation shift, 0 or 1 after an MPS and up to 6 after an LPS.
    #[inline(always)]
    pub fn decision(&mut self, idx: usize, bin: u32) {
        let s = self.ctx[idx];
        let lps = u32::from(RANGE_TAB_LPS[usize::from(s >> 1)][((self.range >> 6) & 3) as usize]);
        let mps_range = self.range - lps;
        let is_lps = (bin ^ u32::from(s & 1)) & 1;
        self.ctx[idx] = NEXT_CTX[((is_lps as usize) << 7) | usize::from(s & 127)];
        let mask = 0u32.wrapping_sub(is_lps);
        let kept = (lps & mask) | (mps_range & !mask);
        let shift = kept.leading_zeros() - 23;
        self.low = (self.low + (mps_range & mask)) << shift;
        self.range = kept << shift;
        self.bits_left -= shift as i32;
        self.flush_bytes();
    }

    /// Encodes one bypass bin.
    #[inline(always)]
    pub fn bypass(&mut self, bin: u32) {
        self.low = (self.low << 1) + (self.range & 0u32.wrapping_sub(bin & 1));
        self.bits_left -= 1;
        self.flush_bytes();
    }

    /// Encodes the low `n` bits of `value` as bypass bins, most significant first.
    #[inline]
    pub fn bypass_bits(&mut self, value: u32, n: u32) {
        let mut n = n;
        while n > 8 {
            n -= 8;
            self.bypass_chunk((value >> n) & 0xff, 8);
        }
        if n > 0 {
            self.bypass_chunk(value & ((1u32 << n) - 1), n);
        }
    }

    #[inline(always)]
    fn bypass_chunk(&mut self, value: u32, n: u32) {
        self.low = (self.low << n) + self.range * value;
        self.bits_left -= n as i32;
        self.flush_bytes();
    }

    /// Encodes one bin with the terminating probability.
    pub fn terminate(&mut self, bin: u32) {
        self.range -= 2;
        if bin != 0 {
            self.low += self.range;
            self.low <<= 7;
            self.range = 2 << 7;
            self.bits_left -= 7;
        } else if self.range >= 256 {
            return;
        } else {
            self.low <<= 1;
            self.range <<= 1;
            self.bits_left -= 1;
        }
        self.flush_bytes();
    }

    #[inline(always)]
    fn flush_bytes(&mut self) {
        if self.bits_left < 12 {
            self.write_out();
        }
    }

    fn write_out(&mut self) {
        let lead = self.low >> (24 - self.bits_left);
        self.bits_left += 8;
        self.low &= u32::MAX >> self.bits_left;
        if lead == 0xff {
            self.pending += 1;
            return;
        }
        if self.pending > 0 {
            let carry = lead >> 8;
            self.out.push((self.buffered + carry) as u8);
            let fill = (0xff + carry) as u8;
            for _ in 1..self.pending {
                self.out.push(fill);
            }
        }
        self.pending = 1;
        self.buffered = lead & 0xff;
    }

    /// Flushes the coder after a terminating bin of 1, then appends
    /// `rbsp_slice_segment_trailing_bits()`: the stop bit and zero alignment.
    pub fn finish(mut self) -> Vec<u8> {
        if (self.low >> (32 - self.bits_left)) != 0 {
            self.out.push((self.buffered + 1) as u8);
            for _ in 1..self.pending {
                self.out.push(0x00);
            }
            self.low -= 1 << (32 - self.bits_left);
        } else {
            if self.pending > 0 {
                self.out.push(self.buffered as u8);
            }
            for _ in 1..self.pending {
                self.out.push(0xff);
            }
        }
        let n = (24 - self.bits_left) as u32;
        let tail = u64::from(self.low >> 8) & ((1u64 << n) - 1);
        // The tail, then the stop bit, then zeros to the byte boundary.
        let total = n + 1;
        let padded = total.div_ceil(8) * 8;
        let word = ((tail << 1) | 1) << (padded - total);
        for k in (0..padded / 8).rev() {
            self.out.push((word >> (8 * k)) as u8);
        }
        self.out
    }
}

#[cfg(test)]
#[path = "cabac_tests.rs"]
mod tests;
