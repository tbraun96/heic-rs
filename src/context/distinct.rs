//! Visiting each distinct tile item of a grid once, in first-occurrence order.

use alloc::collections::BTreeSet;
use alloc::vec::Vec;
use core::ops::ControlFlow;

/// Distinct items searched linearly before the set becomes a tree.
const LINEAR_LIMIT: usize = 64;

/// Call `f` once for each tile item, at its first occurrence, until it breaks.
///
/// Only for passes whose steps are pure functions of the item id and whose
/// result does not depend on how often an item occurs. The grid itself keeps
/// every cell, so decoding and stitching still see every one.
#[inline]
pub(crate) fn each_distinct<B>(
    tiles: &[u32],
    mut f: impl FnMut(u32) -> ControlFlow<B>,
) -> ControlFlow<B> {
    let mut iter = tiles.iter().copied();
    let Some(first) = iter.next() else {
        return ControlFlow::Continue(());
    };
    f(first)?;
    let mut previous = first;
    let mut pos = 1usize;
    // Most photographs list their tiles in increasing order. While the ids do
    // not decrease, comparing with the previous id finds every repeat.
    loop {
        let Some(tile) = iter.next() else {
            return ControlFlow::Continue(());
        };
        pos += 1;
        if tile > previous {
            previous = tile;
            f(tile)?;
        } else if tile == previous {
            continue;
        } else {
            return seen_with_set(tiles, pos, tile, &mut iter, f);
        }
    }
}

#[cold]
fn seen_with_set<B>(
    tiles: &[u32],
    pos: usize,
    tile: u32,
    iter: &mut impl Iterator<Item = u32>,
    mut f: impl FnMut(u32) -> ControlFlow<B>,
) -> ControlFlow<B> {
    let mut few: Vec<u32> = Vec::with_capacity(tiles.len().min(LINEAR_LIMIT));
    let mut many: Option<BTreeSet<u32>> = None;
    let mut remember = |id: u32| -> bool {
        if let Some(set) = many.as_mut() {
            return set.insert(id);
        }
        if few.contains(&id) {
            return false;
        }
        if few.len() < LINEAR_LIMIT {
            few.push(id);
        } else {
            let mut set: BTreeSet<u32> = few.iter().copied().collect();
            set.insert(id);
            many = Some(set);
        }
        true
    };
    for &earlier in tiles.get(..pos.saturating_sub(1)).unwrap_or(&[]) {
        remember(earlier);
    }
    if remember(tile) {
        f(tile)?;
    }
    for id in iter {
        if remember(id) {
            f(id)?;
        }
    }
    ControlFlow::Continue(())
}
