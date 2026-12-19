//! ABC summary: header, constant-pool census, method table and method
//! bodies with byte ranges, from the unified decoded model
//! (`abc::model::decode_with_spans`, FLEX-296) — structure from the
//! model, byte ranges from the decoder's span record.
//!
#![allow(
    clippy::cast_possible_truncation,
    reason = "u30 values are bounded by the AVM2 encoding; counts that index a Vec go through usize::try_from at the call site"
)]

use abc::ConstantPool;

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
/// (the section count field itself is excluded).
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
/// payload yields a summary whose `error` is `Some(..)` (fields are
/// then left at their defaults: the unified decoder is
/// all-or-nothing, unlike the old section walker).
#[must_use]
pub fn parse_abc(data: &[u8]) -> AbcSummary {
    let mut summary = AbcSummary {
        len: data.len(),
        ..AbcSummary::default()
    };
    match abc::model::decode_with_spans(data) {
        Ok((abc, spans)) => fill(&mut summary, &abc, &spans),
        Err(e) => summary.error = Some(e.to_string()),
    }
    summary
}

fn fill(summary: &mut AbcSummary, abc: &abc::model::Abc, spans: &abc::model::Spans) {
    summary.minor = abc.minor;
    summary.major = abc.major;
    summary.pool = PoolCounts::from_pool(&abc.pool);
    summary.method_count = abc.methods.len();
    summary.metadata_count = abc.metadata.len();
    summary.class_count = abc.instances.len();
    summary.script_count = abc.scripts.len();
    summary.body_count = abc.bodies.len();
    summary.methods = abc
        .methods
        .iter()
        .enumerate()
        .map(|(index, m)| AbcMethod {
            index,
            name_index: m.name.raw(),
            name: resolve_string(&abc.pool, m.name.raw()),
            param_count: u32::try_from(m.params.len()).unwrap_or(u32::MAX),
            flags: m.flags,
        })
        .collect();
    summary.bodies = abc
        .bodies
        .iter()
        .zip(&spans.bodies)
        .enumerate()
        .map(|(index, (body, span))| {
            let method_index = body.method.raw();
            AbcBody {
                index,
                method_index,
                method_name: usize::try_from(method_index)
                    .ok()
                    .and_then(|i| summary.methods.get(i))
                    .and_then(|m| m.name.clone()),
                code_len: span.code_len,
                code_offset: span.code_offset,
                offset: span.offset,
                total_len: span.total_len,
                max_stack: body.max_stack,
                max_regs: body.max_locals,
            }
        })
        .collect();
    summary.sections = spans
        .sections
        .iter()
        .filter(|(name, _, _)| name != "pool")
        .map(|(name, start, end)| SectionSpan {
            name: name.clone(),
            start: *start,
            end: *end,
        })
        .collect();
}
