//! Encoding one layer of an image, colour or alpha, as one picture or a grid of tiles.

use super::{TILE, heif, planes};
use crate::error::Result;
use crate::hevc::enc::{self, Coded, Config, Signal};
use crate::image::Image;
use crate::parallel;
use alloc::vec::Vec;
use planes::Rect;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    Color,
    Alpha,
}

/// One encode's fixed inputs.
pub(super) struct Job<'a> {
    pub(super) image: &'a Image,
    pub(super) lossless: bool,
    pub(super) qp: u8,
    pub(super) columns: usize,
    pub(super) rows: usize,
    pub(super) sig: Signal,
    pub(super) even: bool,
}

impl Job<'_> {
    /// Encodes the colour or the alpha of the image, as one picture or as tiles.
    pub(super) fn layer(
        &self,
        chroma: u8,
        threads: Option<usize>,
        part: Part,
    ) -> Result<heif::Layer> {
        let (w, h) = (self.image.width as usize, self.image.height as usize);
        let single = self.columns == 1 && self.rows == 1;
        let (tw, th) = match (single, self.even) {
            (false, _) => (TILE, TILE),
            (true, false) => (w, h),
            (true, true) => (w.next_multiple_of(2), h.next_multiple_of(2)),
        };
        let rects: Vec<Rect> = (0..self.columns * self.rows)
            .map(|k| Rect {
                x: (k % self.columns) * TILE,
                y: (k / self.columns) * TILE,
                width: tw.div_ceil(8) * 8,
                height: th.div_ceil(8) * 8,
            })
            .collect();
        let tiles = parallel::try_map(&rects, threads, |r| {
            self.tile(*r, tw, th, chroma, part, threads)
        })?;
        Ok(heif::Layer {
            tiles,
            columns: self.columns as u32,
            rows: self.rows as u32,
            tile_width: tw as u32,
            tile_height: th as u32,
            channels: if chroma == 0 { 1 } else { 3 },
            chroma,
        })
    }

    fn tile(
        &self,
        r: Rect,
        tw: usize,
        th: usize,
        chroma: u8,
        part: Part,
        threads: Option<usize>,
    ) -> Result<Coded> {
        let planes = match (part, chroma) {
            (Part::Alpha, _) => alloc::vec![planes::channel(
                self.image,
                r,
                planes::offsets(self.image.layout).0[3]
            )],
            (Part::Color, 0) => alloc::vec![planes::channel(self.image, r, 0)],
            (Part::Color, 3) => planes::gbr(self.image, r),
            (Part::Color, _) => planes::ycbcr420(self.image, r),
        };
        let cfg = Config::new(tw, th, chroma, self.lossless, self.qp, self.sig);
        enc::encode(&cfg, &planes, threads)
    }
}
