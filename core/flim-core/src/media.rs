// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Removes where a photo was taken and who took it before it is sent
//! (decision 016). Pictures in other formats, and videos, are made clean by
//! the app's own export, and are refused here until they are.

use crate::{Error, Result};

/// Returns the picture without the details that identify where, when and with
/// what it was taken, keeping what is needed to show it the right way up.
pub fn strip_metadata(content_type: &str, bytes: &[u8]) -> Result<Vec<u8>> {
    match content_type {
        "image/jpeg" | "image/jpg" => strip_jpeg(bytes),
        "image/png" => strip_png(bytes),
        "image/webp" => strip_webp(bytes),
        // Nothing in these says where they were made.
        "image/gif" | "application/pdf" | "text/plain" => Ok(bytes.to_vec()),
        _ => Err(Error::Invalid(
            "metadata cannot be removed from this format",
        )),
    }
}

/// Whether this format is one `strip_metadata` can make clean.
pub fn can_strip(content_type: &str) -> bool {
    matches!(
        content_type,
        "image/jpeg" | "image/jpg" | "image/png" | "image/webp" | "image/gif"
    )
}

fn bad() -> Error {
    Error::Invalid("picture")
}

/// The orientation a JPEG's EXIF names (1 to 8), if any.
fn jpeg_orientation(exif: &[u8]) -> Option<u16> {
    let tiff = exif.strip_prefix(b"Exif\0\0")?;
    let little = match tiff.get(..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let u16_at = |at: usize| -> Option<u16> {
        let b = tiff.get(at..at + 2)?;
        Some(if little {
            u16::from_le_bytes([b[0], b[1]])
        } else {
            u16::from_be_bytes([b[0], b[1]])
        })
    };
    let u32_at = |at: usize| -> Option<u32> {
        let b = tiff.get(at..at + 4)?;
        Some(if little {
            u32::from_le_bytes([b[0], b[1], b[2], b[3]])
        } else {
            u32::from_be_bytes([b[0], b[1], b[2], b[3]])
        })
    };
    if u16_at(2)? != 42 {
        return None;
    }
    let ifd = u32_at(4)? as usize;
    let count = u16_at(ifd)? as usize;
    for entry in 0..count.min(256) {
        let at = ifd + 2 + entry * 12;
        if u16_at(at)? == 0x0112 {
            let value = u16_at(at + 8)?;
            return (1..=8).contains(&value).then_some(value);
        }
    }
    None
}

/// An EXIF segment that holds only the orientation.
fn orientation_segment(orientation: u16) -> Vec<u8> {
    let mut tiff = Vec::new();
    tiff.extend(b"MM\0*\0\0\0\x08"); // big endian, IFD at 8
    tiff.extend(1_u16.to_be_bytes()); // one entry
    tiff.extend(0x0112_u16.to_be_bytes());
    tiff.extend(3_u16.to_be_bytes()); // SHORT
    tiff.extend(1_u32.to_be_bytes());
    tiff.extend(orientation.to_be_bytes());
    tiff.extend([0, 0]);
    tiff.extend(0_u32.to_be_bytes()); // no next IFD
    let mut segment = vec![0xFF, 0xE1];
    let length = (2 + 6 + tiff.len()) as u16;
    segment.extend(length.to_be_bytes());
    segment.extend(b"Exif\0\0");
    segment.extend(tiff);
    segment
}

fn strip_jpeg(bytes: &[u8]) -> Result<Vec<u8>> {
    if bytes.get(..2) != Some(&[0xFF, 0xD8]) {
        return Err(bad());
    }
    let mut out = vec![0xFF, 0xD8];
    let mut at = 2;
    let mut orientation = None;
    // Where the orientation goes: after the JFIF segment, or at the start.
    let mut insert_at = 2;
    let mut scanned = false;
    loop {
        // A picture that was cut short is shown as far as it goes.
        if scanned && at >= bytes.len() {
            break;
        }
        // Padding between segments.
        while bytes.get(at) == Some(&0xFF) && bytes.get(at + 1) == Some(&0xFF) {
            at += 1;
        }
        if bytes.get(at) != Some(&0xFF) {
            return Err(bad());
        }
        let marker = *bytes.get(at + 1).ok_or_else(bad)?;
        match marker {
            // The end. What some cameras put after it, such as a second picture
            // with details of its own, is left out.
            0xD9 if scanned => break,
            0xD9 => return Err(bad()),
            // Markers without a length.
            0x01 | 0xD0..=0xD7 => {
                out.extend_from_slice(&bytes[at..at + 2]);
                at += 2;
            }
            _ => {
                let length = u16::from_be_bytes([
                    *bytes.get(at + 2).ok_or_else(bad)?,
                    *bytes.get(at + 3).ok_or_else(bad)?,
                ]) as usize;
                let end = at + 2 + length;
                let segment = bytes.get(at..end).ok_or_else(bad)?;
                let body = &segment[4..];
                let keep = match marker {
                    // The EXIF and XMP, from which only the orientation is kept.
                    0xE1 => {
                        if orientation.is_none() {
                            orientation = jpeg_orientation(body);
                        }
                        false
                    }
                    // JFIF, the colour profile and Adobe's colour transform.
                    0xE0 => body.starts_with(b"JFIF\0"),
                    0xE2 => body.starts_with(b"ICC_PROFILE\0"),
                    0xEE => body.starts_with(b"Adobe"),
                    // Other application data, such as IPTC, and comments.
                    0xE3..=0xED | 0xEF | 0xFE => false,
                    _ => true,
                };
                if keep {
                    out.extend_from_slice(segment);
                    if marker == 0xE0 {
                        insert_at = out.len();
                    }
                }
                at = end;
                // The picture itself, up to the next marker. There may be more
                // than one part, with other segments in between.
                if marker == 0xDA {
                    let next = (at..bytes.len()).find(|&i| {
                        bytes[i] == 0xFF
                            && !matches!(bytes.get(i + 1), None | Some(0x00 | 0xD0..=0xD7 | 0xFF))
                    });
                    let until = next.unwrap_or(bytes.len());
                    out.extend_from_slice(&bytes[at..until]);
                    at = until;
                    scanned = true;
                }
            }
        }
    }
    out.extend([0xFF, 0xD9]);
    if let Some(orientation) = orientation.filter(|orientation| *orientation != 1) {
        out.splice(insert_at..insert_at, orientation_segment(orientation));
    }
    Ok(out)
}

fn strip_png(bytes: &[u8]) -> Result<Vec<u8>> {
    const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
    if !bytes.starts_with(SIGNATURE) {
        return Err(bad());
    }
    let mut out = SIGNATURE.to_vec();
    let mut at = SIGNATURE.len();
    while at < bytes.len() {
        let header = bytes.get(at..at + 8).ok_or_else(bad)?;
        let length = u32::from_be_bytes([header[0], header[1], header[2], header[3]]) as usize;
        let end = at + 12 + length;
        let chunk = bytes.get(at..end).ok_or_else(bad)?;
        // Text, the time, and EXIF are where the details are.
        if !matches!(
            &header[4..8],
            b"tEXt" | b"zTXt" | b"iTXt" | b"tIME" | b"eXIf"
        ) {
            out.extend_from_slice(chunk);
        }
        // Anything after the picture is left out.
        if &header[4..8] == b"IEND" {
            return Ok(out);
        }
        at = end;
    }
    Err(bad())
}

fn strip_webp(bytes: &[u8]) -> Result<Vec<u8>> {
    if bytes.get(..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WEBP") {
        return Err(bad());
    }
    // Anything after the picture is left out.
    let size = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    let bytes = bytes.get(..size.saturating_add(8)).unwrap_or(bytes);
    let mut body = b"WEBP".to_vec();
    let mut at = 12;
    while at < bytes.len() {
        let header = bytes.get(at..at + 8).ok_or_else(bad)?;
        let length = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
        let padded = length + (length & 1);
        let end = at + 8 + padded;
        let chunk = bytes.get(at..end.min(bytes.len())).ok_or_else(bad)?;
        match &header[..4] {
            b"EXIF" | b"XMP " => {}
            b"VP8X" => {
                // The flags that say EXIF and XMP are present are cleared.
                let mut chunk = chunk.to_vec();
                if let Some(flags) = chunk.get_mut(8) {
                    *flags &= !(0x08 | 0x04);
                }
                body.extend(chunk);
            }
            _ => body.extend_from_slice(chunk),
        }
        at = end;
    }
    let mut out = b"RIFF".to_vec();
    out.extend((body.len() as u32).to_le_bytes());
    out.extend(body);
    Ok(out)
}
