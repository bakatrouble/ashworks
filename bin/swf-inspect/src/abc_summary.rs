//! ABC summary: header, constant-pool census, method table and method
//! bodies with byte ranges, walked over the public `abc` reader/pool.
//!
//! `abc::AbcFile` (public) keeps only counts/sections and a raw tail;
//! its fully-decoded method/body model is `pub(crate)` in `abc::merge`,
//! so the per-method boundaries this tool needs are re-walked here with
//! `abc::Reader` + `abc::ConstantPool::decode` — same field rules as
//! `AbcFile::decode` (including the `minor == 15` exception arity).

#![allow(
    clippy::cast_possible_truncation,
    reason = "u30 values are bounded by the AVM2 encoding; counts that index a Vec go through usize::try_from at the call site"
)]

use abc::{ConstantPool, MINOR_WITH_DECIMAL, Reader};

const METHOD_HAS_OPTIONAL: u8 = 0x08;
const METHOD_HAS_PARAM_NAMES: u8 = 0x80;
const CLASS_FLAG_PROTECTED: u8 = 0x08;
const TRAIT_FLAG_METADATA: u8 = 0x04;

/// Constant-pool entry counts (index-0 dummy excluded).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PoolCounts {
    /// Integer constants.
    pub ints: usize,
    /// Unsigned integer constants.
    pub uints: usize,
    /// Double constants.
    pub doubles: usize,
    /// Decimal constants (present only when `minor >= 17`).
    pub decimals: usize,
    /// String constants.
    pub strings: usize,
    /// Namespace constants.
    pub namespaces: usize,
    /// Namespace-set constants.
    pub ns_sets: usize,
    /// Multiname constants.
    pub multinames: usize,
}

impl PoolCounts {
    fn from_pool(pool: &ConstantPool) -> Self {
        let entries = |n: usize| n.saturating_sub(1);
        Self {
            ints: entries(pool.ints.len()),
            uints: entries(pool.uints.len()),
            doubles: entries(pool.doubles.len()),
            decimals: pool.decimals.as_ref().map_or(0, |d| entries(d.len())),
            strings: entries(pool.strings.len()),
            namespaces: entries(pool.namespaces.len()),
            ns_sets: entries(pool.ns_sets.len()),
            multinames: entries(pool.multinames.len()),
        }
    }
}

/// One `MethodInfo` row (name resolved through the string pool).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AbcMethod {
    /// Zero-based method index (ABC method table order).
    pub index: usize,
    /// String-pool index of the method name (0 = unnamed).
    pub name_index: u32,
    /// Resolved name, when the index is in range and non-empty.
    pub name: Option<String>,
    /// Declared parameter count.
    pub param_count: u32,
    /// Raw `MethodInfo` flags byte.
    pub flags: u8,
}

/// One method body with its byte range in the ABC payload.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AbcBody {
    /// Zero-based body index (ABC body table order).
    pub index: usize,
    /// Method table index this body implements.
    pub method_index: u32,
    /// Resolved method name, when resolvable.
    pub method_name: Option<String>,
    /// Byte length of the bytecode (`code` field).
    pub code_len: usize,
    /// Offset of the first bytecode byte in the ABC payload.
    pub code_offset: usize,
    /// Offset of the body record (method index field) in the payload.
    pub offset: usize,
    /// Total encoded body record length (header + code + exceptions + traits).
    pub total_len: usize,
    /// Declared `max_stack`.
    pub max_stack: u32,
    /// Declared `max_regs` (local count).
    pub max_regs: u32,
}

impl AbcBody {
    /// Stable key: `abc<unit>:body<body>:method<idx>[:<name>]`.
    ///
    /// The unit is the ordinal of the `DoABC`/`DoAbc2` tag among ABC tags
    /// in its SWF, so the key is stable across dumps of either side of a
    /// diff as long as the ABC tag order is unchanged.
    #[must_use]
    pub fn key(&self, unit: usize) -> String {
        match &self.method_name {
            Some(name) if !name.is_empty() => {
                format!(
                    "abc{unit}:body{}:method{}:{name}",
                    self.index, self.method_index
                )
            }
            _ => format!("abc{unit}:body{}:method{}", self.index, self.method_index),
        }
    }

    /// End offset (exclusive) of this body in the ABC payload.
    #[must_use]
    pub const fn end(&self) -> usize {
        self.offset + self.total_len
    }
}

/// One walked ABC section, as absolute `(start, end)` ABC offsets
/// (the section count field itself is excluded, like `AbcFile`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionSpan {
    /// Section name: `methods`, `metadata`, `instances`, `classes`,
    /// `scripts`, or `bodies`.
    pub name: String,
    /// First byte after the count field.
    pub start: usize,
    /// One past the last byte.
    pub end: usize,
}

/// Summary of one ABC payload. Parse failures land in `error` (with any
/// fields walked before the failure left at their defaults) so a broken
/// `DoABC` inside a valid SWF never aborts a whole dump.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AbcSummary {
    /// ABC `minor_version`.
    pub minor: u16,
    /// ABC `major_version`.
    pub major: u16,
    /// Payload length in bytes.
    pub len: usize,
    /// Constant-pool census.
    pub pool: PoolCounts,
    /// `MethodInfo` count.
    pub method_count: usize,
    /// `MetadataInfo` count.
    pub metadata_count: usize,
    /// Instance/class count.
    pub class_count: usize,
    /// `ScriptInfo` count.
    pub script_count: usize,
    /// Method body count.
    pub body_count: usize,
    /// Resolved method table.
    pub methods: Vec<AbcMethod>,
    /// Method bodies with byte ranges.
    pub bodies: Vec<AbcBody>,
    /// Section spans in walk order.
    pub sections: Vec<SectionSpan>,
    /// Walk failure, if any (partial summary still returned).
    pub error: Option<String>,
}

type WalkResult<T> = Result<T, String>;

fn err_text(e: &abc::Error) -> String {
    e.to_string()
}

/// Resolve a string-pool index (0 or out of range → `None`).
#[must_use]
pub fn resolve_string(pool: &ConstantPool, index: u32) -> Option<String> {
    let idx = usize::try_from(index).ok()?;
    if idx == 0 {
        return None;
    }
    match pool.get_string(idx) {
        Some(Ok(s)) if !s.is_empty() => Some(s.to_owned()),
        Some(Ok(_)) | None => None,
        Some(Err(_)) => pool
            .strings
            .get(idx)
            .filter(|b| !b.is_empty())
            .map(|b| String::from_utf8_lossy(b).into_owned()),
    }
}

/// Parse one ABC payload into a summary. Never panics; a malformed
/// payload yields a summary whose `error` is `Some(..)`.
#[must_use]
pub fn parse_abc(data: &[u8]) -> AbcSummary {
    let mut summary = AbcSummary {
        len: data.len(),
        ..AbcSummary::default()
    };
    if let Err(msg) = walk_inner(data, &mut summary) {
        summary.error = Some(msg);
    }
    summary
}

fn walk_inner(data: &[u8], summary: &mut AbcSummary) -> WalkResult<()> {
    let mut r = Reader::new(data);
    summary.minor = r.read_u16().map_err(|e| err_text(&e))?;
    summary.major = r.read_u16().map_err(|e| err_text(&e))?;
    let pool = ConstantPool::decode(&mut r, summary.minor >= MINOR_WITH_DECIMAL)
        .map_err(|e| err_text(&e))?;
    summary.pool = PoolCounts::from_pool(&pool);
    walk_methods(&mut r, &pool, summary)?;
    walk_metadata(&mut r, summary)?;
    walk_classes(&mut r, summary)?;
    walk_scripts(&mut r, summary)?;
    walk_bodies(&mut r, summary)?;
    if r.remaining() != 0 {
        summary.error = Some(format!(
            "trailing {} bytes after method bodies",
            r.remaining()
        ));
    }
    Ok(())
}

fn push_section(summary: &mut AbcSummary, name: &str, start: usize, end: usize) {
    summary.sections.push(SectionSpan {
        name: name.to_owned(),
        start,
        end,
    });
}

fn walk_methods(r: &mut Reader<'_>, pool: &ConstantPool, s: &mut AbcSummary) -> WalkResult<()> {
    let count = r.read_u30().map_err(|e| err_text(&e))?;
    s.method_count = usize::try_from(count).unwrap_or(usize::MAX);
    let start = r.pos();
    for i in 0..count {
        let param_count = r.read_u30().map_err(|e| err_text(&e))?;
        r.read_u30().map_err(|e| err_text(&e))?; // return type
        r.skip_entries(param_count).map_err(|e| err_text(&e))?;
        let name_index = r.read_u30().map_err(|e| err_text(&e))?;
        let flags = r.read_u8().map_err(|e| err_text(&e))?;
        if flags & METHOD_HAS_OPTIONAL != 0 {
            let optional = r.read_u30().map_err(|e| err_text(&e))?;
            for _ in 0..optional {
                r.read_u30().map_err(|e| err_text(&e))?;
                r.read_u8().map_err(|e| err_text(&e))?;
            }
        }
        if flags & METHOD_HAS_PARAM_NAMES != 0 {
            r.skip_entries(param_count).map_err(|e| err_text(&e))?;
        }
        s.methods.push(AbcMethod {
            index: usize::try_from(i).unwrap_or(usize::MAX),
            name_index,
            name: resolve_string(pool, name_index),
            param_count,
            flags,
        });
    }
    push_section(s, "methods", start, r.pos());
    Ok(())
}

fn walk_metadata(r: &mut Reader<'_>, s: &mut AbcSummary) -> WalkResult<()> {
    let count = r.read_u30().map_err(|e| err_text(&e))?;
    s.metadata_count = usize::try_from(count).unwrap_or(usize::MAX);
    let start = r.pos();
    for _ in 0..count {
        r.read_u30().map_err(|e| err_text(&e))?; // name
        let values = r.read_u30().map_err(|e| err_text(&e))?;
        let entries = values
            .checked_mul(2)
            .ok_or_else(|| "metadata value count overflow".to_owned())?;
        r.skip_entries(entries).map_err(|e| err_text(&e))?;
    }
    push_section(s, "metadata", start, r.pos());
    Ok(())
}

fn skip_traits(r: &mut Reader<'_>) -> WalkResult<()> {
    let count = r.read_u30().map_err(|e| err_text(&e))?;
    for _ in 0..count {
        r.read_u30().map_err(|e| err_text(&e))?; // name
        let kind = r.read_u8().map_err(|e| err_text(&e))?;
        match kind & 0x0f {
            0x00 | 0x06 => {
                r.skip_entries(2).map_err(|e| err_text(&e))?;
                if r.read_u30().map_err(|e| err_text(&e))? != 0 {
                    r.read_u8().map_err(|e| err_text(&e))?;
                }
            }
            0x01..=0x05 => r.skip_entries(2).map_err(|e| err_text(&e))?,
            tag => return Err(format!("bad trait tag {tag}")),
        }
        if (kind >> 4) & TRAIT_FLAG_METADATA != 0 {
            let n = r.read_u30().map_err(|e| err_text(&e))?;
            r.skip_entries(n).map_err(|e| err_text(&e))?;
        }
    }
    Ok(())
}

fn walk_classes(r: &mut Reader<'_>, s: &mut AbcSummary) -> WalkResult<()> {
    let count = r.read_u30().map_err(|e| err_text(&e))?;
    s.class_count = usize::try_from(count).unwrap_or(usize::MAX);
    let start = r.pos();
    for _ in 0..count {
        r.skip_entries(2).map_err(|e| err_text(&e))?; // name + super
        let flags = r.read_u8().map_err(|e| err_text(&e))?;
        if flags & CLASS_FLAG_PROTECTED != 0 {
            r.read_u30().map_err(|e| err_text(&e))?;
        }
        let interfaces = r.read_u30().map_err(|e| err_text(&e))?;
        r.skip_entries(interfaces).map_err(|e| err_text(&e))?;
        r.read_u30().map_err(|e| err_text(&e))?; // iinit
        skip_traits(r)?;
    }
    push_section(s, "instances", start, r.pos());
    let start = r.pos();
    for _ in 0..count {
        r.read_u30().map_err(|e| err_text(&e))?; // cinit
        skip_traits(r)?;
    }
    push_section(s, "classes", start, r.pos());
    Ok(())
}

fn walk_scripts(r: &mut Reader<'_>, s: &mut AbcSummary) -> WalkResult<()> {
    let count = r.read_u30().map_err(|e| err_text(&e))?;
    s.script_count = usize::try_from(count).unwrap_or(usize::MAX);
    let start = r.pos();
    for _ in 0..count {
        r.read_u30().map_err(|e| err_text(&e))?; // init
        skip_traits(r)?;
    }
    push_section(s, "scripts", start, r.pos());
    Ok(())
}

fn walk_bodies(r: &mut Reader<'_>, s: &mut AbcSummary) -> WalkResult<()> {
    let count = r.read_u30().map_err(|e| err_text(&e))?;
    s.body_count = usize::try_from(count).unwrap_or(usize::MAX);
    let start = r.pos();
    let exception_fields: u32 = if s.minor == 15 { 4 } else { 5 };
    for i in 0..count {
        let body_start = r.pos();
        let method_index = r.read_u30().map_err(|e| err_text(&e))?;
        let max_stack = r.read_u30().map_err(|e| err_text(&e))?;
        let max_regs = r.read_u30().map_err(|e| err_text(&e))?;
        r.read_u30().map_err(|e| err_text(&e))?; // scope depth
        r.read_u30().map_err(|e| err_text(&e))?; // max scope
        let code_len = r.read_u30().map_err(|e| err_text(&e))?;
        let code_offset = r.pos();
        r.skip(usize::try_from(code_len).unwrap_or(usize::MAX))
            .map_err(|e| err_text(&e))?;
        let exceptions = r.read_u30().map_err(|e| err_text(&e))?;
        let entries = exceptions
            .checked_mul(exception_fields)
            .ok_or_else(|| "exception count overflow".to_owned())?;
        r.skip_entries(entries).map_err(|e| err_text(&e))?;
        skip_traits(r)?;
        let method_name = usize::try_from(method_index)
            .ok()
            .and_then(|idx| s.methods.get(idx))
            .and_then(|m| m.name.clone());
        s.bodies.push(AbcBody {
            index: usize::try_from(i).unwrap_or(usize::MAX),
            method_index,
            method_name,
            code_len: usize::try_from(code_len).unwrap_or(usize::MAX),
            code_offset,
            offset: body_start,
            total_len: r.pos() - body_start,
            max_stack,
            max_regs,
        });
    }
    push_section(s, "bodies", start, r.pos());
    Ok(())
}
