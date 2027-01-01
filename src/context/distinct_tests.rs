//! Repeated grid tiles: the same answers, with one property read per item.

#[path = "distinct_fixture.rs"]
mod fixture;

use core::cell::RefCell;
use std::vec::Vec;

use super::Context;

use crate::error::Error;
use fixture::{grid, nclx, prof};

std::thread_local! {
    static READS: RefCell<Option<Vec<u32>>> = const { RefCell::new(None) };
}

pub(super) fn record_props(item: u32) {
    READS.with(|r| {
        if let Some(reads) = r.borrow_mut().as_mut() {
            reads.push(item);
        }
    });
}

/// Run `f` and return its result with the items whose properties it read.
fn counted<T>(f: impl FnOnce() -> T) -> (T, Vec<u32>) {
    READS.with(|r| *r.borrow_mut() = Some(Vec::new()));
    let out = f();
    let reads = READS.with(|r| r.borrow_mut().take().unwrap_or_default());
    (out, reads)
}

/// The largest grid the format can describe: 255 rows by 256 columns.
/// 256 by 256 would need 65,536 references, one more than a reference count holds.
const LARGEST: usize = 255 * 256;

#[test]
fn repeated_tiles_are_read_once_per_distinct_item() {
    let mut cells = vec![3u16; LARGEST];
    for (i, cell) in cells.iter_mut().enumerate() {
        *cell = [3, 2, 4][i % 3];
    }
    let bytes = grid(&cells, &[vec![], vec![], vec![]], None);
    let ctx = Context::open(&bytes).unwrap();

    let (icc, reads) = counted(|| ctx.declared_icc(1).unwrap());
    assert_eq!(icc, None);
    assert_eq!(reads, [1, 3, 2, 4]);

    let (colour, reads) = counted(|| ctx.declared_nclx(1).unwrap());
    assert_eq!(colour, None);
    assert_eq!(reads, [1, 3, 2, 4]);

    let (info, reads) = counted(|| crate::probe(&bytes).unwrap());
    assert!(!info.has_icc);
    // The grid's properties, the first tile's, then the ICC search.
    assert_eq!(reads, [1, 3, 1, 3, 2, 4]);
    // The mosaic itself keeps every cell.
    assert_eq!(ctx.grid(1).unwrap().unwrap().1.len(), LARGEST);
}

#[test]
fn a_grid_repeating_one_tile_probes_like_a_single_cell() {
    let tiles = [vec![nclx(9)]];
    let bytes = grid(&vec![2; LARGEST], &tiles, None);
    let single = grid(&[2], &tiles, None);
    let (info, reads) = counted(|| crate::probe(&bytes).unwrap());
    assert_eq!(reads, [1, 2, 1, 2]);

    let one = crate::probe(&single).unwrap();
    let g = info.grid.unwrap();
    assert_eq!((g.rows, g.columns), (255, 256));
    assert!(!info.has_icc);
    assert_eq!(
        (info.width, info.height, info.bit_depth, info.chroma),
        (one.width, one.height, one.bit_depth, one.chroma)
    );
    let ctx = Context::open(&bytes).unwrap();
    assert_eq!(ctx.declared_nclx(1).unwrap().map(|n| n.primaries), Some(9));

    let coloured = [vec![prof(b"profile"), nclx(5)]];
    let bytes = grid(&vec![2; LARGEST], &coloured, None);
    let (info, reads) = counted(|| crate::probe(&bytes).unwrap());
    assert!(info.has_icc);
    assert_eq!(reads, [1, 2, 1, 2]);
    let ctx = Context::open(&bytes).unwrap();
    assert_eq!(ctx.declared_icc(1).unwrap(), Some(&b"profile"[..]));
}

#[test]
fn first_occurrence_order_decides_the_colour() {
    let tiles = [
        vec![prof(b"second"), nclx(2)],
        vec![],
        vec![prof(b"fourth"), nclx(4)],
    ];
    // Items 2 and 4 both declare colour; item 4 comes first.
    let bytes = grid(&[3, 4, 3, 2, 4, 2], &tiles, None);
    let ctx = Context::open(&bytes).unwrap();
    let (icc, reads) = counted(|| ctx.declared_icc(1).unwrap());
    assert_eq!(icc, Some(&b"fourth"[..]));
    assert_eq!(reads, [1, 3, 4]);
    assert_eq!(ctx.declared_nclx(1).unwrap().map(|n| n.primaries), Some(4));

    // The grid's own declaration still wins.
    let bytes = grid(&[3, 4, 3, 2], &tiles, Some(prof(b"own")));
    let ctx = Context::open(&bytes).unwrap();
    let (icc, reads) = counted(|| ctx.declared_icc(1).unwrap());
    assert_eq!(icc, Some(&b"own"[..]));
    assert_eq!(reads, [1]);
}

#[test]
fn errors_are_still_found_in_the_original_order() {
    let bad = crate::decode::active_colour_tests::common::bx(b"colr", b"????");
    let tiles = [vec![], vec![bad.clone()], vec![prof(b"fourth"), nclx(4)]];
    let bytes = grid(&[2, 3, 2, 4, 3, 4], &tiles, None);
    let ctx = Context::open(&bytes).unwrap();
    let (icc, reads) = counted(|| ctx.declared_icc(1));
    assert_eq!(icc, Err(Error::Malformed("unknown colr colour type")));
    assert_eq!(reads, [1, 2, 3]);
    assert!(crate::probe(&bytes).is_err());

    // A colour found before the malformed tile still ends the search.
    let bytes = grid(&[2, 4, 2, 3, 4, 3], &tiles, None);
    let ctx = Context::open(&bytes).unwrap();
    assert_eq!(ctx.declared_icc(1).unwrap(), Some(&b"fourth"[..]));

    let bytes = grid(&[2, 2, 9, 2], &[vec![]], None);
    assert_eq!(crate::probe(&bytes), Err(Error::MissingItem(9)));
    // The grid naming itself is still refused before any tile is checked.
    let bytes = grid(&[9, 2, 1, 2], &[vec![]], None);
    assert_eq!(crate::probe(&bytes), Err(Error::CyclicDerivation(1)));
}

#[test]
fn sixty_five_thousand_references_beyond_every_grid_shape_are_refused() {
    // 65,535 = 3 * 5 * 17 * 257, and 257 is more than the 256 rows or columns
    // a grid can declare.
    let bytes = fixture::grid_shaped(&vec![2; 65_535], &[vec![]], None, Some((255, 256)));
    assert_eq!(
        crate::probe(&bytes),
        Err(Error::Malformed(
            "the grid's tile count disagrees with the length of its dimg reference"
        ))
    );
}

#[test]
fn distinct_tiles_match_the_undeduplicated_search() {
    // Crosses from the linear search into the tree.
    let mut cells: Vec<u16> = Vec::new();
    for i in 0..120u16 {
        cells.push(2 + (i * 37) % 100);
    }
    cells.extend_from_slice(&[2, 2, 101, 50, 2, 3]);
    while cells.len() % 2 != 0 {
        cells.push(2);
    }
    let mut expected = Vec::new();
    for &c in &cells {
        if !expected.contains(&u32::from(c)) {
            expected.push(u32::from(c));
        }
    }
    let ids: Vec<u32> = cells.iter().map(|&c| u32::from(c)).collect();
    let mut visited = Vec::new();
    let _: core::ops::ControlFlow<()> = super::distinct::each_distinct(&ids, |id| {
        visited.push(id);
        core::ops::ControlFlow::Continue(())
    });
    assert_eq!(visited, expected);
    assert!(expected.len() > 64);

    let mut tiles = vec![vec![]; 100];
    let bytes = grid(&cells, &tiles, None);
    let ctx = Context::open(&bytes).unwrap();
    let (icc, reads) = counted(|| ctx.declared_icc(1).unwrap());
    assert_eq!(icc, None);
    let mut want = vec![1];
    want.extend_from_slice(&expected);
    assert_eq!(reads, want);

    tiles[99] = vec![prof(b"last"), nclx(7)];
    let bytes = grid(&cells, &tiles, None);
    let ctx = Context::open(&bytes).unwrap();
    let reference_icc = ids.iter().find_map(|&t| ctx.props(t).unwrap().icc);
    let reference_nclx = ids.iter().find_map(|&t| ctx.props(t).unwrap().nclx);
    assert_eq!(ctx.declared_icc(1).unwrap(), reference_icc);
    assert_eq!(ctx.declared_nclx(1).unwrap(), reference_nclx);
}
