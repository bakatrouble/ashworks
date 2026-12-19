//! The unified decoded ABC model (FLEX-274 item 1 / FLEX-296).
//!
//! One decoder ([`decode`]) and one encoder ([`encode`]) own the whole
//! ABC layout: header, constant pool, methods, metadata,
//! instances/classes, scripts and method bodies. Pool/table references
//! in the section records use typed index newtypes ([`StringIdx`],
//! [`NsIdx`], [`NsSetIdx`], [`MultinameIdx`], [`MethodIdx`],
//! [`ClassIdx`], [`MetadataIdx`]) so indices from different axes are
//! not interchangeable. The constant pool itself keeps its wire
//! storage (`u32` fields inside [`crate::constant_pool::ConstantPool`]
//! and `Multiname`); the model wraps those at its boundaries.
//!
//! Round trips are semantic, not byte-exact: decoding, re-encoding
//! (canonical minimal `u30`s, pool order preserved) and decoding
//! again yields an equal model. Non-canonical input encodings are
//! canonicalized; dummy-only numeric/ns-set pools re-encode as count
//! `0`; minor-15 exceptions have no variable-name field on the wire
//! (stored as index 0); an empty trait-metadata list under a set
//! flag decodes to `None`.

mod decode;
mod encode;
mod index;

pub use index::{
    ClassIdx, DecimalIdx, DoubleIdx, IntIdx, MetadataIdx, MethodIdx, MultinameIdx, NsIdx, NsSetIdx,
    StringIdx, UintIdx,
};

pub use decode::{decode, decode_with_spans};
pub use encode::encode;

use crate::constant_pool::ConstantPool;

/// `ActionBlockEmitter.MINOR` / major: what Flex emits (`minor` is 17
/// only for the `-es4_numerics` decimal path, absent from real SWFs).
pub const MINOR_DEFAULT: u16 = 16;
pub const MAJOR_DEFAULT: u16 = 46;

/// Decode/encode failure for the unified model.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    /// Input bytes are not a well-formed ABC file.
    #[error("{0}")]
    Decode(String),
    /// Model cannot be encoded (inconsistent sections).
    #[error("{0}")]
    Encode(String),
}

impl From<crate::reader::Error> for Error {
    fn from(e: crate::reader::Error) -> Self {
        Self::Decode(e.to_string())
    }
}

/// Section census of a decoded file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SectionCounts {
    pub methods: usize,
    pub metadata: usize,
    pub classes: usize,
    pub scripts: usize,
    pub bodies: usize,
}

/// Byte ranges of one decoded payload (absolute offsets, for tools
/// that report positions rather than structure, e.g. `swf-inspect`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Spans {
    /// `(name, start, end)` per section; `start` is just past the
    /// section count field. The pool section is named `pool`.
    pub sections: Vec<(String, usize, usize)>,
    /// Per-body `(record offset, total encoded length, code offset,
    /// code length)` in body-table order.
    pub bodies: Vec<BodySpan>,
}

/// Byte range of one method-body record.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BodySpan {
    pub offset: usize,
    pub total_len: usize,
    pub code_offset: usize,
    pub code_len: usize,
}

/// Default-value pool reference of a method optional / slot / const:
/// a raw pool index whose pool axis is selected by `kind`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ValueRef {
    pub index: u32,
    pub kind: u8,
}

impl ValueRef {
    #[must_use]
    pub const fn new(index: u32, kind: u8) -> Self {
        Self { index, kind }
    }
}

/// One method signature. `optional` holds pool-value defaults for the
/// trailing parameters; `param_names` is populated only when
/// `flags & 0x80` (HAS_PARAM_NAMES) was set on the wire.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Method {
    pub return_type: MultinameIdx,
    pub params: Vec<MultinameIdx>,
    pub name: StringIdx,
    pub flags: u8,
    pub optional: Vec<ValueRef>,
    pub param_names: Vec<StringIdx>,
}

/// One metadata entry: name plus parallel key/value string indices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Metadata {
    pub name: StringIdx,
    pub keys: Vec<StringIdx>,
    pub values: Vec<StringIdx>,
}

/// Trait tag (low nibble of the trait kind byte).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TraitTag {
    Slot,
    Method,
    Getter,
    Setter,
    Class,
    Function,
    Const,
}

impl TraitTag {
    #[must_use]
    pub const fn from_wire(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Slot),
            1 => Some(Self::Method),
            2 => Some(Self::Getter),
            3 => Some(Self::Setter),
            4 => Some(Self::Class),
            5 => Some(Self::Function),
            6 => Some(Self::Const),
            _ => None,
        }
    }

    #[must_use]
    pub const fn wire(self) -> u8 {
        match self {
            Self::Slot => 0,
            Self::Method => 1,
            Self::Getter => 2,
            Self::Setter => 3,
            Self::Class => 4,
            Self::Function => 5,
            Self::Const => 6,
        }
    }
}

/// One trait record. `slot_or_disp` is the slot id (slot/const/
/// class/function) or disp id (method/getter/setter). `target` is
/// the tag-dependent second field: a multiname index for
/// slot/const, a method-table index for method/getter/setter/
/// function, a class-table index for class — read it through
/// [`Trait::type_name`], [`Trait::method_idx`] or
/// [`Trait::class_idx`] so the axis is checked at the use site.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trait {
    pub name: MultinameIdx,
    pub kind: u8,
    pub slot_or_disp: u32,
    pub target: u32,
    pub value: ValueRef,
    pub metadata: Option<Vec<MetadataIdx>>,
}

impl Trait {
    #[must_use]
    pub const fn tag(&self) -> Option<TraitTag> {
        TraitTag::from_wire(self.kind & 0x0f)
    }

    /// Raw tag nibble (`kind & 0x0f`), for callers matching the
    /// wire form directly.
    #[must_use]
    pub const fn wire_tag(&self) -> u8 {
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

    /// Has-metadata bit (0x40).
    #[must_use]
    pub const fn has_metadata(&self) -> bool {
        self.kind & 0x40 != 0
    }

    /// Declared type multiname (slot/const traits only).
    #[must_use]
    pub const fn type_name(&self) -> Option<MultinameIdx> {
        match self.tag() {
            Some(TraitTag::Slot | TraitTag::Const) => Some(MultinameIdx(self.target)),
            _ => None,
        }
    }

    /// Method-table index (method/getter/setter/function traits).
    #[must_use]
    pub const fn method_idx(&self) -> Option<MethodIdx> {
        match self.tag() {
            Some(TraitTag::Method | TraitTag::Getter | TraitTag::Setter | TraitTag::Function) => {
                Some(MethodIdx(self.target))
            }
            _ => None,
        }
    }

    /// Class-table index (class traits only).
    #[must_use]
    pub const fn class_idx(&self) -> Option<ClassIdx> {
        match self.tag() {
            Some(TraitTag::Class) => Some(ClassIdx(self.target)),
            _ => None,
        }
    }

    /// Default value (slot/const traits; kind byte present on the
    /// wire only when `value.index != 0`).
    #[must_use]
    pub const fn default_value(&self) -> ValueRef {
        self.value
    }
}

/// One instance (class interface) record. `flags` bit 0x08 is the
/// protected-namespace-present bit (mirrored by `has_protected_ns`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instance {
    pub name: MultinameIdx,
    pub super_name: MultinameIdx,
    pub flags: u8,
    pub protected_ns: NsIdx,
    pub has_protected_ns: bool,
    pub interfaces: Vec<MultinameIdx>,
    pub init_method: MethodIdx,
    pub traits: Vec<Trait>,
}

impl Instance {
    /// `is_sealed` flag (0x01) cleared = dynamic class.
    #[must_use]
    pub const fn is_sealed(&self) -> bool {
        self.flags & 0x01 != 0
    }

    /// `is_interface` flag (0x04, `CLASS_FLAG_interface`).
    #[must_use]
    pub const fn is_interface(&self) -> bool {
        self.flags & 0x04 != 0
    }

    /// `is_final` flag (0x02, `CLASS_FLAG_final`).
    #[must_use]
    pub const fn is_final(&self) -> bool {
        self.flags & 0x02 != 0
    }
}

/// One class (static side) record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Class {
    pub init_method: MethodIdx,
    pub traits: Vec<Trait>,
}

/// One script record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Script {
    pub init_method: MethodIdx,
    pub traits: Vec<Trait>,
}

/// One exception handler record (wire field order).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exception {
    pub from_offset: u32,
    pub to_offset: u32,
    pub target_offset: u32,
    pub type_name: MultinameIdx,
    pub variable_name: MultinameIdx,
}

/// One method body; `code` is the raw bytecode buffer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MethodBody {
    pub method: MethodIdx,
    pub max_stack: u32,
    pub max_locals: u32,
    pub init_scope_depth: u32,
    pub max_scope_depth: u32,
    pub code: Vec<u8>,
    pub exceptions: Vec<Exception>,
    pub traits: Vec<Trait>,
}

/// A fully decoded ABC file: header, owned pool, and every section
/// decoded (wire indices preserved, typed by axis).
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

impl Abc {
    /// Decode one ABC file (see [`decode`]).
    ///
    /// # Errors
    /// Any malformed input.
    pub fn decode(bytes: &[u8]) -> Result<Self, Error> {
        decode(bytes)
    }

    /// Encode this model to canonical ABC bytes (see [`encode`]).
    ///
    /// # Errors
    /// Inconsistent hand-built models.
    pub fn encode(&self) -> Result<Vec<u8>, Error> {
        encode(self)
    }

    /// Section census.
    #[must_use]
    pub fn counts(&self) -> SectionCounts {
        SectionCounts {
            methods: self.methods.len(),
            metadata: self.metadata.len(),
            classes: self.instances.len(),
            scripts: self.scripts.len(),
            bodies: self.bodies.len(),
        }
    }

    /// Cheap counts-only skim of one payload (header + pool + section
    /// counts, no body bytes retained): the counts a caller needs
    /// before deciding whether to fully decode. Delegates to the one
    /// decoder and projects the census.
    ///
    /// # Errors
    /// Same decode failures as [`decode`].
    pub fn skim_counts(bytes: &[u8]) -> Result<SectionCounts, Error> {
        Ok(decode(bytes)?.counts())
    }

    /// Semantic round trip: decode, encode, decode again, and
    /// require the two models to be equal (byte equality is not
    /// required — see the module docs).
    ///
    /// # Errors
    /// Decode/encode failures, or a model mismatch after re-decode.
    pub fn round_trip(bytes: &[u8]) -> Result<Self, Error> {
        let first = decode(bytes)?;
        let encoded = encode(&first)?;
        let second = decode(&encoded)?;
        if second != first {
            return Err(Error::Decode(
                "model mismatch after decode->encode->decode".to_string(),
            ));
        }
        Ok(second)
    }
}
