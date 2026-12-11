//! ASI Unix extra-field validation — port of
//! `flex2.compiler.swc.zip.AsiExtraField.parseFromLocalFileData`.
//!
//! Info-ZIP ASI block layout (`(Unix3) 0x756e`: header id, total size,
//! CRC-32 of the remaining data, mode, size/dev, uid, gid, link name).
//! The reader verifies the embedded CRC and throws `BadCRC` on mismatch
//! (`SwcException_en.properties`: `BadCRC= bad CRC checksum in zip file
//! of ${givenChecksum} instead of ${realChecksum}`, lowercase hex without
//! padding, like `Long.toHexString`).

/// ASI extra-field header id (`"nu"` little-endian).
const ASI_HEADER_ID: u16 = 0x756e;

/// CRC mismatch in an ASI extra block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadCrc {
    /// Stored checksum, lowercase hex (`Long.toHexString`).
    pub given: String,
    /// Computed CRC-32 of the remaining block bytes, lowercase hex.
    pub real: String,
}

impl std::fmt::Display for BadCrc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "bad CRC checksum in zip file of {} instead of {}",
            self.given, self.real
        )
    }
}

impl std::error::Error for BadCrc {}

/// Validate every ASI extra block in raw extra-field bytes (header id +
/// size + data sequences): the stored CRC-32 must match the remaining
/// block data. Returns the first mismatch, if any.
#[must_use]
pub fn validate_extra(extra: &[u8]) -> Option<BadCrc> {
    let mut rest = extra;
    while rest.len() >= 4 {
        let tag = u16::from_le_bytes([rest[0], rest[1]]);
        let size = usize::from(u16::from_le_bytes([rest[2], rest[3]]));
        rest = &rest[4..];
        if rest.len() < size {
            break;
        }
        let (data, tail) = rest.split_at(size);
        rest = tail;
        if tag != ASI_HEADER_ID || data.len() < 4 {
            continue;
        }
        let given = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
        let real = crc32(&data[4..]);
        if given != real {
            return Some(BadCrc {
                given: format!("{given:x}"),
                real: format!("{real:x}"),
            });
        }
    }
    None
}

/// CRC-32 (ISO 3309, zlib polynomial), matching `java.util.zip.CRC32`.
fn crc32(data: &[u8]) -> u32 {
    let mut hasher = crc32fast::Hasher::new();
    hasher.update(data);
    hasher.finalize()
}
