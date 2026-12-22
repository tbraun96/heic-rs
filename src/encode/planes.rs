//! Cutting an [`Image`] into the planes of each coded picture.
//!
//! A tile's planes are its rectangle of the image, padded to the coded size by
//! repeating the image's last column and row, which predicts for nothing.

use crate::hevc::enc::Plane;
use crate::image::{Image, PixelLayout};
use alloc::vec::Vec;

/// A rectangle of the image: `x`, `y`, and the coded `width` and `height`.
#[derive(Clone, Copy)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

/// Where R, G, B and alpha sit in one pixel of `layout`, and the pixel's size.
pub fn offsets(layout: PixelLayout) -> ([usize; 4], usize) {
    match layout {
        PixelLayout::Rgb8 => ([0, 1, 2, 0], 3),
        PixelLayout::Bgr8 => ([2, 1, 0, 0], 3),
        PixelLayout::Rgba8 => ([0, 1, 2, 3], 4),
        PixelLayout::Bgra8 => ([2, 1, 0, 3], 4),
        _ => ([0; 4], 1),
    }
}

/// One channel of `image` over `r`, as a plane: `channel` is a byte offset
/// within the pixel.
pub fn channel(image: &Image, r: Rect, channel: usize) -> Plane {
    let (_, bpp) = offsets(image.layout);
    let (w, h) = (image.width as usize, image.height as usize);
    let row_bytes = w * bpp;
    let mut data = Vec::with_capacity(r.width * r.height);
    for j in 0..r.height {
        let sy = (r.y + j).min(h - 1);
        let row = &image.data[sy * row_bytes..sy * row_bytes + row_bytes];
        let x_end = (r.x + r.width).min(w);
        data.extend(
            row[r.x * bpp..x_end * bpp]
                .iter()
                .skip(channel)
                .step_by(bpp),
        );
        let last = row[(x_end - 1) * bpp + channel];
        data.extend(core::iter::repeat_n(last, r.x + r.width - x_end));
    }
    Plane {
        data,
        width: r.width,
        height: r.height,
    }
}

/// The G, B and R planes of `r`: the identity matrix's Y, Cb and Cr.
pub fn gbr(image: &Image, r: Rect) -> Vec<Plane> {
    let (o, _) = offsets(image.layout);
    alloc::vec![
        channel(image, r, o[1]),
        channel(image, r, o[2]),
        channel(image, r, o[0])
    ]
}

/// The Y, Cb and Cr planes of `r` in 4:2:0, by the BT.601 matrix at full
/// range (`matrix_coefficients` 6). Each chroma sample is taken from the
/// average of the four pixels it covers.
pub fn ycbcr420(image: &Image, r: Rect) -> Vec<Plane> {
    let (o, _) = offsets(image.layout);
    let [red, green, blue] = [
        channel(image, r, o[0]),
        channel(image, r, o[1]),
        channel(image, r, o[2]),
    ];
    let (w, h) = (r.width, r.height);
    let mut y = Vec::with_capacity(w * h);
    // Fixed point with 16 fractional bits: Kr 0.299, Kg 0.587, Kb 0.114.
    for ((&rv, &gv), &bv) in red.data.iter().zip(&green.data).zip(&blue.data) {
        let v = 19_595 * i32::from(rv) + 38_470 * i32::from(gv) + 7_471 * i32::from(bv);
        y.push(((v + 32_768) >> 16) as u8);
    }
    let (cw, ch) = (w / 2, h / 2);
    let mut cb = Vec::with_capacity(cw * ch);
    let mut cr = Vec::with_capacity(cw * ch);
    for j in 0..ch {
        for i in 0..cw {
            let at = |p: &Plane| -> i32 {
                let (a, b) = ((2 * j) * w + 2 * i, (2 * j + 1) * w + 2 * i);
                i32::from(p.data[a])
                    + i32::from(p.data[a + 1])
                    + i32::from(p.data[b])
                    + i32::from(p.data[b + 1])
            };
            let (rs, gs, bs) = (at(&red), at(&green), at(&blue));
            // Cb = (B - Y) / 1.772 and Cr = (R - Y) / 1.402, on sums of four pixels.
            let u = -11_059 * rs - 21_709 * gs + 32_768 * bs;
            let v = 32_768 * rs - 27_439 * gs - 5_329 * bs;
            cb.push((((u + (1 << 17)) >> 18) + 128).clamp(0, 255) as u8);
            cr.push((((v + (1 << 17)) >> 18) + 128).clamp(0, 255) as u8);
        }
    }
    let plane = |data, width, height| Plane {
        data,
        width,
        height,
    };
    alloc::vec![plane(y, w, h), plane(cb, cw, ch), plane(cr, cw, ch)]
}
