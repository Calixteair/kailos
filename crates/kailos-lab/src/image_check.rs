//! Checks on screenshots taken by a scenario, on the host side.

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use png::{ColorType, Decoder, Transformations};

use crate::error::{LabError, Result};

fn unreadable(path: &Path, err: impl std::fmt::Display) -> LabError {
    LabError::Env(format!("cannot read the PNG {}: {err}", path.display()))
}

/// Largest side of a screenshot that is checked, in pixels.
const MAX_SIDE: u32 = 8192;
/// Largest decoded buffer of a screenshot that is checked, in bytes.
const MAX_BUFFER: usize = 256 << 20;

/// Values of one pixel as `rrggbb`; grey levels are repeated, alpha is left out.
fn hex(color: ColorType, pixel: &[u8]) -> String {
    match color {
        ColorType::Grayscale | ColorType::GrayscaleAlpha => {
            format!("{0:02x}{0:02x}{0:02x}", pixel[0])
        }
        _ => format!("{:02x}{:02x}{:02x}", pixel[0], pixel[1], pixel[2]),
    }
}

/// Fail when every pixel of the PNG at `path` is equal: a black or blank
/// screen is a capture that shows nothing. Palette, grey, alpha and 16-bit
/// images are normalised to 8-bit channels before the comparison.
pub fn not_uniform(path: &Path) -> Result<()> {
    let file = File::open(path).map_err(|e| unreadable(path, e))?;
    let mut decoder = Decoder::new(BufReader::new(file));
    decoder.set_transformations(Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|e| unreadable(path, e))?;
    let (width, height) = reader.info().size();
    let too_large = || {
        LabError::Env(format!(
            "screenshot is too large to check ({width}x{height})"
        ))
    };
    if width > MAX_SIDE || height > MAX_SIDE {
        return Err(too_large());
    }
    let size = reader
        .output_buffer_size()
        .filter(|size| *size <= MAX_BUFFER)
        .ok_or_else(too_large)?;
    let mut buf = vec![0; size];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| unreadable(path, e))?;
    // Normalised: one byte per channel.
    let pixel = info.color_type.samples();
    let data = &buf[..info.line_size * info.height as usize];
    let first = data
        .get(..pixel)
        .ok_or_else(|| unreadable(path, "empty image"))?;
    let rows = data.chunks(info.line_size);
    if rows
        .flat_map(|row| row[..info.width as usize * pixel].chunks(pixel))
        .all(|p| p == first)
    {
        return Err(LabError::Env(format!(
            "screenshot is a single uniform colour (#{})",
            hex(info.color_type, first)
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::testing::TempDir;
    use png::{BitDepth, Encoder};

    fn write(
        dir: &TempDir,
        color: ColorType,
        depth: BitDepth,
        data: &[u8],
        palette: bool,
    ) -> std::path::PathBuf {
        let path = dir.path().join("t.png");
        let mut enc = Encoder::new(File::create(&path).unwrap(), 2, 2);
        enc.set_color(color);
        enc.set_depth(depth);
        if palette {
            enc.set_palette(vec![0, 0, 0, 255, 0, 0]);
        }
        enc.write_header().unwrap().write_image_data(data).unwrap();
        path
    }

    /// CRC-32 of PNG chunks (bitwise, small inputs only).
    fn crc32(data: &[u8]) -> u32 {
        let mut crc = !0u32;
        for byte in data {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = if crc & 1 == 1 {
                    (crc >> 1) ^ 0xedb8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }

    // verifies: SPEC-0006/AC-4
    #[test]
    fn a_huge_declared_size_is_refused_before_allocating() {
        let dir = TempDir::new("img");
        let path = dir.path().join("huge.png");
        let chunk = |kind: &[u8], data: &[u8]| {
            let mut out = u32::try_from(data.len()).unwrap().to_be_bytes().to_vec();
            let mut body = kind.to_vec();
            body.extend_from_slice(data);
            out.extend_from_slice(&body);
            out.extend_from_slice(&crc32(&body).to_be_bytes());
            out
        };
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&60_000u32.to_be_bytes());
        ihdr.extend_from_slice(&60_000u32.to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
        let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
        bytes.extend(chunk(b"IHDR", &ihdr));
        bytes.extend(chunk(b"IDAT", &[0x78, 0x9c, 0x03, 0x00]));
        bytes.extend(chunk(b"IEND", &[]));
        std::fs::write(&path, bytes).unwrap();
        let err = not_uniform(&path).unwrap_err().to_string();
        assert_eq!(err, "screenshot is too large to check (60000x60000)");
    }

    // verifies: SPEC-0006/AC-4
    #[test]
    fn uniform_image_fails() {
        let dir = TempDir::new("img");
        let path = write(
            &dir,
            ColorType::Rgb,
            BitDepth::Eight,
            &[0x12, 0xab, 0xff].repeat(4),
            false,
        );
        let err = not_uniform(&path).unwrap_err().to_string();
        assert_eq!(err, "screenshot is a single uniform colour (#12abff)");
    }

    // verifies: SPEC-0006/AC-4
    #[test]
    fn an_image_with_two_colours_passes() {
        let dir = TempDir::new("img");
        let mut data = [0u8; 12];
        data[11] = 1;
        let path = write(&dir, ColorType::Rgb, BitDepth::Eight, &data, false);
        not_uniform(&path).unwrap();
    }

    // verifies: SPEC-0006/AC-4
    #[test]
    fn grey_alpha_and_16_bit_images_are_normalised() {
        let dir = TempDir::new("img");
        let grey = write(&dir, ColorType::Grayscale, BitDepth::Eight, &[7; 4], false);
        assert!(
            not_uniform(&grey)
                .unwrap_err()
                .to_string()
                .contains("#070707")
        );
        let alpha = write(
            &dir,
            ColorType::Rgba,
            BitDepth::Eight,
            &[0, 0, 0, 255].repeat(4),
            false,
        );
        assert!(
            not_uniform(&alpha)
                .unwrap_err()
                .to_string()
                .contains("#000000")
        );
        let wide = write(
            &dir,
            ColorType::Rgb,
            BitDepth::Sixteen,
            &[1, 2, 3, 4, 5, 6].repeat(4),
            false,
        );
        assert!(not_uniform(&wide).is_err());
        let mut mixed = [1, 2, 3, 4, 5, 6].repeat(4);
        mixed[18] = 9;
        assert!(
            not_uniform(&write(
                &dir,
                ColorType::Rgb,
                BitDepth::Sixteen,
                &mixed,
                false
            ))
            .is_ok()
        );
    }

    // verifies: SPEC-0006/AC-4
    #[test]
    fn palette_images_compare_the_colours_not_the_indexes() {
        let dir = TempDir::new("img");
        let same = write(&dir, ColorType::Indexed, BitDepth::Eight, &[1; 4], true);
        assert!(
            not_uniform(&same)
                .unwrap_err()
                .to_string()
                .contains("#ff0000")
        );
        let two = write(
            &dir,
            ColorType::Indexed,
            BitDepth::Eight,
            &[0, 1, 1, 1],
            true,
        );
        not_uniform(&two).unwrap();
    }

    // verifies: internal — unreadable files are lab errors, not a verdict
    #[test]
    fn missing_or_broken_files_are_errors() {
        let dir = TempDir::new("img");
        assert!(not_uniform(&dir.path().join("none.png")).is_err());
        let bad = dir.path().join("bad.png");
        std::fs::write(&bad, b"not a png").unwrap();
        let err = not_uniform(&bad).unwrap_err().to_string();
        assert!(err.contains("cannot read the PNG"), "{err}");
    }
}
