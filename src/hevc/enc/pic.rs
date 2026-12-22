//! The picture as the encoder sees it: the reconstructed planes, what has
//! been coded so far, and the luma mode of every 4x4 block.

use crate::hevc::decode::refs::substitute;
use crate::hevc::intra::Refs;
use alloc::vec;
use alloc::vec::Vec;

/// One plane of 8-bit samples, `width` samples a row.
#[derive(Clone)]
pub struct Plane {
    pub data: Vec<u8>,
    pub width: usize,
    pub height: usize,
}

/// The reconstruction plus the coding state that intra prediction reads.
pub struct Pic {
    /// Luma (or G), then the two chroma planes (B and R); absent for monochrome.
    pub planes: Vec<Plane>,
    /// `ChromaArrayType`: 0, 1 or 3.
    pub cat: u8,
    /// Width and height of the coded picture in luma samples.
    pub width: usize,
    pub height: usize,
    w4: usize,
    /// 1 once the 4x4 luma block has been coded.
    coded: Vec<u8>,
    /// `IntraPredModeY` of every 4x4 luma block.
    pub modes: Vec<u8>,
    /// `log2` of the coding tree block size.
    pub ctb_log2: usize,
    /// The coding quadtree depth of every 4x4 luma block.
    depths: Vec<u8>,
}

/// A square of the picture's state, kept so that a trial can be undone.
pub struct Snapshot {
    x: usize,
    y: usize,
    size: usize,
    samples: [Vec<u8>; 3],
    coded: Vec<u8>,
    modes: Vec<u8>,
}

impl Pic {
    /// A picture over `planes`, nothing coded yet.
    pub fn new(planes: Vec<Plane>, cat: u8, ctb_log2: usize) -> Pic {
        let (width, height) = (planes[0].width, planes[0].height);
        let (w4, h4) = (width.div_ceil(4), height.div_ceil(4));
        Pic {
            planes,
            cat,
            width,
            height,
            w4,
            coded: vec![0; w4 * h4],
            modes: vec![1; w4 * h4],
            ctb_log2,
            depths: vec![0; w4 * h4],
        }
    }

    /// Records the coding quadtree depth of the `size`x`size` luma block at `(x, y)`.
    pub fn set_depth(&mut self, x: usize, y: usize, size: usize, depth: u8) {
        for by in (y >> 2)..((y + size) >> 2).min(self.height.div_ceil(4)) {
            let row = by * self.w4;
            let end = ((x + size) >> 2).min(self.w4);
            self.depths[row + (x >> 2)..row + end].fill(depth);
        }
    }

    /// The coding quadtree depth at luma `(x, y)`, which must be available.
    pub fn depth_at(&self, x: usize, y: usize) -> u8 {
        self.depths[(y >> 2) * self.w4 + (x >> 2)]
    }

    /// The samples and coding state of the `size`x`size` luma square at `(x, y)`
    /// and its chroma, which must lie inside the picture.
    pub fn snapshot(&self, x: usize, y: usize, size: usize) -> Snapshot {
        let mut samples: [Vec<u8>; 3] = [Vec::new(), Vec::new(), Vec::new()];
        for (c, p) in self.planes.iter().enumerate() {
            let s = self.sub(c);
            let (px, py, n) = (x >> s, y >> s, size >> s);
            for j in 0..n {
                samples[c].extend_from_slice(
                    &p.data[(py + j) * p.width + px..(py + j) * p.width + px + n],
                );
            }
        }
        let (mut coded, mut modes) = (Vec::new(), Vec::new());
        for by in (y >> 2)..((y + size) >> 2) {
            let r = by * self.w4 + (x >> 2)..by * self.w4 + ((x + size) >> 2);
            coded.extend_from_slice(&self.coded[r.clone()]);
            modes.extend_from_slice(&self.modes[r]);
        }
        Snapshot {
            x,
            y,
            size,
            samples,
            coded,
            modes,
        }
    }

    /// Puts back what [`snapshot`](Pic::snapshot) kept.
    pub fn restore(&mut self, snap: &Snapshot) {
        let (x, y, size) = (snap.x, snap.y, snap.size);
        for c in 0..self.planes.len() {
            let s = self.sub(c);
            let (px, py, n) = (x >> s, y >> s, size >> s);
            let p = &mut self.planes[c];
            for j in 0..n {
                p.data[(py + j) * p.width + px..(py + j) * p.width + px + n]
                    .copy_from_slice(&snap.samples[c][j * n..j * n + n]);
            }
        }
        let w = size >> 2;
        for (k, by) in ((y >> 2)..((y + size) >> 2)).enumerate() {
            let at = by * self.w4 + (x >> 2);
            self.coded[at..at + w].copy_from_slice(&snap.coded[k * w..k * w + w]);
            self.modes[at..at + w].copy_from_slice(&snap.modes[k * w..k * w + w]);
        }
    }

    /// Whether the luma sample `(x, y)` is inside the picture and already coded.
    #[inline]
    pub fn available(&self, x: isize, y: isize) -> bool {
        x >= 0
            && y >= 0
            && (x as usize) < self.width
            && (y as usize) < self.height
            && self.coded[(y as usize >> 2) * self.w4 + (x as usize >> 2)] != 0
    }

    /// Marks the `size`x`size` luma block at `(x, y)` coded, with luma mode `mode`.
    pub fn mark(&mut self, x: usize, y: usize, size: usize, mode: u8) {
        for by in (y >> 2)..((y + size) >> 2) {
            let row = by * self.w4;
            self.coded[row + (x >> 2)..row + ((x + size) >> 2)].fill(1);
            self.modes[row + (x >> 2)..row + ((x + size) >> 2)].fill(mode);
        }
    }

    /// `IntraPredModeY` at luma `(x, y)`.
    #[inline]
    pub fn mode_at(&self, x: usize, y: usize) -> u8 {
        self.modes[(y >> 2) * self.w4 + (x >> 2)]
    }

    /// Chroma subsampling of component `c_idx`, as a shift.
    #[inline]
    pub fn sub(&self, c_idx: usize) -> usize {
        usize::from(c_idx > 0 && self.cat == 1)
    }

    /// Gathers and substitutes the reference samples of the `n`x`n` block at
    /// `(x, y)` of component `c_idx` (clauses 8.4.4.2.1 and 8.4.4.2.2).
    pub fn refs(&self, c_idx: usize, x: usize, y: usize, n: usize, r: &mut Refs) {
        let s = self.sub(c_idx);
        let plane = &self.planes[c_idx];
        let stride = plane.width;
        let data = &plane.data;
        let step = 4 >> s;
        r.n = n;
        let mut avail = [false; 129];
        let mut all = true;
        let (xl, yl) = ((x << s) as isize, (y << s) as isize);
        // Left column, downwards from the top edge: indices 2n-1 down to 0.
        let mut k = 0;
        while k < 2 * n {
            if self.available(xl - 1, ((y + k) << s) as isize) {
                for j in k..k + step {
                    r.buf[2 * n - 1 - j] = u16::from(data[(y + j) * stride + x - 1]);
                    avail[2 * n - 1 - j] = true;
                }
            } else {
                all = false;
            }
            k += step;
        }
        if self.available(xl - 1, yl - 1) {
            r.buf[2 * n] = u16::from(data[(y - 1) * stride + x - 1]);
            avail[2 * n] = true;
        } else {
            all = false;
        }
        let mut k = 0;
        while k < 2 * n {
            if self.available(((x + k) << s) as isize, yl - 1) {
                let row = &data[(y - 1) * stride + x + k..(y - 1) * stride + x + k + step];
                for (j, &v) in row.iter().enumerate() {
                    r.buf[2 * n + 1 + k + j] = u16::from(v);
                    avail[2 * n + 1 + k + j] = true;
                }
            } else {
                all = false;
            }
            k += step;
        }
        if !all {
            substitute(r, &avail, 4 * n + 1, 8);
        }
    }
}
