//! Encoding an image to HEIC.
//!
//! [`encode`] turns 8-bit pixels into a HEIC file, in one of two modes:
//!
//! - [`Quality::Lossless`]: HEVC 4:4:4 with `cu_transquant_bypass_flag` on
//!   every coding unit and the identity matrix (`matrix_coefficients` 0, G, B
//!   and R coded as they are, full range), signalled both in the bitstream and
//!   in an `nclx` `colr` box. Decoding the file gives back exactly the bytes
//!   that went in. Grey images are coded as monochrome.
//! - [`Quality::Lossy`]: HEVC Main, 4:2:0 YCbCr by the BT.601 matrix at full
//!   range, with a quality from 0 to 100.
//!
//! Alpha, when the layout has it and any pixel is not opaque, is coded as a
//! monochrome auxiliary image in the same mode. Images larger than 512 pixels
//! on a side are cut into a `grid` of 512x512 tiles, which are encoded in
//! parallel under the `parallel` feature, as cameras lay out their photos.
//!
//! Like decoding, encoding performs no I/O: pixels in, bytes out.

mod heif;
mod job;
mod planes;
mod props;

use crate::error::{Error, Result};
use crate::hevc::enc::Signal;
use crate::image::{Image, PixelLayout};
use crate::parallel;
use alloc::vec::Vec;
use job::{Job, Part};

/// How faithfully to code the image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Quality {
    /// Bit-exact: the decoded pixels equal the input.
    Lossless,
    /// Lossy, from 0 (smallest) to 100 (best). The quantiser is
    /// `QP = round(51 * (100 - quality) / 100)`.
    Lossy(u8),
}

/// What [`encode`] should produce. There is no default: name the quality.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct EncodeOptions {
    /// Lossless, or lossy at a quality.
    pub quality: Quality,
    /// Threads, with the same meaning as [`DecodeOptions::threads`]:
    /// `None` is rayon's pool, `Some(1)` this thread, `Some(n)` a private pool.
    ///
    /// [`DecodeOptions::threads`]: crate::DecodeOptions::threads
    pub threads: Option<usize>,
}

impl EncodeOptions {
    /// Bit-exact encoding.
    pub const fn lossless() -> EncodeOptions {
        EncodeOptions {
            quality: Quality::Lossless,
            threads: None,
        }
    }

    /// Lossy encoding at `quality`, 0 to 100.
    pub const fn lossy(quality: u8) -> EncodeOptions {
        EncodeOptions {
            quality: Quality::Lossy(quality),
            threads: None,
        }
    }

    /// Set [`threads`](EncodeOptions::threads).
    #[must_use]
    pub fn with_threads(mut self, threads: Option<usize>) -> EncodeOptions {
        self.threads = threads;
        self
    }
}

/// The side of a grid tile, in pixels.
pub(super) const TILE: usize = 512;

/// sRGB primaries and transfer; the matrix depends on the mode.
const fn signal(matrix: u8) -> Signal {
    Signal {
        primaries: 1,
        transfer: 13,
        matrix,
        full_range: true,
    }
}

/// Encode `image` to a HEIC file.
///
/// The layout must be one of the 8-bit ones: [`PixelLayout::Rgb8`],
/// [`PixelLayout::Rgba8`], [`PixelLayout::Bgr8`], [`PixelLayout::Bgra8`] or
/// [`PixelLayout::Gray8`]. `image.data` must hold exactly
/// `width * height` pixels of it.
///
/// # Errors
///
/// [`Error::InvalidInput`] for an empty image, a data length that does not
/// match the size, or a lossy quality above 100; [`Error::Unsupported`] for a
/// 16-bit layout or an image too large for a HEIF grid of 512-pixel tiles.
///
/// # Example
///
/// ```
/// use heic_rs::{DecodeOptions, EncodeOptions, Image, PixelLayout, decode, encode};
///
/// # fn main() -> Result<(), heic_rs::Error> {
/// let data: Vec<u8> = (0..17 * 13 * 3).map(|i| (i * 7) as u8).collect();
/// let image = Image { data, width: 17, height: 13, layout: PixelLayout::Rgb8 };
/// let heic = encode(&image, &EncodeOptions::lossless())?;
/// let back = decode(&heic, &DecodeOptions::default().with_layout(PixelLayout::Rgb8))?;
/// assert_eq!(back.data, image.data);
/// # Ok(())
/// # }
/// ```
pub fn encode(image: &Image, options: &EncodeOptions) -> Result<Vec<u8>> {
    let lossless = match options.quality {
        Quality::Lossless => true,
        Quality::Lossy(q) if q <= 100 => false,
        Quality::Lossy(_) => return Err(Error::InvalidInput("lossy quality above 100")),
    };
    let qp = match options.quality {
        Quality::Lossy(q) => ((51 * (100 - u32::from(q)) + 50) / 100) as u8,
        Quality::Lossless => 26,
    };
    check(image)?;
    let (w, h) = (image.width as usize, image.height as usize);
    let (columns, rows) = (w.div_ceil(TILE), h.div_ceil(TILE));
    if columns > 256 || rows > 256 {
        return Err(Error::Unsupported(
            "image wider or taller than 256 tiles of 512",
        ));
    }
    let gray = image.layout == PixelLayout::Gray8;
    let color_chroma = match (gray, lossless) {
        (true, _) => 0,
        (false, true) => 3,
        (false, false) => 1,
    };
    let sig = signal(if lossless { 0 } else { 6 });
    // A single 4:2:0 picture can only be cropped to even sizes: code the next
    // even size and crop the rest with `clap`. A grid crops to its own size.
    let even = color_chroma == 1 && columns == 1 && rows == 1;
    let ctx = Job {
        image,
        lossless,
        qp,
        columns,
        rows,
        sig,
        even,
    };
    let color = parallel::scope(options.threads, |t| ctx.layer(color_chroma, t, Part::Color))?;
    let alpha = if image.layout.has_alpha() && !opaque(image) {
        Some(parallel::scope(options.threads, |t| {
            ctx.layer(0, t, Part::Alpha)
        })?)
    } else {
        None
    };
    heif::write(&heif::File {
        color,
        alpha,
        width: image.width,
        height: image.height,
        clap: even && (image.width | image.height) & 1 == 1,
        signal: sig,
        // Range extensions (4:4:4, monochrome) are `heix`; Main is `heic`.
        brand: if lossless || gray { *b"heix" } else { *b"heic" },
    })
}

/// Refuses what cannot be encoded before any work is done.
fn check(image: &Image) -> Result<()> {
    match image.layout {
        PixelLayout::Rgb8
        | PixelLayout::Rgba8
        | PixelLayout::Bgr8
        | PixelLayout::Bgra8
        | PixelLayout::Gray8 => {}
        _ => return Err(Error::Unsupported("encoding 16-bit samples")),
    }
    if image.width == 0 || image.height == 0 {
        return Err(Error::InvalidInput("image has a zero dimension"));
    }
    let expected = (image.width as u64)
        .checked_mul(u64::from(image.height))
        .and_then(|p| p.checked_mul(image.layout.bytes_per_pixel() as u64));
    if expected != Some(image.data.len() as u64) {
        return Err(Error::InvalidInput(
            "pixel data length does not match width, height and layout",
        ));
    }
    Ok(())
}

/// Whether every alpha sample is 255.
fn opaque(image: &Image) -> bool {
    let (o, bpp) = planes::offsets(image.layout);
    image.data.iter().skip(o[3]).step_by(bpp).all(|&a| a == 255)
}

#[cfg(test)]
mod tests;
