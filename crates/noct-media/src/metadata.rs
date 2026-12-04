//! Lossless removal of private metadata (EXIF, GPS, XMP, IPTC, comments) from JPEG, PNG and WebP.
//!
//! The image data is copied byte for byte. Only the EXIF orientation survives, in a minimal EXIF
//! block, so the picture is displayed the same way. Data appended after the end of the image (extra
//! pictures, motion-photo videos) is removed too. GIF is not handled.

use image::metadata::Orientation;

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const EXIF_HEADER: &[u8] = b"Exif\0\0";
const VP8X_EXIF: u8 = 0x08;
const VP8X_XMP: u8 = 0x04;

/// The file without private metadata; `None` if there is nothing to change.
pub fn strip(data: &[u8]) -> Option<Vec<u8>> {
    let out = if data.starts_with(&[0xFF, 0xD8]) {
        jpeg(data)
    } else if data.starts_with(PNG_SIGNATURE) {
        png(data)
    } else if data.len() >= 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        webp(data)
    } else {
        return None;
    };
    (out != data).then_some(out)
}

/// A TIFF block holding only the orientation tag; `None` if `exif` needs no rotation or flip.
fn orientation_only(exif: &[u8]) -> Option<Vec<u8>> {
    let tiff = exif.strip_prefix(EXIF_HEADER).unwrap_or(exif);
    let orientation = Orientation::from_exif_chunk(tiff).filter(|o| *o != Orientation::NoTransforms)?;
    // little endian, one IFD at offset 8, one SHORT entry (0x0112), no next IFD
    let mut out = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0".to_vec();
    out.extend_from_slice(&[orientation.to_exif(), 0, 0, 0, 0, 0, 0, 0]);
    Some(out)
}

/// Position of the next marker in entropy-coded data (stuffed bytes and restart markers excluded).
fn scan_end(data: &[u8]) -> usize {
    data.windows(2).position(|w| w[0] == 0xFF && !matches!(w[1], 0x00 | 0xD0..=0xD7 | 0xFF)).unwrap_or(data.len())
}

/// Keeps the segments needed to decode and colour the image: JFIF, ICC profile, Adobe transform and
/// every non-APP segment except comments. Stray bytes and truncated segments are dropped.
fn jpeg(data: &[u8]) -> Vec<u8> {
    let mut out = data[..2].to_vec();
    let mut pos = 2;
    while let Some(start) = data[pos..].iter().position(|b| *b == 0xFF) {
        pos += start;
        let Some(&marker) = data.get(pos + 1) else { break };
        match marker {
            // fill byte before a marker
            0xFF => pos += 1,
            0xD9 => {
                out.extend_from_slice(&[0xFF, 0xD9]);
                break;
            }
            // markers without a payload
            0x00 | 0x01 | 0xD0..=0xD8 => pos += 2,
            _ => {
                let Some(&[high, low]) = data.get(pos + 2..pos + 4) else { break };
                let end = pos + 2 + usize::from(u16::from_be_bytes([high, low]));
                if end < pos + 4 {
                    pos += 2;
                    continue;
                }
                let Some(segment) = data.get(pos..end) else { break };
                let payload = &segment[4..];
                let keep = match marker {
                    0xE0 => payload.starts_with(b"JFIF\0"),
                    0xE2 => payload.starts_with(b"ICC_PROFILE\0"),
                    0xEE => payload.starts_with(b"Adobe"),
                    0xE1..=0xEF | 0xFE => false,
                    _ => true,
                };
                if keep {
                    out.extend_from_slice(segment);
                } else if marker == 0xE1
                    && payload.starts_with(EXIF_HEADER)
                    && let Some(tiff) = orientation_only(payload)
                {
                    // the minimal block is always short enough for the 16-bit length
                    let length = (2 + EXIF_HEADER.len() + tiff.len()) as u16;
                    out.extend_from_slice(&[0xFF, 0xE1]);
                    out.extend_from_slice(&length.to_be_bytes());
                    out.extend_from_slice(EXIF_HEADER);
                    out.extend_from_slice(&tiff);
                }
                pos = end;
                if marker == 0xDA {
                    let entropy = scan_end(&data[pos..]);
                    out.extend_from_slice(&data[pos..pos + entropy]);
                    pos += entropy;
                }
            }
        }
    }
    out
}

fn crc32(data: &[u8]) -> u32 {
    !data.iter().fold(!0u32, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |c, _| (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg()))
    })
}

fn png_chunk(out: &mut Vec<u8>, kind: &[u8], payload: &[u8]) {
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(payload);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// Drops the EXIF, text and timestamp chunks, and everything after `IEND`.
fn png(data: &[u8]) -> Vec<u8> {
    let mut out = PNG_SIGNATURE.to_vec();
    let mut rest = &data[PNG_SIGNATURE.len()..];
    while let Some((head, tail)) = rest.split_first_chunk::<8>() {
        let length = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        let kind = &head[4..];
        let private = matches!(kind, b"eXIf" | b"tEXt" | b"zTXt" | b"iTXt" | b"tIME");
        // payload plus CRC
        let size = length.saturating_add(4);
        let Some(body) = tail.get(..size) else {
            // truncated chunk: kept as it is unless it carries metadata
            if !private {
                out.extend_from_slice(rest);
            }
            return out;
        };
        if !private {
            out.extend_from_slice(&rest[..8 + size]);
        } else if kind == b"eXIf"
            && let Some(tiff) = orientation_only(&body[..length])
        {
            png_chunk(&mut out, b"eXIf", &tiff);
        }
        if kind == b"IEND" {
            return out;
        }
        rest = &tail[size..];
    }
    out.extend_from_slice(rest);
    out
}

fn webp_chunk(out: &mut Vec<u8>, kind: &[u8], payload: &[u8]) {
    out.extend_from_slice(kind);
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
    // chunks are aligned to two bytes
    if payload.len() % 2 == 1 {
        out.push(0);
    }
}

/// Drops the `EXIF` and `XMP ` chunks, updates the `VP8X` flags and the RIFF size.
fn webp(data: &[u8]) -> Vec<u8> {
    let declared = u32::from_le_bytes([data[4], data[5], data[6], data[7]]) as usize;
    let end = declared.saturating_add(8).clamp(12, data.len());
    let mut out = data[..12].to_vec();
    let mut rest = &data[12..end];
    let (mut flags_at, mut has_exif) = (None, false);
    while let Some((head, tail)) = rest.split_first_chunk::<8>() {
        let length = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
        let kind = &head[..4];
        let private = matches!(kind, b"EXIF" | b"XMP ");
        let Some(payload) = tail.get(..length) else {
            if !private {
                out.extend_from_slice(rest);
            }
            rest = &[];
            break;
        };
        let size = (length + (length & 1)).min(tail.len());
        if !private {
            if kind == b"VP8X" && length > 0 {
                flags_at = Some(out.len() + 8);
            }
            out.extend_from_slice(&rest[..8 + size]);
        } else if kind == b"EXIF"
            && let Some(tiff) = orientation_only(payload)
        {
            webp_chunk(&mut out, b"EXIF", &tiff);
            has_exif = true;
        }
        rest = &tail[size..];
    }
    out.extend_from_slice(rest);
    if let Some(at) = flags_at {
        out[at] &= !(VP8X_EXIF | VP8X_XMP);
        if has_exif {
            out[at] |= VP8X_EXIF;
        }
    }
    // an unchanged body keeps its declared size
    if out[12..] != data[12..end] {
        let size = (out.len() - 8) as u32;
        out[4..8].copy_from_slice(&size.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};
    use std::io::Cursor;

    const SECRET: &[u8] = b"GPS-SECRET";

    fn picture(format: ImageFormat) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        DynamicImage::new_rgb8(30, 10).write_to(&mut out, format).unwrap();
        out.into_inner()
    }

    /// TIFF block with the given orientation, followed by private data.
    fn tiff(orientation: u8) -> Vec<u8> {
        let mut t = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0".to_vec();
        t.extend_from_slice(&[orientation, 0, 0, 0, 0, 0, 0, 0]);
        t.extend_from_slice(SECRET);
        t
    }

    fn segment(marker: u8, payload: &[u8]) -> Vec<u8> {
        [&[0xFF, marker][..], &((payload.len() + 2) as u16).to_be_bytes(), payload].concat()
    }

    fn with_segments(jpeg: &[u8], segments: &[Vec<u8>]) -> Vec<u8> {
        [&jpeg[..2], &segments.concat(), &jpeg[2..]].concat()
    }

    fn contains(data: &[u8], needle: &[u8]) -> bool {
        data.windows(needle.len()).any(|w| w == needle)
    }

    fn decoded(data: &[u8]) -> (Vec<u8>, Orientation) {
        let mut decoder = ImageReader::new(Cursor::new(data)).with_guessed_format().unwrap().into_decoder().unwrap();
        let orientation = decoder.orientation().unwrap();
        (DynamicImage::from_decoder(decoder).unwrap().into_bytes(), orientation)
    }

    #[test]
    fn jpeg_metadata_and_trailing_data_are_removed() {
        let clean = picture(ImageFormat::Jpeg);
        let dirty = with_segments(
            &clean,
            &[
                segment(0xE1, &[EXIF_HEADER, &tiff(1)].concat()),
                segment(0xE1, &[&b"http://ns.adobe.com/xap/1.0/\0"[..], SECRET].concat()),
                segment(0xE2, &[&b"MPF\0"[..], SECRET].concat()),
                segment(0xED, SECRET),
                segment(0xFE, SECRET),
            ],
        );
        let dirty = [dirty, SECRET.to_vec()].concat();
        assert_eq!(strip(&dirty), Some(clean.clone()));
        assert_eq!(strip(&clean), None);
    }

    #[test]
    fn jpeg_keeps_the_orientation_and_the_colour_profile() {
        let clean = picture(ImageFormat::Jpeg);
        let icc = segment(0xE2, b"ICC_PROFILE\0\x01\x01profile");
        let dirty = with_segments(&clean, &[segment(0xE1, &[EXIF_HEADER, &tiff(6)].concat()), icc.clone()]);
        let out = strip(&dirty).unwrap();
        assert!(!contains(&out, SECRET));
        assert!(contains(&out, &icc));
        assert_eq!(decoded(&out), (decoded(&clean).0, Orientation::Rotate90));
        assert_eq!(strip(&out), None);
    }

    #[test]
    fn a_truncated_jpeg_loses_the_incomplete_segment() {
        let data = [&[0xFF, 0xD8, 0xFF, 0xE1, 0x00, 0xFF][..], EXIF_HEADER, SECRET].concat();
        assert_eq!(strip(&data), Some(vec![0xFF, 0xD8]));
    }

    #[test]
    fn png_metadata_is_removed_and_the_orientation_kept() {
        let clean = picture(ImageFormat::Png);
        // IHDR ends at byte 33
        for orientation in [1u8, 6] {
            let mut dirty = clean[..33].to_vec();
            png_chunk(&mut dirty, b"eXIf", &tiff(orientation));
            for kind in [b"tEXt", b"zTXt", b"iTXt", b"tIME"] {
                png_chunk(&mut dirty, kind, SECRET);
            }
            dirty.extend_from_slice(&clean[33..]);
            dirty.extend_from_slice(SECRET);
            let out = strip(&dirty).unwrap();
            assert!(!contains(&out, SECRET));
            let expected = Orientation::from_exif(orientation).unwrap();
            assert_eq!(decoded(&out), (decoded(&clean).0, expected));
            assert_eq!(strip(&out), None);
            if orientation == 1 {
                assert_eq!(out, clean);
            }
        }
        assert_eq!(strip(&clean), None);
    }

    #[test]
    fn webp_metadata_is_removed_and_the_header_updated() {
        let still = picture(ImageFormat::WebP);
        // canvas 30x10: width and height minus one, 24 bit
        let header = |flags: u8| [flags, 0, 0, 0, 29, 0, 0, 9, 0, 0];
        let build = |flags: u8, extra: &[(&[u8], Vec<u8>)]| {
            let mut out = b"RIFF\0\0\0\0WEBP".to_vec();
            webp_chunk(&mut out, b"VP8X", &header(flags));
            out.extend_from_slice(&still[12..]);
            for (kind, payload) in extra {
                webp_chunk(&mut out, kind, payload);
            }
            let size = (out.len() - 8) as u32;
            out[4..8].copy_from_slice(&size.to_le_bytes());
            out
        };
        let clean = build(0, &[]);
        let dirty = build(VP8X_EXIF | VP8X_XMP, &[(b"EXIF", tiff(1)), (b"XMP ", SECRET.to_vec())]);
        let dirty = [dirty, SECRET.to_vec()].concat();
        assert_eq!(strip(&dirty), Some(clean.clone()));
        assert_eq!(strip(&clean), None);
        assert_eq!(strip(&still), None);

        let rotated = strip(&build(VP8X_EXIF, &[(b"EXIF", tiff(8))])).unwrap();
        assert!(!contains(&rotated, SECRET));
        assert_eq!(decoded(&rotated), (decoded(&clean).0, Orientation::Rotate270));
    }

    #[test]
    fn unknown_or_malformed_input_is_left_alone() {
        assert_eq!(strip(b"not an image"), None);
        assert_eq!(strip(&[PNG_SIGNATURE, &[7; 40]].concat()), None);
        assert_eq!(strip(&[PNG_SIGNATURE, &[0; 40]].concat()), None);
        assert_eq!(strip(b"RIFF\xff\xff\xff\xffWEBPabc"), None);
    }
}
