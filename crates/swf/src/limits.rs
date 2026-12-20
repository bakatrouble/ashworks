//! Bounded SWF decompression for untrusted input.
//!
//! Ruffle's `swf` 0.5 `decompress_swf` caps only the initial
//! `Vec::with_capacity` at 128 MiB, then `read_to_end`s up to the declared
//! `FileLength` — a tiny CWS/ZWS header can declare ~4 GiB and the inflate
//! grows the buffer to it (the LZMA path materializes the whole output
//! the same way). [`decompress_swf_checked`] rejects from the header
//! before any inflate allocation; the post-check re-verifies the body
//! size as defense in depth.

use swf::{decompress_swf, error};

/// Maximum declared uncompressed SWF length (`FileLength`, including the
/// 8-byte signature/version/length header) accepted on untrusted input.
///
/// 64 MiB is far above real-world files (playerglobal `library.swf` is
/// ~0.3 MiB; the largest SDK SWC library images are ~1.3 MiB) with two
/// orders of magnitude of headroom.
pub const MAX_FILE_LENGTH: u32 = 64 * 1024 * 1024;

/// Decompress an SWF held in memory, rejecting headers whose declared
/// uncompressed length exceeds [`MAX_FILE_LENGTH`] before any inflate
/// allocation happens.
pub fn decompress_swf_checked(bytes: &[u8]) -> Result<swf::SwfBuf, error::Error> {
    if bytes.len() >= 8 {
        let declared = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        if declared > MAX_FILE_LENGTH {
            return Err(error::Error::invalid_data(format!(
                "SWF file length {declared} exceeds limit {MAX_FILE_LENGTH}"
            )));
        }
    }
    let buf = decompress_swf(bytes)?;
    if u64::try_from(buf.data.len()).map_or(true, |n| n + 8 > u64::from(MAX_FILE_LENGTH)) {
        return Err(error::Error::invalid_data(format!(
            "SWF decompressed body {} exceeds limit {MAX_FILE_LENGTH}",
            buf.data.len() + 8
        )));
    }
    Ok(buf)
}

/// Read one ABC payload with forged-count protection.
///
/// The Ruffle AVM2 reader materializes counted sections with
/// `collect()`/`with_capacity(count)` before consuming the entries, so a
/// corrupt `u30` count (e.g. `int_count = 0x3fffffff` in a 20-byte file)
/// aborts on allocation instead of returning a parse error. [`check_abc_counts`]
/// walks the section structure first — every count must fit in the bytes
/// remaining (each entry consumes ≥1 byte) — then the real reader runs.
pub fn read_abc_checked(data: &[u8]) -> Result<swf::avm2::types::AbcFile, swf::error::Error> {
    check_abc_counts(data)?;
    Ok(swf::avm2::read::Reader::new(data).read()?)
}

fn eof() -> swf::error::Error {
    error::Error::invalid_data("unexpected end of ABC data")
}

fn count_eof() -> swf::error::Error {
    error::Error::invalid_data("ABC count exceeds remaining input")
}

/// Cursor mirroring `swf::avm2::read::Reader` section shapes, skipping
/// entries without allocating.
struct Walker<'a> {
    data: &'a [u8],
    pos: usize,
}

impl Walker<'_> {
    fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }

    fn u8(&mut self) -> Result<u8, swf::error::Error> {
        let byte = *self.data.get(self.pos).ok_or_else(eof)?;
        self.pos += 1;
        Ok(byte)
    }

    fn skip(&mut self, n: usize) -> Result<(), swf::error::Error> {
        if n > self.remaining() {
            return Err(eof());
        }
        self.pos += n;
        Ok(())
    }

    fn u16(&mut self) -> Result<(), swf::error::Error> {
        self.skip(2)
    }

    /// Mirror of `ReadSwfExt::read_encoded_u32` (≤5 bytes).
    fn u30(&mut self) -> Result<u32, swf::error::Error> {
        let mut val: u32 = 0;
        for i in (0..35).step_by(7) {
            let byte = u32::from(self.u8()?);
            val |= (byte & 0x7f) << i;
            if byte & 0x80 == 0 {
                break;
            }
        }
        Ok(val)
    }

    /// A counted section of `count` entries, each ≥ `min_each` bytes:
    /// reject counts the remaining input cannot possibly contain.
    fn check_count(&self, count: u32, min_each: usize) -> Result<(), swf::error::Error> {
        if (count as usize)
            .checked_mul(min_each)
            .is_none_or(|n| n > self.remaining())
        {
            return Err(count_eof());
        }
        Ok(())
    }

    fn skip_u30s(&mut self, n: u32) -> Result<(), swf::error::Error> {
        self.check_count(n, 1)?;
        for _ in 0..n {
            self.u30()?;
        }
        Ok(())
    }

    fn trait_(&mut self) -> Result<(), swf::error::Error> {
        self.u30()?;
        let flags = self.u8()?;
        match flags & 0x0f {
            0 | 6 => {
                self.u30()?;
                self.u30()?;
                let index = self.u30()?;
                if index != 0 {
                    self.u8()?;
                }
            }
            1..=5 => {
                self.u30()?;
                self.u30()?;
            }
            kind => {
                return Err(swf::error::Error::AbcParseError(
                    swf::error::AbcParseError::InvalidTraitKind { kind },
                ));
            }
        }
        if flags & 0x40 != 0 {
            let count = self.u30()?;
            self.skip_u30s(count)?;
        }
        Ok(())
    }

    fn traits(&mut self) -> Result<(), swf::error::Error> {
        let count = self.u30()?;
        self.check_count(count, 1)?;
        for _ in 0..count {
            self.trait_()?;
        }
        Ok(())
    }

    fn multiname(&mut self) -> Result<(), swf::error::Error> {
        match self.u8()? {
            0x07 | 0x0d | 0x09 | 0x0e => {
                self.u30()?;
                self.u30()?;
            }
            0x0f | 0x10 | 0x1b | 0x1c => {
                self.u30()?;
            }
            0x11 | 0x12 => {}
            0x1d => {
                self.u30()?;
                let params = self.u30()?;
                self.skip_u30s(params)?;
            }
            kind => {
                return Err(swf::error::Error::AbcParseError(
                    swf::error::AbcParseError::InvalidMultiname { kind },
                ));
            }
        }
        Ok(())
    }

    fn pool_section(&mut self, min_each: usize) -> Result<u32, swf::error::Error> {
        let count = self.u30()?.saturating_sub(1);
        self.check_count(count, min_each)?;
        Ok(count)
    }
}

/// Walk one ABC image's counts without allocating (see
/// [`read_abc_checked`]). Mirrors `swf::avm2::read::Reader` section order.
fn check_pool(w: &mut Walker<'_>) -> Result<(), swf::error::Error> {
    // Constant pool (counts include the index-0 slot).
    let ints = w.pool_section(1)?;
    for _ in 0..ints {
        w.u30()?;
    }
    let uints = w.pool_section(1)?;
    for _ in 0..uints {
        w.u30()?;
    }
    let doubles = w.pool_section(8)?;
    w.skip(doubles as usize * 8)?;
    let strings = w.pool_section(1)?;
    for _ in 0..strings {
        let len = w.u30()? as usize;
        w.skip(len)?;
    }
    let namespaces = w.pool_section(2)?;
    for _ in 0..namespaces {
        w.u8()?;
        w.u30()?;
    }
    let nssets = w.pool_section(1)?;
    for _ in 0..nssets {
        let n = w.u30()?;
        w.skip_u30s(n)?;
    }
    let multinames = w.pool_section(1)?;
    for _ in 0..multinames {
        w.multiname()?;
    }
    Ok(())
}

pub fn check_abc_counts(data: &[u8]) -> Result<(), swf::error::Error> {
    let mut w = Walker { data, pos: 0 };
    w.u16()?;
    w.u16()?;
    check_pool(&mut w)?;
    check_sections(&mut w)
}

fn check_sections(w: &mut Walker<'_>) -> Result<(), swf::error::Error> {
    // Methods.
    let methods = w.u30()?;
    w.check_count(methods, 1)?;
    for _ in 0..methods {
        let num_params = w.u30()?;
        w.skip_u30s(num_params)?;
        w.u30()?;
        w.u30()?;
        let flags = w.u8()?;
        if flags & 0x08 != 0 {
            let optional = w.u30()?;
            w.check_count(optional, 2)?;
            for _ in 0..optional {
                w.u30()?;
                w.u8()?;
            }
        }
        if flags & 0x80 != 0 {
            w.skip_u30s(num_params)?;
        }
    }
    // Metadata.
    let metadata = w.u30()?;
    w.check_count(metadata, 1)?;
    for _ in 0..metadata {
        w.u30()?;
        let items = w.u30()?;
        w.check_count(items, 2)?;
        w.skip_u30s(items * 2)?;
    }
    // Instances, then classes (one per instance).
    let instances = w.u30()?;
    w.check_count(instances, 1)?;
    for _ in 0..instances {
        w.u30()?;
        w.u30()?;
        let flags = w.u8()?;
        if flags & 0x08 != 0 {
            w.u30()?;
        }
        let interfaces = w.u30()?;
        w.skip_u30s(interfaces)?;
        w.u30()?;
        w.traits()?;
    }
    for _ in 0..instances {
        w.u30()?;
        w.traits()?;
    }
    // Scripts.
    let scripts = w.u30()?;
    w.check_count(scripts, 1)?;
    for _ in 0..scripts {
        w.u30()?;
        w.traits()?;
    }
    // Method bodies.
    let bodies = w.u30()?;
    w.check_count(bodies, 1)?;
    for _ in 0..bodies {
        for _ in 0..5 {
            w.u30()?;
        }
        let code_len = w.u30()? as usize;
        w.skip(code_len)?;
        let exceptions = w.u30()?;
        w.check_count(exceptions, 5)?;
        for _ in 0..exceptions {
            for _ in 0..5 {
                w.u30()?;
            }
        }
        w.traits()?;
    }
    Ok(())
}
