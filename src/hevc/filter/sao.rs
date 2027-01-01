//! Sample adaptive offset, ITU-T H.265 clause 8.7.3.
//!
//! SAO reads the deblocked picture and writes a second picture. The filter
//! works one row of coding tree blocks at a time from a copy of that row's
//! deblocked samples, which is small enough to stay in the cache, plus the
//! row of samples above it and below it that edge offset compares with.

#[path = "sao_rows.rs"]
mod rows;

use super::{FilterInfo, SaoCtb};
use crate::hevc::picture::{Picture, Plane};
use alloc::vec;
use alloc::vec::Vec;

/// Neighbour offsets of each `SaoEoClass`, clause 8.7.3.2.
const EO: [[(isize, isize); 2]; 4] = [
    [(-1, 0), (1, 0)],
    [(0, -1), (0, 1)],
    [(-1, -1), (1, 1)],
    [(1, -1), (-1, 1)],
];

/// `SaoTypeIdx` selecting band offset.
const BAND: u8 = 1;
/// `SaoTypeIdx` selecting edge offset.
const EDGE: u8 = 2;

/// True when the CTB's parameters for a component change any sample.
fn acts(s: &SaoCtb) -> bool {
    (s.type_idx == BAND || s.type_idx == EDGE) && s.offsets != [0; 4]
}

/// One component of the picture, with what filtering it needs.
struct Component<'a> {
    info: &'a FilterInfo,
    /// 0 for luma, 1 and 2 for chroma.
    c: usize,
    /// Subsampling of the component.
    sub: (usize, usize),
    /// Largest sample value and the shift that gives a sample's band.
    max: u16,
    band_shift: u32,
    /// The coding unit flags per 4x4 luma block and their row length, or
    /// `None` when no coding unit of the picture is exempt from the filter.
    exempt: Option<(&'a [u8], usize)>,
}

/// The samples of one coding tree block in a component: columns and rows.
#[derive(Clone, Copy)]
struct Area {
    x: (usize, usize),
    y: (usize, usize),
}

/// A copy of one row of coding tree blocks before the filter changes it.
struct Strip {
    data: Vec<u16>,
    stride: usize,
    /// The picture row that `data` starts one row above.
    y0: usize,
}

impl Strip {
    /// `len` samples of picture row `y` from column `x`.
    #[inline(always)]
    fn row(&self, x: usize, y: usize, len: usize) -> &[u16] {
        &self.data[(y + 1 - self.y0) * self.stride + x..][..len]
    }

    /// Takes rows `y0 - 1 ..= y1` of `plane`, whose rows from `y0` on are
    /// unfiltered. `follows` says the row above them is filtered already, and
    /// is the last but one this strip holds, as it was.
    fn load(&mut self, plane: &Plane, y0: usize, y1: usize, follows: bool) {
        let st = self.stride;
        if follows {
            let last = (y0 - self.y0) * st;
            self.data.copy_within(last..last + st, 0);
        } else if y0 > 0 {
            self.data[..st].copy_from_slice(&plane.data[(y0 - 1) * st..][..st]);
        }
        let end = (y1 + 1).min(plane.height);
        self.data[st..][..(end - y0) * st].copy_from_slice(&plane.data[y0 * st..end * st]);
        self.y0 = y0;
    }
}

/// Filters one component of every coding tree block that asks for it.
fn component(plane: &mut Plane, k: &Component<'_>) {
    let info = k.info;
    let (cols, log2) = (info.pic_w_ctbs, info.ctb_log2);
    let (w, h) = ((1usize << log2) / k.sub.0, (1usize << log2) / k.sub.1);
    let mut strip = Strip {
        data: Vec::new(),
        stride: plane.stride,
        y0: 0,
    };
    let mut follows = false;
    for (cy, ctbs) in info.ctb.chunks(cols).take(info.pic_h_ctbs).enumerate() {
        let y = (cy * h, ((cy + 1) * h).min(plane.height));
        if y.0 >= y.1 || !ctbs.iter().any(|f| acts(&f.sao[k.c])) {
            follows = false;
            continue;
        }
        if strip.data.is_empty() {
            strip.data = vec![0; (h + 2) * plane.stride];
        }
        strip.load(plane, y.0, y.1, follows);
        follows = true;
        for (cx, f) in ctbs.iter().enumerate() {
            let x = (cx * w, ((cx + 1) * w).min(plane.width));
            let s = &f.sao[k.c];
            if !acts(s) || x.0 >= x.1 {
                continue;
            }
            let area = Area { x, y };
            if s.type_idx == BAND {
                for py in y.0..y.1 {
                    let src = strip.row(x.0, py, x.1 - x.0);
                    let dst = &mut plane.data[py * plane.stride + x.0..][..x.1 - x.0];
                    rows::band(dst, src, k.band_shift, s.band_position, &s.offsets, k.max);
                }
            } else {
                edge_ctb(plane, &strip, k, s, area);
                restore_uncrossed(plane, &strip, info, s, cy * cols + cx, area, k.sub);
            }
            if let Some((cu_flags, min4_w)) = k.exempt {
                restore_exempt(plane, &strip, info, (cu_flags, min4_w), area, k.sub);
            }
        }
    }
}

/// Edge offset of one coding tree block, as if its neighbours were all in the
/// same slice and tile. A sample at the picture's border that lacks a
/// neighbour keeps its value.
fn edge_ctb(plane: &mut Plane, strip: &Strip, k: &Component<'_>, s: &SaoCtb, area: Area) {
    let [(ax, ay), (bx, by)] = EO[(s.eo_class & 3) as usize];
    let (mut x, mut y) = (area.x, area.y);
    if ax != 0 {
        x = (x.0.max(1), x.1.min(plane.width - 1));
    }
    if ay != 0 {
        y = (y.0.max(1), y.1.min(plane.height - 1));
    }
    if x.0 >= x.1 {
        return;
    }
    let len = x.1 - x.0;
    for py in y.0..y.1 {
        let a = strip.row(x.0.wrapping_add_signed(ax), py.wrapping_add_signed(ay), len);
        let b = strip.row(x.0.wrapping_add_signed(bx), py.wrapping_add_signed(by), len);
        let dst = &mut plane.data[py * plane.stride + x.0..][..len];
        rows::edge(dst, strip.row(x.0, py, len), a, b, &s.offsets, k.max);
    }
}

/// Undoes edge offset where a neighbour is in a slice or tile the filter may
/// not look into. Only the outermost samples of a block have such neighbours.
fn restore_uncrossed(
    plane: &mut Plane,
    strip: &Strip,
    info: &FilterInfo,
    s: &SaoCtb,
    addr: usize,
    area: Area,
    (sw, sh): (usize, usize),
) {
    let ((x0, x1), (y0, y1)) = (area.x, area.y);
    let around = |v0: usize, v1: usize, end: usize| [v0.saturating_sub(1), v0, v1.min(end - 1)];
    let (xs, ys) = (around(x0, x1, plane.width), around(y0, y1, plane.height));
    let crossed = |x: usize, y: usize| info.may_cross(info.ctb_of(x * sw, y * sh), addr);
    if ys.iter().all(|&y| xs.iter().all(|&x| crossed(x, y))) {
        return;
    }
    for py in y0..y1 {
        let whole_row = py == y0 || py + 1 == y1;
        let step = if whole_row { 1 } else { (x1 - x0 - 1).max(1) };
        for px in (x0..x1).step_by(step) {
            let kept = EO[(s.eo_class & 3) as usize].iter().any(|&(dx, dy)| {
                let (nx, ny) = (px.wrapping_add_signed(dx), py.wrapping_add_signed(dy));
                nx < plane.width && ny < plane.height && !crossed(nx, ny)
            });
            if kept {
                plane.put(px, py, strip.row(px, py, 1)[0]);
            }
        }
    }
}

/// Undoes the filter in coding units that are exempt from it.
fn restore_exempt(
    plane: &mut Plane,
    strip: &Strip,
    info: &FilterInfo,
    (cu_flags, min4_w): (&[u8], usize),
    area: Area,
    (sw, sh): (usize, usize),
) {
    for py in area.y.0..area.y.1 {
        for px in area.x.0..area.x.1 {
            let cell = ((py * sh) >> 2) * min4_w + ((px * sw) >> 2);
            if cu_flags.get(cell).is_some_and(|&f| info.exempt(f)) {
                plane.put(px, py, strip.row(px, py, 1)[0]);
            }
        }
    }
}

/// Applies the sample adaptive offset filter of clause 8.7.3 to `pic` in place.
///
/// Does nothing unless `info.sao_enabled`; coding tree blocks whose
/// `SaoTypeIdx` is zero keep their deblocked samples.
pub fn sao(pic: &mut Picture, info: &FilterInfo) {
    if !info.sao_enabled || info.pic_w_ctbs == 0 {
        return;
    }
    let exempt = pic.cu_flags.iter().any(|&f| info.exempt(f));
    let exempt = exempt.then_some((&pic.cu_flags[..], pic.min4_w));
    let chroma = (info.sub_w.max(1), info.sub_h.max(1));
    let planes = [&mut pic.y, &mut pic.cb, &mut pic.cr];
    let count = if info.chroma_array_type == 0 { 1 } else { 3 };
    for (c, plane) in planes.into_iter().enumerate().take(count) {
        let depth = if c == 0 {
            info.bit_depth_y
        } else {
            info.bit_depth_c
        };
        let k = Component {
            info,
            c,
            sub: if c == 0 { (1, 1) } else { chroma },
            max: ((1u32 << depth) - 1) as u16,
            band_shift: u32::from(depth.saturating_sub(5)),
            exempt,
        };
        component(plane, &k);
    }
}

#[cfg(test)]
#[path = "sao_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "sao_clause_tests.rs"]
mod clause_tests;
