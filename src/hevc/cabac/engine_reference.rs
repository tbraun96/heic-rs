//! What the tests hold the engine to: the decision as the clause writes it, and the whole state.

use super::Cabac;
use crate::hevc::cabac::tables::{RANGE_TAB_LPS, TRANS_IDX_LPS, TRANS_IDX_MPS};

impl Cabac<'_> {
    /// `DecodeDecision` as clause 9.3.4.3.2 writes it, a branch on the bin:
    /// what the tests hold [`Cabac::decision`] to.
    pub(in crate::hevc::cabac) fn decision_reference(&mut self, ctx_idx: usize) -> u32 {
        let s = self.ctx[ctx_idx];
        let state = ((s >> 1) & 63) as usize;
        let mps = u32::from(s & 1);
        let lps = u32::from(RANGE_TAB_LPS[state][((self.range >> 6) & 3) as usize]);
        let range = self.range - lps;
        let scaled = range << 7;
        if self.value < scaled {
            self.ctx[ctx_idx] = (TRANS_IDX_MPS[state] << 1) | (s & 1);
            if range < 256 {
                self.range = range << 1;
                self.shift_one();
            } else {
                self.range = range;
            }
            mps
        } else {
            self.value -= scaled;
            let shift = lps.leading_zeros() - 23;
            self.range = lps << shift;
            self.value <<= shift;
            self.bits_needed += shift as i32;
            if self.bits_needed >= 0 {
                let b = self.fetch();
                self.value |= b << self.bits_needed;
                self.bits_needed -= 8;
            }
            let new_mps = if state == 0 { 1 - mps } else { mps };
            self.ctx[ctx_idx] = (TRANS_IDX_LPS[state] << 1) | new_mps as u8;
            1 - mps
        }
    }

    /// The engine's whole state, for the tests to compare two engines by.
    pub(in crate::hevc::cabac) fn snapshot(&self) -> (usize, u32, u32, i32) {
        (self.next, self.range, self.value, self.bits_needed)
    }
}
