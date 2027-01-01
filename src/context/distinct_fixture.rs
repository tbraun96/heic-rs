//! Synthetic grids whose cells may repeat the same coded tile.

use crate::decode::active_colour_tests::common;

use common::synth::*;
use common::*;

/// A `colr` box carrying an ICC profile.
pub fn prof(profile: &[u8]) -> Vec<u8> {
    bx(b"colr", &cat(&[b"prof", profile]))
}

/// A `colr` box carrying an `nclx` with the given primaries.
pub fn nclx(primaries: u16) -> Vec<u8> {
    bx(
        b"colr",
        &cat(&[
            b"nclx",
            &primaries.to_be_bytes(),
            &1u16.to_be_bytes(),
            &1u16.to_be_bytes(),
            &[0x80],
        ]),
    )
}

/// Rows and columns whose product is the number of cells.
pub fn shape(cells: usize) -> (u32, u32) {
    for rows in 1..=256u32 {
        if cells % rows as usize == 0 && (1..=256).contains(&(cells / rows as usize)) {
            return (rows, (cells / rows as usize) as u32);
        }
    }
    panic!("no grid has {cells} cells");
}

/// A grid (item 1) listing `cells`. Tile item `2 + i` carries the properties
/// in `tiles[i]`, after its size and codec configuration. Unused items with
/// no properties are appended so that linear searches visit them when wanted.
pub fn grid(cells: &[u16], tiles: &[Vec<Vec<u8>>], grid_colr: Option<Vec<u8>>) -> Vec<u8> {
    grid_shaped(cells, tiles, grid_colr, None)
}

/// The same file, with grid dimensions that may disagree with the cell count.
pub fn grid_shaped(
    cells: &[u16],
    tiles: &[Vec<Vec<u8>>],
    grid_colr: Option<Vec<u8>>,
    declared: Option<(u32, u32)>,
) -> Vec<u8> {
    let (rows, columns) = match declared {
        Some(d) => d,
        None => shape(cells.len()),
    };
    let mut payload = vec![0, 0, (rows - 1) as u8, (columns - 1) as u8];
    payload.extend_from_slice(&4u16.to_be_bytes());
    payload.extend_from_slice(&2u16.to_be_bytes());

    let mut ipco = vec![ispe(4, 2), hvcc(1, 8, &[])];
    let mut entries = vec![infe(1, b"grid", false)];
    let mut first = vec![(1u8, true)];
    if let Some(c) = grid_colr {
        ipco.push(c);
        first.push((ipco.len() as u8, true));
    }
    let mut assoc = vec![(1u16, first)];
    let mut locations = vec![(1u16, 1u8, 0u32, payload.len() as u32)];
    for (i, extra) in tiles.iter().enumerate() {
        let id = 2 + i as u16;
        entries.push(infe(id, b"hvc1", true));
        let mut a = vec![(1u8, true), (2, true)];
        for c in extra {
            ipco.push(c.clone());
            a.push((ipco.len() as u8, true));
        }
        assoc.push((id, a));
        locations.push((id, 0, 0, 4));
    }
    file(
        &[
            pitm(1),
            iinf(&entries),
            iref(&[iref_entry(b"dimg", 1, cells)]),
            iprp_of(&ipco, &assoc),
            bx(b"idat", &payload),
            iloc(&locations),
        ],
        &[0; 4],
    )
}
