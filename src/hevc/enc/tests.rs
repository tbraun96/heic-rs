//! The encoder against this crate's decoder: lossless pictures must decode to
//! exactly the samples they were made from.

use super::{Config, Plane, Signal, encode};
use crate::hevc::decode_still;
use alloc::vec::Vec;

const GBR: Signal = Signal {
    primaries: 1,
    transfer: 13,
    matrix: 0,
    full_range: true,
};

fn xorshift(state: &mut u32) -> u32 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    x
}

/// A plane of `w` x `h` samples: a gradient with noise of amplitude `noise`.
fn plane(w: usize, h: usize, seed: u32, noise: u32) -> Vec<u8> {
    let mut rng = seed.max(1);
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let base = (x * 255 / w.max(1) + y * 97 / h.max(1) + seed as usize) as u32;
            let n = if noise == 0 {
                0
            } else {
                xorshift(&mut rng) % noise
            };
            out.push(((base + n) & 255) as u8);
        }
    }
    out
}

/// Pads a `w` x `h` plane to `cw` x `ch` by repeating its last column and row.
fn pad(src: &[u8], w: usize, h: usize, cw: usize, ch: usize) -> Plane {
    let mut data = Vec::with_capacity(cw * ch);
    for y in 0..ch {
        let row = &src[y.min(h - 1) * w..y.min(h - 1) * w + w];
        data.extend_from_slice(row);
        data.extend(core::iter::repeat_n(row[w - 1], cw - w));
    }
    Plane {
        data,
        width: cw,
        height: ch,
    }
}

fn round_trip(w: usize, h: usize, chroma: u8, noise: u32) {
    let cfg = Config::new(w, h, chroma, true, 26, GBR);
    let comps = if chroma == 0 { 1 } else { 3 };
    let srcs: Vec<Vec<u8>> = (0..comps)
        .map(|c| plane(w, h, 11 + c as u32 * 31, noise))
        .collect();
    let planes: Vec<Plane> = srcs
        .iter()
        .map(|s| pad(s, w, h, cfg.coded_width, cfg.coded_height))
        .collect();
    let coded = encode(&cfg, &planes, Some(1)).expect("encodes");
    let slices: Vec<&[u8]> = coded.slices.iter().map(|s| s.as_slice()).collect();
    let frame = decode_still(&[&coded.vps, &coded.sps, &coded.pps], &slices).expect("decodes");
    assert_eq!((frame.width as usize, frame.height as usize), (w, h));
    let got = [&frame.y, &frame.cb, &frame.cr];
    for c in 0..comps {
        let stride = if c == 0 {
            frame.y_stride
        } else {
            frame.c_stride
        } as usize;
        for y in 0..h {
            for x in 0..w {
                assert_eq!(
                    got[c][y * stride + x],
                    u16::from(srcs[c][y * w + x]),
                    "{w}x{h} chroma {chroma} noise {noise}: component {c} at ({x}, {y})"
                );
            }
        }
    }
}

#[test]
fn lossless_444_round_trips_exactly() {
    for &(w, h) in &[
        (1, 1),
        (8, 8),
        (16, 16),
        (17, 13),
        (64, 48),
        (33, 70),
        (130, 9),
        (40, 300),
    ] {
        for noise in [0, 3, 40, 256] {
            round_trip(w, h, 3, noise);
        }
    }
}

#[test]
fn lossless_monochrome_round_trips_exactly() {
    for &(w, h) in &[(1, 1), (17, 13), (64, 64), (100, 37)] {
        for noise in [0, 7, 256] {
            round_trip(w, h, 0, noise);
        }
    }
}
