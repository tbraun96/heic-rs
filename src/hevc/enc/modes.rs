//! Signalling intra prediction modes (clauses 7.3.8.5 and 8.4.2), written.

use super::cabac::Writer;
use super::pic::Pic;
use crate::hevc::cabac::off;

/// `INTRA_PLANAR`, `INTRA_DC` and the vertical `INTRA_ANGULAR26`.
const PLANAR: u8 = 0;
const DC: u8 = 1;
const VER: u8 = 26;

/// `candModeList` for the prediction block at luma `(x, y)` (clause 8.4.2).
pub fn candidates(pic: &Pic, x: usize, y: usize) -> [u8; 3] {
    let ctb_mask = (1usize << pic.ctb_log2) - 1;
    let a = if pic.available(x as isize - 1, y as isize) {
        pic.mode_at(x - 1, y)
    } else {
        DC
    };
    let b = if y & ctb_mask != 0 && pic.available(x as isize, y as isize - 1) {
        pic.mode_at(x, y - 1)
    } else {
        DC
    };
    if a == b {
        if a < 2 {
            [PLANAR, DC, VER]
        } else {
            [a, 2 + ((a + 29) % 32), 2 + ((a - 2 + 1) % 32)]
        }
    } else {
        let third = if a != PLANAR && b != PLANAR {
            PLANAR
        } else if a != DC && b != DC {
            DC
        } else {
            VER
        };
        [a, b, third]
    }
}

/// How one luma mode is coded: an index into the candidates, or `rem_intra_luma_pred_mode`.
#[derive(Clone, Copy)]
pub enum Coded {
    Mpm(u8),
    Rem(u8),
}

impl Coded {
    /// The coding of `mode` given its candidate list.
    pub fn of(mode: u8, cands: [u8; 3]) -> Coded {
        if let Some(i) = cands.iter().position(|&c| c == mode) {
            return Coded::Mpm(i as u8);
        }
        let below = cands.iter().filter(|&&c| c < mode).count() as u8;
        Coded::Rem(mode - below)
    }

    /// Bins this coding costs, for mode decision.
    pub fn bits(self) -> u32 {
        match self {
            Coded::Mpm(0) => 1,
            Coded::Mpm(_) => 2,
            Coded::Rem(_) => 6,
        }
    }
}

/// Writes the luma modes of one coding unit: every `prev_intra_luma_pred_flag`
/// first, then every `mpm_idx` or `rem_intra_luma_pred_mode`.
pub fn write_luma(w: &mut Writer, coded: &[Coded]) {
    for c in coded {
        w.decision(off::PREV_INTRA, u32::from(matches!(c, Coded::Mpm(_))));
    }
    for c in coded {
        match *c {
            Coded::Mpm(0) => w.bypass(0),
            Coded::Mpm(i) => w.bypass_bits(0b10 | u32::from(i == 2), 2),
            Coded::Rem(r) => w.bypass_bits(u32::from(r), 5),
        }
    }
}

/// Writes `intra_chroma_pred_mode = 4`: chroma takes the luma mode.
pub fn write_chroma_dm(w: &mut Writer) {
    w.decision(off::INTRA_CHROMA, 0);
}
