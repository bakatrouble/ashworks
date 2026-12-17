// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.helpers.JpegFixer`
//! (JpegFixer.java:31-171): removes EOI+SOI
//! pairs, a leading EOI+SOI header, and second
//! or more SOI markers so strict decoders accept
//! the stream. Used by the image exporter's
//! JPEG decode path (Java `getOriginalImageData`
//! in the DefineBitsJPEG* tags); the passthrough
//! export arm stays verbatim like upstream.
//! Java `read()` -1 ports as `None`.

/// JPEG start-of-image marker byte (Java `SOI`).
pub const SOI: u8 = 0xD8;
/// JPEG end-of-image marker byte (Java `EOI`).
pub const EOI: u8 = 0xD9;

/// Whether a marker byte carries a length
/// field (Java `JpegMarker.markerHasLength`,
/// JpegMarker.java:106-118: everything except
/// TEM(0)/SOI/EOI/RST0-7).
#[must_use]
pub fn marker_has_length(marker: u8) -> bool {
    marker != 0 && marker != SOI && marker != EOI && !(0xD0..=0xD7).contains(&marker)
}

/// Fixes a JPEG byte stream (Java `fixJpeg`,
/// JpegFixer.java:36-171). Non-JPEG input is
/// copied through unchanged.
#[must_use]
#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "statement-for-statement port of the Java stream state machine"
)]
pub fn fix_jpeg(data: &[u8]) -> Vec<u8> {
    let mut cursor = Cursor { data, pos: 0 };
    let mut out: Vec<u8> = Vec::with_capacity(data.len());
    let mut prev_eoi = false;

    let Some(first) = cursor.read() else {
        return out;
    };
    if first == 0xFF {
        let Some(second) = cursor.read() else {
            out.push(0xFF);
            return out;
        };
        if second != SOI && second != EOI {
            out.extend_from_slice(&[0xFF, second]);
            cursor.copy_rest(&mut out);
            return out;
        }
        if second == EOI {
            let val1 = cursor.read();
            let mut val2 = cursor.read();
            if val1 == Some(0xFF) && val2 == Some(SOI) {
                let val1b = cursor.read();
                val2 = cursor.read();
                if val1b != Some(0xFF) || val2 != Some(SOI) {
                    out.extend_from_slice(&[0xFF, EOI, 0xFF, SOI]);
                    push_if_present(&mut out, val1b);
                    push_if_present(&mut out, val2);
                    cursor.copy_rest(&mut out);
                    return out;
                }
            } else {
                out.extend_from_slice(&[0xFF, EOI]);
                push_if_present(&mut out, val1);
                push_if_present(&mut out, val2);
                cursor.copy_rest(&mut out);
                return out;
            }
        }
        out.extend_from_slice(&[0xFF, SOI]);
    } else {
        out.push(first);
        cursor.copy_rest(&mut out);
        return out;
    }

    // Main EOI+SOI removal loop (JpegFixer.java:110-166).
    'loopread: while let Some(current) = cursor.read() {
        if current == 0xFF {
            let marker = cursor.read();
            if marker == Some(0) {
                out.extend_from_slice(&[0xFF, 0]);
                prev_eoi = false;
                continue;
            }
            if marker == Some(SOI) {
                // Drop EOI+SOI pair or subsequent SOI.
            } else if prev_eoi {
                out.extend_from_slice(&[0xFF, EOI, 0xFF]);
                push_if_present(&mut out, marker);
            } else if marker != Some(EOI) {
                out.push(0xFF);
                push_if_present(&mut out, marker);
            }
            if let Some(marker_byte) = marker
                && marker_has_length(marker_byte)
            {
                let Some(len1) = cursor.read() else {
                    break;
                };
                let Some(len2) = cursor.read() else {
                    out.push(len1);
                    break;
                };
                out.push(len1);
                out.push(len2);
                let len = (i32::from(len1) << 8) + i32::from(len2);
                for _segment in 0..len - 2 {
                    let Some(segment_val) = cursor.read() else {
                        break 'loopread;
                    };
                    out.push(segment_val);
                }
            }
            prev_eoi = marker == Some(EOI);
        } else {
            out.push(current);
            prev_eoi = false;
        }
    }
    if prev_eoi {
        out.extend_from_slice(&[0xFF, EOI]);
    }
    out
}

fn push_if_present(out: &mut Vec<u8>, value: Option<u8>) {
    if let Some(byte) = value {
        out.push(byte);
    }
}

/// Byte cursor with Java `InputStream.read()`
/// semantics (`None` at end).
struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl Cursor<'_> {
    fn read(&mut self) -> Option<u8> {
        match self.data.get(self.pos) {
            Some(byte) => {
                self.pos += 1;
                Some(*byte)
            }
            None => None,
        }
    }

    fn copy_rest(&mut self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.data[self.pos..]);
        self.pos = self.data.len();
    }
}
