//! Public structured ABC model: fully decoded constant pool,
//! methods, metadata, instances/classes, scripts, and method
//! bodies with wire indices unmapped (the file's own indices).
//!
//! [`decode_abc`] parses with the same section decode the merge
//! engine uses internally; [`encode_abc`] writes a model back in
//! canonical form (minimal U30s via the pool encoder). For
//! canonically encoded inputs (all mxmlc/asc output) decode→encode
//! is byte-identical.
//!
//! Round-trip notes (what does not survive):
//! - Non-canonical U30 encodings are canonicalized on encode.
//! - Dummy-only pools (count 1, no entries) for ints/uints/doubles/
//!   ns-sets re-encode as count 0 (pool encoder behaviour).
//! - Minor-15 exceptions have no variable-name field on the wire;
//!   the model stores 0 and encode writes 4 fields.
//! - Trait metadata: an empty metadata list under a set metadata
//!   flag decodes to `None`; encode writes the count-0 form.
//! - Conversions to/from `swf::avm2::types::AbcFile` (see `swf`
//!   submodule) additionally cannot represent the decimal pool.

mod encode;
mod swf;
mod swf_abc;

pub use encode::encode_abc;

use crate::constant_pool::ConstantPool;
use crate::merge::model::{self, Decoded};

/// Structured decode/encode (or swf-conversion) failure.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    /// Input bytes are not a well-formed ABC file.
    #[error("{0}")]
    Decode(String),
    /// Model cannot be encoded (inconsistent sections).
    #[error("{0}")]
    Encode(String),
    /// Model cannot be represented in the target type.
    #[error("{0}")]
    Conversion(String),
}

/// One method signature. `optional` holds `(value_index, kind)`
/// pairs for the trailing parameters; `param_names` is populated
/// only when `flags & 0x80` (HAS_PARAM_NAMES).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Method {
    pub return_type: u32,
    pub params: Vec<u32>,
    pub name: u32,
    pub flags: u8,
    pub optional: Vec<(u32, u8)>,
    pub param_names: Vec<u32>,
}

/// One metadata entry: name plus parallel key/value string indices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Metadata {
    pub name: u32,
    pub keys: Vec<u32>,
    pub values: Vec<u32>,
}

/// One trait record. `kind` is the raw trait kind byte: low nibble
/// is the tag (0 slot, 1 method, 2 getter, 3 setter, 4 class,
/// 5 function, 6 const), bits 0x10/0x20/0x40 are final/override/
/// has-metadata. Slot/const traits use `slot_or_disp` as slot id,
/// `type_or_target` as type name, and `value`/`value_kind` as the
/// default (kind byte present on the wire only when `value != 0`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trait {
    pub name: u32,
    pub kind: u8,
    pub slot_or_disp: u32,
    pub type_or_target: u32,
    pub value: u32,
    pub value_kind: u8,
    pub metadata: Option<Vec<u32>>,
}

impl Trait {
    /// Trait tag (low nibble of `kind`).
    #[must_use]
    pub const fn tag(&self) -> u8 {
        self.kind & 0x0f
    }
    /// Final bit (0x10).
    #[must_use]
    pub const fn is_final(&self) -> bool {
        self.kind & 0x10 != 0
    }
    /// Override bit (0x20).
    #[must_use]
    pub const fn is_override(&self) -> bool {
        self.kind & 0x20 != 0
    }
    /// Method-info index for method/getter/setter
    /// (tags 1-3) and function (tag 5) traits: the
    /// second wire field, stored in
    /// `type_or_target` (Java
    /// `TraitMethodGetterSetter.method_info` /
    /// `TraitFunction.method_info`,
    /// `ABCInputStream.java:596-597,608-609`).
    /// `slot_or_disp` instead carries the trait's
    /// `disp_id` (methods) or `slot_id` (function),
    /// which is never a method index.
    #[must_use]
    pub const fn method_info(&self) -> u32 {
        self.type_or_target
    }
    /// Has-metadata bit (0x40).
    #[must_use]
    pub const fn has_metadata(&self) -> bool {
        self.kind & 0x40 != 0
    }
}

/// One instance (class interface) record. `flags` bit 0x08 is the
/// protected-namespace-present bit (mirrored by `has_protected_ns`
/// as decoded).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instance {
    pub name: u32,
    pub super_name: u32,
    pub flags: u8,
    pub protected_ns: u32,
    pub has_protected_ns: bool,
    pub interfaces: Vec<u32>,
    pub init_method: u32,
    pub traits: Vec<Trait>,
}

/// One class (static side) record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Class {
    pub init_method: u32,
    pub traits: Vec<Trait>,
}

/// One script record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Script {
    pub init_method: u32,
    pub traits: Vec<Trait>,
}

/// One exception handler record (wire field order).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exception {
    pub from_offset: u32,
    pub to_offset: u32,
    pub target_offset: u32,
    pub type_name: u32,
    pub variable_name: u32,
}

/// One method body; `code` is the raw bytecode buffer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MethodBody {
    pub method: u32,
    pub max_stack: u32,
    pub max_locals: u32,
    pub init_scope_depth: u32,
    pub max_scope_depth: u32,
    pub code: Vec<u8>,
    pub exceptions: Vec<Exception>,
    pub traits: Vec<Trait>,
}

/// A fully decoded ABC file (wire indices preserved).
#[derive(Clone, Debug, PartialEq)]
pub struct Abc {
    pub minor: u16,
    pub major: u16,
    pub pool: ConstantPool,
    pub methods: Vec<Method>,
    pub metadata: Vec<Metadata>,
    pub instances: Vec<Instance>,
    pub classes: Vec<Class>,
    pub scripts: Vec<Script>,
    pub bodies: Vec<MethodBody>,
}

/// Decode one ABC file from bytes. Trailing bytes, truncated
/// sections, and bad trait tags are errors, never panics.
pub fn decode_abc(bytes: &[u8]) -> Result<Abc, Error> {
    let decoded = model::decode_one(bytes).map_err(|e| Error::Decode(e.to_string()))?;
    Ok(from_decoded(decoded))
}

fn from_decoded(d: Decoded) -> Abc {
    Abc {
        minor: d.minor,
        major: d.major,
        pool: d.pool,
        methods: d.methods.into_iter().map(from_method).collect(),
        metadata: d
            .metadata
            .into_iter()
            .map(|m| Metadata {
                name: m.name,
                keys: m.keys,
                values: m.values,
            })
            .collect(),
        instances: d.instances.into_iter().map(from_instance).collect(),
        classes: d
            .classes
            .into_iter()
            .map(|c| Class {
                init_method: c.cinit,
                traits: c.traits.into_iter().map(from_trait).collect(),
            })
            .collect(),
        scripts: d
            .scripts
            .into_iter()
            .map(|s| Script {
                init_method: s.init,
                traits: s.traits.into_iter().map(from_trait).collect(),
            })
            .collect(),
        bodies: d.bodies.into_iter().map(from_body).collect(),
    }
}

fn from_method(m: model::Method) -> Method {
    Method {
        return_type: m.return_type,
        params: m.params,
        name: m.name,
        flags: m.flags,
        optional: m.optional,
        param_names: m.param_names,
    }
}

fn from_trait(t: model::TraitRec) -> Trait {
    Trait {
        name: t.name,
        kind: t.kind,
        slot_or_disp: t.slot_or_disp,
        type_or_target: t.type_or_target,
        value: t.value,
        value_kind: t.value_kind,
        metadata: t.metadata,
    }
}

fn from_instance(i: model::Instance) -> Instance {
    Instance {
        name: i.name,
        super_name: i.super_name,
        flags: i.flags,
        protected_ns: i.protected_ns,
        has_protected_ns: i.has_protected_ns,
        interfaces: i.interfaces,
        init_method: i.iinit,
        traits: i.traits.into_iter().map(from_trait).collect(),
    }
}

fn from_body(b: model::Body) -> MethodBody {
    MethodBody {
        method: b.method,
        max_stack: b.max_stack,
        max_locals: b.max_regs,
        init_scope_depth: b.scope_depth,
        max_scope_depth: b.max_scope,
        code: b.code,
        exceptions: b
            .exceptions
            .into_iter()
            .map(|e| Exception {
                from_offset: e.start,
                to_offset: e.end,
                target_offset: e.target,
                type_name: e.type_name,
                variable_name: e.name,
            })
            .collect(),
        traits: b.traits.into_iter().map(from_trait).collect(),
    }
}
