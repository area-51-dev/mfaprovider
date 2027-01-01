//! Preparing the icon a person uploads for one account or folder (TASK-0088, ADR-0057): a PNG
//! or JPEG in, a small PNG out. The input is untrusted, so every limit is checked from the image
//! header before any pixel buffer is allocated, the way [`crate::qr`] does it.

use std::io::Cursor;

use mfa_core::vault::MAX_ICON_BYTES;
use png::{BitDepth, ColorType, Decoder, Encoder, Limits, Transformations};
use thiserror::Error;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

/// The largest image file the pipeline reads.
pub const MAX_INPUT_BYTES: usize = 8 * 1024 * 1024;
/// The largest side of one image; a file that declares more is refused before any allocation.
pub const MAX_SIDE: u32 = 2048;
/// The largest side of the stored icon: uploads are box-downscaled to fit this square.
pub const ICON_SIDE: u32 = 64;
/// The decoder's allocation budget, far above anything the limits above allow.
const PNG_MEMORY_LIMIT: usize = 128 * 1024 * 1024;

const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";
const JPEG_MAGIC: &[u8] = &[0xFF, 0xD8, 0xFF];

/// Why an image could not become an icon. The messages are fixed sentences: they never include
/// file contents.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum IconError {
    #[error("the image file is larger than 8 MiB")]
    InputTooLarge,
    #[error("the image is not a PNG or JPEG")]
    UnsupportedFormat,
    #[error("the image is damaged or cannot be read")]
    Damaged,
    #[error("the image is too large (at most 2048 × 2048 pixels)")]
    ImageTooLarge,
    #[error("the prepared icon is larger than the vault allows")]
    StoredTooLarge,
}

/// One prepared icon: the PNG bytes the vault stores, at most [`ICON_SIDE`] on a side.
///
/// # Errors
/// See [`IconError`].
pub fn prepare_icon(bytes: &[u8]) -> Result<Vec<u8>, IconError> {
    if bytes.len() > MAX_INPUT_BYTES {
        return Err(IconError::InputTooLarge);
    }
    let (pixels, width, height) = if bytes.starts_with(PNG_MAGIC) {
        decode_png(bytes)?
    } else if bytes.starts_with(JPEG_MAGIC) {
        decode_jpeg(bytes)?
    } else {
        return Err(IconError::UnsupportedFormat);
    };
    let (rgba, width, height) = box_downscale(&pixels, width, height);
    encode_png(&rgba, width, height)
}

fn check_dimensions(width: u64, height: u64) -> Result<(), IconError> {
    if width == 0 || height == 0 {
        return Err(IconError::Damaged);
    }
    let side = u64::from(MAX_SIDE);
    if width > side || height > side {
        return Err(IconError::ImageTooLarge);
    }
    Ok(())
}

fn decode_png(bytes: &[u8]) -> Result<(Vec<u8>, usize, usize), IconError> {
    let mut decoder = Decoder::new_with_limits(
        Cursor::new(bytes),
        Limits {
            bytes: PNG_MEMORY_LIMIT,
        },
    );
    decoder.set_transformations(Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|_| IconError::Damaged)?;
    let (width, height) = (reader.info().width, reader.info().height);
    check_dimensions(width.into(), height.into())?;
    let size = reader
        .output_buffer_size()
        .filter(|size| *size <= PNG_MEMORY_LIMIT)
        .ok_or(IconError::ImageTooLarge)?;
    let mut buffer = vec![0_u8; size];
    let frame = reader
        .next_frame(&mut buffer)
        .map_err(|_| IconError::Damaged)?;
    let used = buffer
        .get(..frame.buffer_size())
        .ok_or(IconError::Damaged)?;
    to_rgba(used, frame.color_type, width as usize, height as usize)
}

/// Every color type the pipeline accepts, widened to RGBA with its own alpha kept.
fn to_rgba(
    pixels: &[u8],
    color_type: ColorType,
    width: usize,
    height: usize,
) -> Result<(Vec<u8>, usize, usize), IconError> {
    let mut rgba = Vec::with_capacity(width * height * 4);
    match color_type {
        ColorType::Grayscale => {
            for pixel in pixels {
                rgba.extend_from_slice(&[*pixel, *pixel, *pixel, 255]);
            }
        }
        ColorType::GrayscaleAlpha => {
            for pixel in pixels.as_chunks::<2>().0 {
                rgba.extend_from_slice(&[pixel[0], pixel[0], pixel[0], pixel[1]]);
            }
        }
        ColorType::Rgb => {
            for pixel in pixels.as_chunks::<3>().0 {
                rgba.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
            }
        }
        ColorType::Rgba => rgba.extend_from_slice(pixels),
        ColorType::Indexed => return Err(IconError::Damaged),
    }
    Ok((rgba, width, height))
}

fn decode_jpeg(bytes: &[u8]) -> Result<(Vec<u8>, usize, usize), IconError> {
    // The decoder's own size limits are lifted to the format maximum so that our check below
    // decides; no pixel buffer exists until that check has passed.
    let format_maximum = usize::from(u16::MAX);
    let options = DecoderOptions::default()
        .set_max_width(format_maximum)
        .set_max_height(format_maximum)
        .jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    decoder.decode_headers().map_err(|_| IconError::Damaged)?;
    let info = decoder.info().ok_or(IconError::Damaged)?;
    check_dimensions(u64::from(info.width), u64::from(info.height))?;
    let pixels = decoder.decode().map_err(|_| IconError::Damaged)?;
    let (width, height) = (usize::from(info.width), usize::from(info.height));
    if pixels.len() != width * height * 4 {
        return Err(IconError::Damaged);
    }
    Ok((pixels, width, height))
}

/// The side each of width and height becomes when the image is fitted into the icon square.
fn fitted_sides(width: usize, height: usize) -> (usize, usize) {
    let side = usize::try_from(ICON_SIDE).unwrap_or(usize::MAX);
    if width <= side && height <= side {
        return (width, height);
    }
    if width >= height {
        (side, (height * side / width).max(1))
    } else {
        ((width * side / height).max(1), side)
    }
}

/// Averages each source pixel into the target pixel it falls in, so a downscale never picks
/// single pixels out of the image.
fn box_downscale(pixels: &[u8], width: usize, height: usize) -> (Vec<u8>, usize, usize) {
    let (tw, th) = fitted_sides(width, height);
    if (tw, th) == (width, height) || width == 0 || height == 0 {
        return (pixels.to_vec(), width, height);
    }
    let mut sums = vec![0_u64; tw * th * 4];
    let mut counts = vec![0_u64; tw * th];
    for y in 0..height {
        let ty = y * th / height;
        for x in 0..width {
            let target = (ty * tw + x * tw / width) * 4;
            let source = (y * width + x) * 4;
            for channel in 0..4 {
                sums[target + channel] += u64::from(pixels[source + channel]);
            }
            counts[ty * tw + x * tw / width] += 1;
        }
    }
    let mut rgba = Vec::with_capacity(tw * th * 4);
    for target in 0..tw * th {
        let count = counts[target].max(1);
        for channel in 0..4 {
            rgba.push(u8::try_from(sums[target * 4 + channel] / count).unwrap_or(u8::MAX));
        }
    }
    (rgba, tw, th)
}

fn encode_png(rgba: &[u8], width: usize, height: usize) -> Result<Vec<u8>, IconError> {
    let (width, height) = (
        u32::try_from(width).map_err(|_| IconError::Damaged)?,
        u32::try_from(height).map_err(|_| IconError::Damaged)?,
    );
    let mut out = Vec::new();
    {
        let mut encoder = Encoder::new(&mut out, width, height);
        encoder.set_color(ColorType::Rgba);
        encoder.set_depth(BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|_| IconError::Damaged)?;
        writer
            .write_image_data(rgba)
            .map_err(|_| IconError::Damaged)?;
    }
    if out.len() > MAX_ICON_BYTES {
        return Err(IconError::StoredTooLarge);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A PNG of `width` × `height` whose color per pixel comes from `paint`.
    fn png_of(
        width: usize,
        height: usize,
        paint: impl Fn(usize, usize) -> [u8; 4] + Copy,
    ) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut encoder = Encoder::new(
                &mut out,
                u32::try_from(width).unwrap(),
                u32::try_from(height).unwrap(),
            );
            encoder.set_color(ColorType::Rgba);
            encoder.set_depth(BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            let pixels: Vec<u8> = (0..height)
                .flat_map(|y| (0..width).map(move |x| paint(x, y)))
                .flatten()
                .collect();
            writer.write_image_data(&pixels).unwrap();
        }
        out
    }

    /// The dimensions of a PNG the way the pipeline reads them, without decoding pixels.
    fn png_size(bytes: &[u8]) -> (u32, u32) {
        let mut decoder = Decoder::new(Cursor::new(bytes));
        decoder.set_transformations(Transformations::normalize_to_color8());
        let reader = decoder.read_info().unwrap();
        (reader.info().width, reader.info().height)
    }

    fn jpeg_of(width: usize, height: usize) -> Vec<u8> {
        let rgba: Vec<u8> = (0..width * height * 4)
            .map(|index| [120, 60, 200, 255][index % 4])
            .collect();
        let mut out = Vec::new();
        let encoder = jpeg_encoder::Encoder::new(&mut out, 90);
        encoder
            .encode(
                &rgba,
                u16::try_from(width).unwrap(),
                u16::try_from(height).unwrap(),
                jpeg_encoder::ColorType::Rgba,
            )
            .unwrap();
        out
    }

    #[test]
    fn a_small_png_is_kept_at_its_own_size_and_reencoded_as_png() {
        let input = png_of(20, 10, |x, y| {
            [
                u8::try_from(x).unwrap_or(u8::MAX),
                u8::try_from(y).unwrap_or(u8::MAX),
                9,
                255,
            ]
        });

        let icon = prepare_icon(&input).unwrap();

        assert!(icon.starts_with(PNG_MAGIC));
        assert_eq!(png_size(&icon), (20, 10));
    }

    #[test]
    fn a_larger_image_is_boxed_down_to_fit_the_icon_square() {
        let input = png_of(128, 64, |_, _| [10, 20, 30, 255]);

        let icon = prepare_icon(&input).unwrap();

        assert_eq!(png_size(&icon), (64, 32));
    }

    #[test]
    fn one_pixel_over_the_square_is_downscaled_on_both_sides() {
        let input = png_of(65, 65, |_, _| [10, 20, 30, 255]);

        let icon = prepare_icon(&input).unwrap();

        assert_eq!(png_size(&icon), (64, 64));
    }

    #[test]
    fn a_downscaled_pixel_is_the_average_of_its_box() {
        // The color changes inside one output box (source column 64 is red, 65 blue), so that
        // column must average the two; the columns at each end hold a single source color.
        let input = png_of(128, 4, |x, _| {
            if x < 65 {
                [255, 0, 0, 255]
            } else {
                [0, 0, 255, 255]
            }
        });

        let icon = prepare_icon(&input).unwrap();
        assert_eq!(png_size(&icon), (64, 2));
        let mut decoder = Decoder::new(Cursor::new(&icon));
        decoder.set_transformations(Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().unwrap();
        let mut buffer = vec![0_u8; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut buffer).unwrap();
        // Output column 32 covers source columns 64 and 65.
        assert_eq!(&buffer[..4], &[255, 0, 0, 255]);
        assert_eq!(&buffer[(4 * 32)..(4 * 32 + 4)], &[127, 0, 127, 255]);
        assert_eq!(&buffer[(4 * 63)..(4 * 63 + 4)], &[0, 0, 255, 255]);
    }

    #[test]
    fn a_jpeg_is_read_and_stored_as_png() {
        let input = jpeg_of(100, 50);

        let icon = prepare_icon(&input).unwrap();

        assert!(icon.starts_with(PNG_MAGIC));
        assert_eq!(png_size(&icon), (64, 32));
    }

    /// A grayscale PNG, so the gray path of the widening is covered too.
    fn gray_png(width: usize, height: usize, value: u8) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut encoder = Encoder::new(
                &mut out,
                u32::try_from(width).unwrap(),
                u32::try_from(height).unwrap(),
            );
            encoder.set_color(ColorType::Grayscale);
            encoder.set_depth(BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer
                .write_image_data(&vec![value; width * height])
                .unwrap();
        }
        out
    }

    #[test]
    fn gray_and_transparent_pngs_keep_their_alpha() {
        let gray = gray_png(8, 8, 7);
        let icon = prepare_icon(&gray).unwrap();
        let decoder = Decoder::new(Cursor::new(&icon));
        let mut reader = decoder.read_info().unwrap();
        let mut buffer = vec![0_u8; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut buffer).unwrap();
        assert_eq!(&buffer[..4], &[7, 7, 7, 255]);

        let clear = png_of(8, 8, |_, _| [1, 2, 3, 0]);
        let icon = prepare_icon(&clear).unwrap();
        let decoder = Decoder::new(Cursor::new(&icon));
        let mut reader = decoder.read_info().unwrap();
        let mut buffer = vec![0_u8; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut buffer).unwrap();
        assert_eq!(&buffer[..4], &[1, 2, 3, 0]);
    }

    #[test]
    fn a_file_over_the_input_cap_is_refused_before_it_is_read() {
        let huge = vec![0_u8; MAX_INPUT_BYTES + 1];

        assert_eq!(prepare_icon(&huge).unwrap_err(), IconError::InputTooLarge);
    }

    #[test]
    fn something_that_is_not_an_image_is_refused() {
        assert_eq!(prepare_icon(b"").unwrap_err(), IconError::UnsupportedFormat);
        assert_eq!(
            prepare_icon(b"not an image at all").unwrap_err(),
            IconError::UnsupportedFormat
        );
    }

    #[test]
    fn a_png_that_declares_huge_dimensions_is_refused_before_decoding() {
        // A valid signature and IHDR for a 4000 × 4000 image, then nothing: the dimensions are
        // read from the header, so the refusal happens without ever allocating a frame.
        let mut header = Vec::new();
        header.extend_from_slice(&4000_u32.to_be_bytes());
        header.extend_from_slice(&4000_u32.to_be_bytes());
        header.extend_from_slice(&[8, 6, 0, 0, 0]);
        let mut bytes = Vec::new();
        bytes.extend_from_slice(PNG_MAGIC);
        bytes.extend_from_slice(&u32::try_from(header.len()).unwrap().to_be_bytes());
        bytes.extend_from_slice(b"IHDR");
        bytes.extend_from_slice(&header);
        // The chunk checksum covers the chunk type and its data.
        let mut checksummed = b"IHDR".to_vec();
        checksummed.extend_from_slice(&header);
        bytes.extend_from_slice(&crc32fast::hash(&checksummed).to_be_bytes());
        // `read_info` stops at the first `IDAT`; an empty one is enough to get there, and the
        // pipeline refuses the image on its dimensions before decoding any pixel.
        bytes.extend_from_slice(&0_u32.to_be_bytes());
        bytes.extend_from_slice(b"IDAT");
        let empty_data = b"IDAT".to_vec();
        bytes.extend_from_slice(&crc32fast::hash(&empty_data).to_be_bytes());

        assert_eq!(prepare_icon(&bytes).unwrap_err(), IconError::ImageTooLarge);
    }

    #[test]
    fn a_truncated_png_is_refused_as_damaged() {
        let input = png_of(8, 8, |_, _| [0, 0, 0, 255]);
        let truncated = &input[..input.len() / 2];

        assert_eq!(prepare_icon(truncated).unwrap_err(), IconError::Damaged);
    }

    #[test]
    fn a_damaged_jpeg_is_refused_as_damaged() {
        let mut input = jpeg_of(16, 16);
        input.truncate(input.len() / 2);

        assert_eq!(prepare_icon(&input).unwrap_err(), IconError::Damaged);
    }

    #[test]
    fn a_prepared_icon_always_fits_the_vault_cap() {
        let input = png_of(ICON_SIDE as usize, ICON_SIDE as usize, |_, _| {
            [255, 255, 255, 255]
        });

        let icon = prepare_icon(&input).unwrap();

        assert!(icon.len() <= MAX_ICON_BYTES);
    }
}
