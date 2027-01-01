//! What the tests hold the engine to: the decoder as clause 9.3.4.3 writes it,
//! one bit of the stream at a time.

use super::NUM_CTX;
use super::engine::initial_contexts;
use super::tables::{RANGE_TAB_LPS, TRANS_IDX_LPS, TRANS_IDX_MPS};

/// The arithmetic decoder of the clause, with the specification's variables.
pub struct Reference<'a> {
    data: &'a [u8],
    /// The next bit to read.
    pub pos: usize,
    /// `ivlCurrRange`.
    pub range: u32,
    /// `ivlOffset`.
    pub offset: u32,
    pub ctx: [u8; NUM_CTX],
}

impl<'a> Reference<'a> {
    pub fn new(data: &'a [u8], qp: i32) -> Reference<'a> {
        let mut r = Reference {
            data,
            pos: 0,
            range: 510,
            offset: 0,
            ctx: initial_contexts(qp),
        };
        for _ in 0..9 {
            r.read_bit();
        }
        r
    }

    /// `read_bits(1)` into `ivlOffset`; zeros follow the end of the stream.
    fn read_bit(&mut self) {
        let byte = self.data.get(self.pos / 8).copied().unwrap_or(0);
        self.offset = (self.offset << 1) | u32::from((byte >> (7 - self.pos % 8)) & 1);
        self.pos += 1;
    }

    /// `DecodeDecision` (9.3.4.3.2).
    pub fn decision(&mut self, ctx_idx: usize) -> u32 {
        let s = self.ctx[ctx_idx];
        let (state, mut mps) = (usize::from(s >> 1), u32::from(s & 1));
        let lps = u32::from(RANGE_TAB_LPS[state][((self.range >> 6) & 3) as usize]);
        self.range -= lps;
        let (bin, next) = if self.offset >= self.range {
            let bin = 1 - mps;
            self.offset -= self.range;
            self.range = lps;
            if state == 0 {
                mps = 1 - mps;
            }
            (bin, TRANS_IDX_LPS[state])
        } else {
            (mps, TRANS_IDX_MPS[state])
        };
        self.ctx[ctx_idx] = (next << 1) | mps as u8;
        while self.range < 256 {
            self.range <<= 1;
            self.read_bit();
        }
        bin
    }

    /// `DecodeBypass` (9.3.4.3.4).
    pub fn bypass(&mut self) -> u32 {
        self.read_bit();
        let bin = u32::from(self.offset >= self.range);
        self.offset -= self.range * bin;
        bin
    }
}
