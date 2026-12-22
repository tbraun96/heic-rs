//! Writing the HEIF container (ISO/IEC 23008-12): `ftyp`, `meta` and `mdat`.

use super::props::{bx, clap, colr, full, grid_data, hvcc, ispe, pixi};
use crate::error::{Error, Result};
use crate::hevc::enc::{Coded, Signal};
use alloc::vec::Vec;

/// One coded image: a single picture, or the tiles of a grid in raster order.
pub struct Layer {
    pub tiles: Vec<Coded>,
    pub columns: u32,
    pub rows: u32,
    /// Each tile's size; the whole image's when there is one tile.
    pub tile_width: u32,
    pub tile_height: u32,
    /// Samples per pixel: 3 for colour, 1 for grey or alpha.
    pub channels: u8,
    /// `chroma_format_idc` of every tile: 0, 1 or 3.
    pub chroma: u8,
}

/// The file's colour image, its optional alpha plane, and what both describe.
pub struct File {
    pub color: Layer,
    pub alpha: Option<Layer>,
    pub width: u32,
    pub height: u32,
    /// Whether the one coded picture is a pixel larger than `width` x `height`
    /// and needs a `clap` to crop it.
    pub clap: bool,
    pub signal: Signal,
    /// `heic` for Main, `heix` for the range extensions.
    pub brand: [u8; 4],
}

/// What an item is and where its bytes are.
struct Item {
    kind: &'static [u8; 4],
    hidden: bool,
    data: Vec<u8>,
    /// 1-based indices into `ipco`, with the essential bit in bit 7.
    props: Vec<u8>,
}

/// Item data of one coded picture: its slices, each behind a four-byte length.
fn slice_data(c: &Coded) -> Vec<u8> {
    let mut d = Vec::with_capacity(c.slices.iter().map(|s| s.len() + 4).sum());
    for s in &c.slices {
        d.extend_from_slice(&(s.len() as u32).to_be_bytes());
        d.extend_from_slice(s);
    }
    d
}

/// Adds the items of `layer`; returns the id of its image and the tile ids.
fn add_layer(
    items: &mut Vec<Item>,
    ipco: &mut Vec<u8>,
    nprops: &mut u8,
    layer: &Layer,
    file: &File,
    alpha: bool,
) -> (u16, Vec<u16>) {
    let mut prop = |ipco: &mut Vec<u8>, f: &dyn Fn(&mut Vec<u8>)| -> u8 {
        f(ipco);
        *nprops += 1;
        *nprops
    };
    let p_hvcc = prop(ipco, &|o| hvcc(o, &layer.tiles[0], layer.chroma));
    let p_ispe = prop(ipco, &|o| ispe(o, layer.tile_width, layer.tile_height));
    let p_pixi = prop(ipco, &|o| pixi(o, layer.channels));
    let p_extra = if alpha {
        prop(ipco, &|o| {
            full(o, b"auxC", 0, 0, |o| {
                o.extend_from_slice(b"urn:mpeg:hevc:2015:auxid:1\0")
            })
        })
    } else {
        prop(ipco, &|o| colr(o, file.signal))
    };
    // auxC is essential: a reader that ignores it would show the alpha plane as an image.
    let extra = if alpha { 0x80 | p_extra } else { p_extra };
    let picture = |c: &Coded, hidden: bool| Item {
        kind: b"hvc1",
        hidden,
        data: slice_data(c),
        props: alloc::vec![0x80 | p_hvcc, p_ispe, p_pixi, extra],
    };
    if layer.tiles.len() == 1 {
        let mut item = picture(&layer.tiles[0], false);
        if file.clap && !alpha {
            let (w, h) = (layer.tile_width, layer.tile_height);
            item.props
                .push(prop(ipco, &|o| clap(o, file.width, file.height, w, h)));
        }
        items.push(item);
        return (items.len() as u16, Vec::new());
    }
    let p_full = prop(ipco, &|o| ispe(o, file.width, file.height));
    items.push(Item {
        kind: b"grid",
        hidden: false,
        data: grid_data(layer, file.width, file.height),
        props: alloc::vec![p_full, p_pixi, extra],
    });
    let id = items.len() as u16;
    let mut tiles = Vec::with_capacity(layer.tiles.len());
    for t in &layer.tiles {
        items.push(picture(t, true));
        tiles.push(items.len() as u16);
    }
    (id, tiles)
}

/// Writes the whole file.
pub fn write(file: &File) -> Result<Vec<u8>> {
    let mut items = Vec::new();
    let mut ipco = Vec::new();
    let mut nprops = 0u8;
    let (primary, color_tiles) =
        add_layer(&mut items, &mut ipco, &mut nprops, &file.color, file, false);
    let alpha = file
        .alpha
        .as_ref()
        .map(|a| add_layer(&mut items, &mut ipco, &mut nprops, a, file, true));
    if items.len() > usize::from(u16::MAX) {
        return Err(Error::Unsupported(
            "more items than a 16-bit item id can name",
        ));
    }
    let mut refs: Vec<(&[u8; 4], u16, Vec<u16>)> = Vec::new();
    if !color_tiles.is_empty() {
        refs.push((b"dimg", primary, color_tiles));
    }
    if let Some((id, tiles)) = alpha {
        refs.push((b"auxl", id, alloc::vec![primary]));
        if !tiles.is_empty() {
            refs.push((b"dimg", id, tiles));
        }
    }
    let mut ftyp = Vec::new();
    bx(&mut ftyp, b"ftyp", |o| {
        o.extend_from_slice(&file.brand);
        o.extend_from_slice(&0u32.to_be_bytes());
        o.extend_from_slice(b"mif1");
        o.extend_from_slice(&file.brand);
    });
    let probe = meta(&items, &ipco, &refs, primary, 0);
    let base = (ftyp.len() + probe.len() + 8) as u64;
    let payload: u64 = items.iter().map(|i| i.data.len() as u64).sum();
    if base + payload > u64::from(u32::MAX) {
        return Err(Error::Unsupported("encoded file larger than 4 GiB"));
    }
    let meta = meta(&items, &ipco, &refs, primary, base as u32);
    let mut out = Vec::with_capacity((base + payload) as usize);
    out.extend_from_slice(&ftyp);
    out.extend_from_slice(&meta);
    out.extend_from_slice(&((payload + 8) as u32).to_be_bytes());
    out.extend_from_slice(b"mdat");
    for i in &items {
        out.extend_from_slice(&i.data);
    }
    Ok(out)
}

/// The `meta` box, with item data laid out from file offset `base`.
fn meta(
    items: &[Item],
    ipco: &[u8],
    refs: &[(&[u8; 4], u16, Vec<u16>)],
    primary: u16,
    base: u32,
) -> Vec<u8> {
    let mut out = Vec::new();
    full(&mut out, b"meta", 0, 0, |o| {
        full(o, b"hdlr", 0, 0, |o| {
            o.extend_from_slice(&[0; 4]);
            o.extend_from_slice(b"pict");
            o.extend_from_slice(&[0; 13]);
        });
        full(o, b"pitm", 0, 0, |o| {
            o.extend_from_slice(&primary.to_be_bytes())
        });
        full(o, b"iloc", 0, 0, |o| {
            o.extend_from_slice(&[0x44, 0x00]);
            o.extend_from_slice(&(items.len() as u16).to_be_bytes());
            let mut at = base;
            for (k, i) in items.iter().enumerate() {
                o.extend_from_slice(&(k as u16 + 1).to_be_bytes());
                o.extend_from_slice(&[0, 0, 0, 1]); // data_reference_index, extent_count
                o.extend_from_slice(&at.to_be_bytes());
                o.extend_from_slice(&(i.data.len() as u32).to_be_bytes());
                at += i.data.len() as u32;
            }
        });
        full(o, b"iinf", 0, 0, |o| {
            o.extend_from_slice(&(items.len() as u16).to_be_bytes());
            for (k, i) in items.iter().enumerate() {
                full(o, b"infe", 2, u32::from(i.hidden), |o| {
                    o.extend_from_slice(&(k as u16 + 1).to_be_bytes());
                    o.extend_from_slice(&[0, 0]);
                    o.extend_from_slice(i.kind);
                    o.push(0);
                });
            }
        });
        if !refs.is_empty() {
            full(o, b"iref", 0, 0, |o| {
                for (kind, from, to) in refs {
                    bx(o, kind, |o| {
                        o.extend_from_slice(&from.to_be_bytes());
                        o.extend_from_slice(&(to.len() as u16).to_be_bytes());
                        for t in to {
                            o.extend_from_slice(&t.to_be_bytes());
                        }
                    });
                }
            });
        }
        bx(o, b"iprp", |o| {
            bx(o, b"ipco", |o| o.extend_from_slice(ipco));
            full(o, b"ipma", 0, 0, |o| {
                o.extend_from_slice(&(items.len() as u32).to_be_bytes());
                for (k, i) in items.iter().enumerate() {
                    o.extend_from_slice(&(k as u16 + 1).to_be_bytes());
                    o.push(i.props.len() as u8);
                    o.extend_from_slice(&i.props);
                }
            });
        });
    });
    out
}
