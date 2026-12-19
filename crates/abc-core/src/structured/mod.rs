//! Legacy structured ABC view: fully decoded constant pool,
//! methods, metadata, instances/classes, scripts, and method
//! bodies with wire indices unmapped (the file's own indices).
//!
//! Since FLEX-296 the canonical model is [`crate::model`] (typed
//! index newtypes, one decoder, semantic round trip). These types
//! keep their historical `u32` fields for the `ffdec-lib` consumer
//! and convert to/from the unified model in [`convert`];
//! [`decode_abc`] and [`encode_abc`] delegate to the unified
//! reader/writer, so there is exactly one ABC decoder in the
//! crate. New code should use [`crate::model`] directly.
//!
//! Round-trip notes (what does not survive — see [`crate::model`]):
//! non-canonical `u30`s are canonicalized, dummy-only pools
//! re-encode as count `0`, minor-15 exceptions store variable
//! name `0`, and empty trait-metadata lists decode to `None`.
//! Conversions to/from `swf::avm2::types::AbcFile` (see `swf`
//! submodule) additionally cannot represent the decimal pool.

mod convert;
mod swf;
mod swf_abc;

use crate::constant_pool::ConstantPool;

/// Decode one ABC file through the unified model reader and
/// present it as the legacy structured view.
///
/// # Errors
/// Same decode failures as [`crate::model::decode`].
pub fn decode_abc(bytes: &[u8]) -> Result<Abc, Error> {
    let m = crate::model::decode(bytes).map_err(|e| Error::Decode(e.to_string()))?;
    Ok(convert::to_legacy(m))
}

/// Encode a legacy structured model: converts to the unified
/// model and encodes canonically.
///
/// # Errors
/// Same encode failures as [`crate::model::encode`].
pub fn encode_abc(abc: &Abc) -> Result<Vec<u8>, Error> {
    let m = convert::from_legacy(abc.clone());
    crate::model::encode(&m).map_err(|e| Error::Encode(e.to_string()))
}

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
