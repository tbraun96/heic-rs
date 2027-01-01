//! The colour of a picture comes from the parameter set its slice uses.

#[path = "../tests/common/mod.rs"]
pub(crate) mod common;

use common::synth::*;
use common::*;

use crate::hevc::synth;

fn bits(bytes: &[u8]) -> Vec<u8> {
    bytes
        .iter()
        .flat_map(|b| (0..8).rev().map(move |i| (b >> i) & 1))
        .collect()
}

fn ue(v: u32) -> Vec<u8> {
    let s = format!("{:b}", v + 1);
    let mut out = vec![0; s.len() - 1];
    out.extend(s.bytes().map(|b| b - b'0'));
    out
}

fn pack(b: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; b.len().div_ceil(8)];
    for (i, bit) in b.iter().enumerate() {
        out[i / 8] |= bit << (7 - i % 8);
    }
    out
}

fn content(bytes: &[u8]) -> Vec<u8> {
    let mut b = bits(bytes);
    while b.last() == Some(&0) {
        b.pop();
    }
    b.pop();
    b
}

fn finish(kind: u8, mut b: Vec<u8>) -> Vec<u8> {
    b.push(1);
    synth::to_nal(kind, &pack(&b))
}

fn replace(b: &mut Vec<u8>, at: usize, v: u32) {
    b.splice(at..at + 1, ue(v));
}

/// 64x64 8-bit 4:2:0 SPS with the given id and an optional VUI colour signal.
fn sps(id: u32, signal: Option<(bool, [u8; 3])>) -> Vec<u8> {
    let mut b = content(&synth::build_sps(64, 64, 1, 8));
    assert_eq!(&b[b.len() - 2..], &[0, 0]);
    b.truncate(b.len() - 2);
    if let Some((full_range, description)) = signal {
        b.extend([1, 0, 0, 1]); // vui present, aspect ratio, overscan, signal type
        b.extend([1, 0, 1]); // video format unspecified
        b.push(u8::from(full_range));
        b.push(1); // colour description present
        for c in description {
            b.extend((0..8).rev().map(|i| (c >> i) & 1));
        }
        b.extend([0; 7]); // remaining VUI flags
        b.push(0); // sps_extension_present_flag
    } else {
        b.extend([0, 0]);
    }
    replace(&mut b, 104, id);
    finish(33, b)
}

fn pps(id: u32, sps_id: u32) -> Vec<u8> {
    let mut b = content(&synth::build_pps());
    replace(&mut b, 1, sps_id);
    replace(&mut b, 0, id);
    finish(34, b)
}

type Signal = Option<(bool, [u8; 3])>;

const FULL: Signal = Some((true, [5, 6, 6]));
const LIMITED: Signal = Some((false, [1, 1, 1]));

/// A single picture or a one-tile grid. With `unused` present, the first PPS
/// (id 1) names an unused SPS, and the second PPS (id 0), which the slice
/// uses, names the active SPS.
fn image(unused: Option<Signal>, active: Signal, grid: bool, declared: bool) -> Vec<u8> {
    let (base, s) = synth::picture(64, 64);
    let mut nals: Vec<(u8, Vec<u8>)> = vec![(32, base[0].clone())];
    if let Some(unused) = unused {
        nals.push((33, sps(0, unused)));
        nals.push((33, sps(1, active)));
        nals.push((34, pps(1, 0)));
        nals.push((34, pps(0, 1)));
    } else {
        nals.push((33, sps(0, active)));
        nals.push((34, pps(0, 0)));
    }
    let refs: Vec<(u8, &[u8])> = nals.iter().map(|(k, v)| (*k, v.as_slice())).collect();
    let data = cat(&[&(s.len() as u32).to_be_bytes(), &s]);
    let mut props = vec![ispe(64, 64), hvcc(1, 8, &refs)];
    let mut assoc = vec![(1, true), (2, true)];
    if declared {
        props.push(bx(b"colr", &cat(&[b"nclx", &[0, 9, 0, 16, 0, 9, 0x80]])));
        assoc.push((3, true));
    }
    if grid {
        let g = grid_payload(1, 1, 64, 64);
        let payload = cat(&[&g, &data]);
        file(
            &[
                pitm(1),
                iinf(&[infe(1, b"grid", false), infe(2, b"hvc1", true)]),
                iref(&[iref_entry(b"dimg", 1, &[2])]),
                iprp_of(&props, &[(1, vec![(1, true)]), (2, assoc)]),
                bx(b"idat", &payload),
                iloc(&[
                    (1, 1, 0, g.len() as u32),
                    (2, 1, g.len() as u32, data.len() as u32),
                ]),
            ],
            &[],
        )
    } else {
        with_offset(
            file(
                &[
                    pitm(1),
                    iinf(&[infe(1, b"hvc1", false)]),
                    iprp_of(&props, &[(1, assoc)]),
                    iloc(&[(1, 0, 0, data.len() as u32)]),
                ],
                &data,
            ),
            data.len() as u32,
        )
    }
}

fn pixels(bytes: &[u8]) -> Vec<u8> {
    crate::decode(
        bytes,
        &crate::DecodeOptions::default().with_threads(Some(1)),
    )
    .expect("decodes")
    .data
}

#[test]
fn an_active_sps_without_colour_uses_the_fallback() {
    for grid in [false, true] {
        let fallback = pixels(&image(None, None, grid, false));
        let full = pixels(&image(None, FULL, grid, false));
        assert_ne!(fallback[..3], full[..3]);
        let mixed = pixels(&image(Some(FULL), None, grid, false));
        assert_eq!(
            mixed[..3],
            fallback[..3],
            "grid={grid}, mixed={:?}, fallback={:?}, unused={:?}",
            &mixed[..3],
            &fallback[..3],
            &full[..3]
        );
    }
}

#[test]
fn colour_follows_the_active_sps_and_container_colour_still_wins() {
    for grid in [false, true] {
        for (unused, active) in [
            (None, FULL),
            (FULL, LIMITED),
            (LIMITED, FULL),
            (None, None),
            (FULL, FULL),
        ] {
            assert_eq!(
                pixels(&image(Some(unused), active, grid, false)),
                pixels(&image(None, active, grid, false)),
                "grid={grid}, unused={unused:?}, active={active:?}"
            );
            assert_eq!(
                pixels(&image(Some(unused), active, grid, true)),
                pixels(&image(None, FULL, grid, true)),
                "declared colour, grid={grid}"
            );
        }
    }
}
