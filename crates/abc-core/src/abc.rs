//! `AbcFile` port (`macromedia.abc.Decoder` section walk + `Scanner`).
//!
//! Decode strategy for the spike: the constant pool is decoded to values
//! (`crate::constant_pool`); every section after it (methods, metadata,
//! classes, scripts, bodies) is *boundary-walked* — the walker consumes
//! exactly the bytes of each section using the `Scanner.scan*` field rules
//! (including the `minor == 15` 4-vs-5-field exception rule) and keeps the
//! raw bytes. Re-encode = header + canonical pool + raw tail, so a
//! round-trip is byte-exact whenever the pool re-encodes canonically
//! (true for all mxmlc output: minimal `u30`s, raw string bytes).
//!
//! This validates the full file layout without decoding every trait/body
//! field — that full decode is later-phase work (needs the opcode table).

use crate::constant_pool::{ConstantPool, MINOR_WITH_DECIMAL};
use crate::reader::{Error, Reader, Writer};

/// `ActionBlockEmitter.MINOR` / major: what Flex emits (`minor` is 17 only
/// for the `-es4_numerics` decimal path, absent from real SWFs).
pub const MINOR_DEFAULT: u16 = 16;
pub const MAJOR_DEFAULT: u16 = 46;

// MethodInfo flags (`ActionBlockConstants`).
const METHOD_HAS_OPTIONAL: u8 = 0x08;
const METHOD_HAS_PARAM_NAMES: u8 = 0x80;
// InstanceInfo flags.
const CLASS_FLAG_PROTECTED: u8 = 0x08;
// Trait tags + metadata flag.
const TRAIT_FLAG_METADATA: u8 = 0x04;

/// Section census, for spike reports.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SectionCounts {
    pub methods: usize,
    pub metadata: usize,
    pub classes: usize,
    pub scripts: usize,
    pub bodies: usize,
}

/// Decoded ABC file: header + pool + raw section tail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AbcFile {
    pub minor: u16,
    pub major: u16,
    pub pool: ConstantPool,
    /// Everything after the constant pool, byte-preserved.
    pub tail: Vec<u8>,
    /// Section boundaries as `(name, start, end)` offsets into `tail`.
    pub sections: Vec<(String, usize, usize)>,
    pub counts: SectionCounts,
}

impl AbcFile {
    /// Decode one whole ABC image (e.g. a `DoAbc2.data` payload).
    pub fn decode(buf: &[u8]) -> Result<Self, Error> {
        let mut r = Reader::new(buf);
        let minor = r.read_u16()?;
        let major = r.read_u16()?;
        let pool = ConstantPool::decode(&mut r, minor >= MINOR_WITH_DECIMAL)?;

        let tail_start = r.pos();
        let mut sections = Vec::new();

        let methods =
            walk_counted(&mut r, tail_start, &mut sections, "methods", walk_methods)? as usize;
        let metadata =
            walk_counted(&mut r, tail_start, &mut sections, "metadata", walk_metadata)? as usize;
        let mut counts = SectionCounts {
            methods,
            metadata,
            ..Default::default()
        };
        let class_count = r.read_u30()?;
        counts.classes = class_count as usize;
        let mark = r.pos();
        for _ in 0..class_count {
            walk_instance(&mut r, minor)?;
        }
        sections.push((
            "instances".to_owned(),
            mark - tail_start,
            r.pos() - tail_start,
        ));
        let mark = r.pos();
        for _ in 0..class_count {
            walk_class(&mut r)?;
        }
        sections.push((
            "classes".to_owned(),
            mark - tail_start,
            r.pos() - tail_start,
        ));
        counts.scripts =
            walk_counted(&mut r, tail_start, &mut sections, "scripts", walk_script)? as usize;
        counts.bodies = walk_counted(&mut r, tail_start, &mut sections, "bodies", |r| {
            walk_body(r, minor)
        })? as usize;

        let tail = buf[tail_start..r.pos()].to_vec();
        if r.remaining() != 0 {
            return Err(Error::InvalidData(format!(
                "trailing {} bytes after method bodies",
                r.remaining()
            )));
        }
        Ok(Self {
            minor,
            major,
            pool,
            tail,
            sections,
            counts,
        })
    }

    /// Re-encode: header + canonical pool + raw tail.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::with_capacity(4 + self.tail.len() + 1024);
        w.write_u16(self.minor);
        w.write_u16(self.major);
        self.pool.encode(&mut w);
        // The pool re-encode must land exactly where the tail starts;
        // otherwise the file was produced by a non-canonical encoder.
        w.write_bytes(&self.tail);
        w.into_inner()
    }

    /// Byte-exact decode→encode→decode check: re-encode, re-decode, and
    /// require equal pools plus identical bytes.
    pub fn round_trip(buf: &[u8]) -> Result<Self, Error> {
        let first = Self::decode(buf)?;
        let bytes = first.encode();
        if bytes != buf {
            return Err(Error::InvalidData(format!(
                "re-encode differs: {} vs {} bytes",
                bytes.len(),
                buf.len()
            )));
        }
        let second = Self::decode(&bytes)?;
        if second.pool != first.pool {
            return Err(Error::InvalidData("pool mismatch after re-decode".into()));
        }
        Ok(second)
    }
}

fn walk_counted(
    r: &mut Reader<'_>,
    tail_start: usize,
    sections: &mut Vec<(String, usize, usize)>,
    name: &str,
    mut walk: impl FnMut(&mut Reader<'_>) -> Result<(), Error>,
) -> Result<u32, Error> {
    let count = r.read_u30()?;
    let start = r.pos();
    for _ in 0..count {
        walk(r)?;
    }
    sections.push((name.to_owned(), start - tail_start, r.pos() - tail_start));
    Ok(count)
}

fn walk_methods(r: &mut Reader<'_>) -> Result<(), Error> {
    let param_count = r.read_u30()?;
    r.read_u30()?; // return type
    r.skip_entries(param_count)?;
    r.read_u30()?; // name index
    let flags = r.read_u8()?;
    if flags & METHOD_HAS_OPTIONAL != 0 {
        let optional_count = r.read_u30()?;
        for _ in 0..optional_count {
            r.read_u30()?; // value index
            r.read_u8()?; // value kind
        }
    }
    if flags & METHOD_HAS_PARAM_NAMES != 0 {
        r.skip_entries(param_count)?;
    }
    Ok(())
}

fn walk_metadata(r: &mut Reader<'_>) -> Result<(), Error> {
    r.read_u30()?; // name index
    let value_count = r.read_u30()?;
    r.skip_entries(value_count * 2)?;
    Ok(())
}

fn walk_traits(r: &mut Reader<'_>) -> Result<(), Error> {
    let count = r.read_u30()?;
    for _ in 0..count {
        r.read_u30()?; // name index
        let kind = r.read_u8()?;
        match kind & 0x0f {
            0x00 | 0x06 => {
                // slot/const: slot id, type index, value index + value kind.
                r.skip_entries(2)?;
                if r.read_u30()? != 0 {
                    r.read_u8()?;
                }
            }
            0x01..=0x05 => {
                r.skip_entries(2)?;
            }
            tag => {
                return Err(Error::InvalidData(format!("bad trait tag {tag}")));
            }
        }
        if (kind >> 4) & TRAIT_FLAG_METADATA != 0 {
            let n = r.read_u30()?;
            r.skip_entries(n)?;
        }
    }
    Ok(())
}

fn walk_instance(r: &mut Reader<'_>, minor: u16) -> Result<(), Error> {
    let _ = minor;
    r.skip_entries(2)?; // name + super indices
    let flags = r.read_u8()?;
    if flags & CLASS_FLAG_PROTECTED != 0 {
        r.read_u30()?; // protected namespace
    }
    let interfaces = r.read_u30()?;
    r.skip_entries(interfaces)?;
    r.read_u30()?; // iinit index
    walk_traits(r)?;
    Ok(())
}

fn walk_class(r: &mut Reader<'_>) -> Result<(), Error> {
    r.read_u30()?; // cinit index
    walk_traits(r)?;
    Ok(())
}

fn walk_script(r: &mut Reader<'_>) -> Result<(), Error> {
    r.read_u30()?; // init index
    walk_traits(r)?;
    Ok(())
}

fn walk_body(r: &mut Reader<'_>, minor: u16) -> Result<(), Error> {
    r.skip_entries(5)?; // method, max_stack, max_regs, scope_depth, max_scope
    let code_len = r.read_u30()? as usize;
    r.skip(code_len)?; // bytecode stays opaque in the spike
    let ex_count = r.read_u30()?;
    // `Decoder.decodeExceptions`: minor == 15 has no variable-name field.
    let fields = if minor == 15 { 4 } else { 5 };
    r.skip_entries(ex_count * fields)?;
    walk_traits(r)?; // activation traits
    Ok(())
}
