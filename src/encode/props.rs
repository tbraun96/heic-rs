//! The boxes of the HEIF container that describe one image: its decoder
//! configuration and properties (ISO/IEC 23008-12, 6.5; ISO/IEC 14496-15, 8.3.3).

use super::heif::Layer;
use crate::hevc::enc::{Coded, Signal};
use alloc::vec::Vec;

/// Appends a box: size, type, then whatever `body` writes.
pub(super) fn bx(out: &mut Vec<u8>, kind: &[u8; 4], body: impl FnOnce(&mut Vec<u8>)) {
    let at = out.len();
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(kind);
    body(out);
    let size = (out.len() - at) as u32;
    out[at..at + 4].copy_from_slice(&size.to_be_bytes());
}

/// Appends a full box: [`bx`] with a version and flags.
pub(super) fn full(
    out: &mut Vec<u8>,
    kind: &[u8; 4],
    version: u8,
    flags: u32,
    body: impl FnOnce(&mut Vec<u8>),
) {
    bx(out, kind, |o| {
        o.extend_from_slice(&((u32::from(version) << 24) | flags).to_be_bytes());
        body(o);
    });
}

pub(super) fn hvcc(out: &mut Vec<u8>, c: &Coded, chroma: u8) {
    bx(out, b"hvcC", |o| {
        o.push(1); // configurationVersion
        o.extend_from_slice(&c.ptl);
        o.extend_from_slice(&[0xf0, 0x00, 0xfc, 0xfc | chroma, 0xf8, 0xf8, 0, 0]);
        o.push(0x0f); // one temporal layer, nested, four-byte lengths
        o.push(3);
        for (nal_type, nal) in [(32u8, &c.vps), (33, &c.sps), (34, &c.pps)] {
            o.push(0x80 | nal_type);
            o.extend_from_slice(&1u16.to_be_bytes());
            o.extend_from_slice(&(nal.len() as u16).to_be_bytes());
            o.extend_from_slice(nal);
        }
    });
}

pub(super) fn ispe(out: &mut Vec<u8>, w: u32, h: u32) {
    full(out, b"ispe", 0, 0, |o| {
        o.extend_from_slice(&w.to_be_bytes());
        o.extend_from_slice(&h.to_be_bytes());
    });
}

pub(super) fn pixi(out: &mut Vec<u8>, channels: u8) {
    full(out, b"pixi", 0, 0, |o| {
        o.push(channels);
        o.extend(core::iter::repeat_n(8u8, usize::from(channels)));
    });
}

pub(super) fn colr(out: &mut Vec<u8>, s: Signal) {
    bx(out, b"colr", |o| {
        o.extend_from_slice(b"nclx");
        for v in [s.primaries, s.transfer, s.matrix] {
            o.extend_from_slice(&u16::from(v).to_be_bytes());
        }
        o.push(if s.full_range { 0x80 } else { 0 });
    });
}

/// `clap`: keep the top-left `w` x `h` of a `full_w` x `full_h` picture.
/// The offsets are of the aperture's centre from the picture's, as fractions.
pub(super) fn clap(out: &mut Vec<u8>, w: u32, h: u32, full_w: u32, full_h: u32) {
    bx(out, b"clap", |o| {
        let off = |crop: u32, full: u32| (crop as i32 - full as i32, 2i32);
        let (hn, hd) = off(w, full_w);
        let (vn, vd) = off(h, full_h);
        for v in [w as i32, 1, h as i32, 1, hn, hd, vn, vd] {
            o.extend_from_slice(&v.to_be_bytes());
        }
    });
}

/// The `grid` item's payload (ISO/IEC 23008-12, 6.6.2.3).
pub(super) fn grid_data(l: &Layer, w: u32, h: u32) -> Vec<u8> {
    let wide = w > 0xffff || h > 0xffff;
    let mut d = alloc::vec![0, u8::from(wide), (l.rows - 1) as u8, (l.columns - 1) as u8];
    if wide {
        d.extend_from_slice(&w.to_be_bytes());
        d.extend_from_slice(&h.to_be_bytes());
    } else {
        d.extend_from_slice(&(w as u16).to_be_bytes());
        d.extend_from_slice(&(h as u16).to_be_bytes());
    }
    d
}
