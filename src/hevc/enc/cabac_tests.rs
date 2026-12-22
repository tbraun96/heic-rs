//! The byte-oriented writer must produce exactly the bytes of the bit-serial
//! reference encoder transcribed from clause 9.3.4.4, for any bin sequence.

use super::Writer;
use crate::hevc::cabac::NUM_CTX;
use crate::hevc::cabac::encoder::Enc;

fn xorshift(state: &mut u32) -> u32 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    x
}

/// Encodes the same random bins with both coders; `skew` biases the bins
/// towards 0, which drives long runs of `0xff` and carries through them.
fn same_bytes(seed: u32, qp: i32, n: usize, skew: u32) {
    let mut rng = seed;
    let mut fast = Writer::new(qp, 0);
    let mut reference = Enc::new(qp);
    for _ in 0..n {
        let r = xorshift(&mut rng);
        let bin = u32::from((r >> 4) % skew == 0);
        match r % 13 {
            0..=8 => {
                let idx = (r >> 8) as usize % NUM_CTX;
                fast.decision(idx, bin);
                reference.decision(idx, bin);
            }
            9 | 10 => {
                fast.bypass(bin);
                reference.bypass(bin);
            }
            11 => {
                let len = (r >> 20) % 17;
                let value = (r >> 3) & ((1u32 << len) - 1);
                fast.bypass_bits(value, len);
                for k in (0..len).rev() {
                    reference.bypass((value >> k) & 1);
                }
            }
            _ => {
                fast.terminate(0);
                reference.terminate(0);
            }
        }
    }
    fast.terminate(1);
    reference.terminate(1);
    assert_eq!(
        fast.finish(),
        reference.finish(),
        "seed {seed} qp {qp} skew {skew}"
    );
}

#[test]
fn writer_matches_the_reference_encoder_bit_for_bit() {
    for seed in 1..40u32 {
        for &skew in &[2u32, 7, 50] {
            same_bytes(
                seed,
                22 + (seed as i32 % 20),
                1 + (seed as usize * 397) % 5000,
                skew,
            );
        }
    }
}

#[test]
fn an_empty_slice_matches_too() {
    for qp in [0, 26, 51] {
        same_bytes(7, qp, 0, 2);
    }
}
