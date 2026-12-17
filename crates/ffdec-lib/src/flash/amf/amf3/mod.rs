// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.amf.amf3`
//! (AMF3 value model and streams; see the file map in
//! `docs/workflow/ffdec-lib-port.md`).
//!
//! Java models AMF values as untyped `Object`s discriminated
//! by runtime class; the port uses the [`Amf3Value`] enum.
//! Heap-typed values sit behind `Rc<RefCell<…>>` so object
//! table identity, shared references and the reader's
//! add-before-fill behavior (cyclic graphs included) match
//! Java reference semantics.

pub mod amf3_input_stream;
pub mod amf3_output_stream;
pub mod amf3_value;
pub mod list_map;
pub mod marker;
pub mod no_serializer_exists_exception;
pub mod object_type_serialize_handler;
pub mod traits;
pub mod types;
pub mod unsupported_value_type_exception;
pub mod with_sub_values;

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use types::array_type::ArrayType;
use types::basic_type::BasicType;
use types::byte_array_type::ByteArrayType;
use types::date_type::DateType;
use types::dictionary_type::DictionaryType;
use types::object_type::ObjectType;
use types::vector_double_type::VectorDoubleType;
use types::vector_int_type::VectorIntType;
use types::vector_object_type::VectorObjectType;
use types::vector_uint_type::VectorUIntType;
use types::xml_doc_type::XmlDocType;
use types::xml_type::XmlType;
use with_sub_values::WithSubValues;

/// An AMF3 value (Java runtime `Object` holding one of
/// `Long`/`Double`/`Boolean`/`String` or an
/// `Amf3ValueType` instance).
#[derive(Debug, Clone, PartialEq)]
pub enum Amf3Value {
    /// Java `BasicType` singleton.
    Basic(BasicType),
    /// Java `Boolean`.
    Bool(bool),
    /// Java `Long` (integer marker, vector payloads).
    Int(i64),
    /// Java `Double`.
    Double(f64),
    /// Java `String`.
    Str(String),
    /// Java `XmlDocType`.
    XmlDoc(Rc<RefCell<XmlDocType>>),
    /// Java `DateType`.
    Date(Rc<RefCell<DateType>>),
    /// Java `ArrayType`.
    Array(Rc<RefCell<ArrayType>>),
    /// Java `ObjectType`.
    Object(Rc<RefCell<ObjectType>>),
    /// Java `XmlType`.
    Xml(Rc<RefCell<XmlType>>),
    /// Java `ByteArrayType`.
    ByteArray(Rc<RefCell<ByteArrayType>>),
    /// Java `VectorIntType`.
    VectorInt(Rc<RefCell<VectorIntType>>),
    /// Java `VectorUIntType`.
    VectorUInt(Rc<RefCell<VectorUIntType>>),
    /// Java `VectorDoubleType`.
    VectorDouble(Rc<RefCell<VectorDoubleType>>),
    /// Java `VectorObjectType`.
    VectorObject(Rc<RefCell<VectorObjectType>>),
    /// Java `DictionaryType`.
    Dictionary(Rc<RefCell<DictionaryType>>),
}

impl Amf3Value {
    /// Java `BasicType.UNDEFINED` value.
    #[must_use]
    pub const fn undefined() -> Self {
        Self::Basic(BasicType::Undefined)
    }

    /// Java `BasicType.NULL` value.
    #[must_use]
    pub const fn null() -> Self {
        Self::Basic(BasicType::Null)
    }

    /// Java `BasicType.UNKNOWN` value.
    #[must_use]
    pub const fn unknown() -> Self {
        Self::Basic(BasicType::Unknown)
    }

    /// The `BasicType` singleton, if this is one (Java
    /// `value == BasicType.X` identity checks against the
    /// enum singletons).
    #[must_use]
    pub const fn as_basic(&self) -> Option<BasicType> {
        match self {
            Self::Basic(basic) => Some(*basic),
            _ => None,
        }
    }

    /// Whether this is the given `BasicType` singleton.
    #[must_use]
    pub fn is_basic(&self, basic: BasicType) -> bool {
        self.as_basic() == Some(basic)
    }

    /// Instance identity for heap values (Java reference
    /// equality, as used by the object tables and
    /// `List.indexOf` over default-`equals` types). `None`
    /// for primitives, which Java never tables.
    #[must_use]
    pub fn identity_key(&self) -> Option<usize> {
        match self {
            Self::XmlDoc(value) => Some(Rc::as_ptr(value).cast::<u8>() as usize),
            Self::Date(value) => Some(Rc::as_ptr(value).cast::<u8>() as usize),
            Self::Array(value) => Some(Rc::as_ptr(value).cast::<u8>() as usize),
            Self::Object(value) => Some(Rc::as_ptr(value).cast::<u8>() as usize),
            Self::Xml(value) => Some(Rc::as_ptr(value).cast::<u8>() as usize),
            Self::ByteArray(value) => Some(Rc::as_ptr(value).cast::<u8>() as usize),
            Self::VectorInt(value) => Some(Rc::as_ptr(value).cast::<u8>() as usize),
            Self::VectorUInt(value) => Some(Rc::as_ptr(value).cast::<u8>() as usize),
            Self::VectorDouble(value) => Some(Rc::as_ptr(value).cast::<u8>() as usize),
            Self::VectorObject(value) => Some(Rc::as_ptr(value).cast::<u8>() as usize),
            Self::Dictionary(value) => Some(Rc::as_ptr(value).cast::<u8>() as usize),
            Self::Basic(_) | Self::Bool(_) | Self::Int(_) | Self::Double(_) | Self::Str(_) => None,
        }
    }

    /// Whether both values are the same heap instance (Java
    /// `==` on the reference types).
    #[must_use]
    pub fn same_instance(&self, other: &Self) -> bool {
        match (self.identity_key(), other.identity_key()) {
            (Some(left), Some(right)) => left == right,
            _ => false,
        }
    }

    /// Index of the same instance in an object table (Java
    /// `objectTable.indexOf(val)`).
    #[must_use]
    pub fn instance_index(table: &[Amf3Value], value: &Amf3Value) -> Option<usize> {
        table.iter().position(|entry| entry.same_instance(value))
    }

    /// Sub values dispatch (Java `WithSubValues.getSubValues`
    /// on the heap types; primitives have none).
    #[must_use]
    pub fn get_sub_values(&self) -> Vec<Amf3Value> {
        match self {
            Self::Array(value) => value.borrow().get_sub_values(),
            Self::Object(value) => value.borrow().get_sub_values(),
            Self::Dictionary(value) => value.borrow().get_sub_values(),
            Self::VectorInt(value) => value.borrow().get_sub_values(),
            Self::VectorUInt(value) => value.borrow().get_sub_values(),
            Self::VectorDouble(value) => value.borrow().get_sub_values(),
            Self::VectorObject(value) => value.borrow().get_sub_values(),
            Self::Basic(_)
            | Self::Bool(_)
            | Self::Int(_)
            | Self::Double(_)
            | Self::Str(_)
            | Self::XmlDoc(_)
            | Self::Date(_)
            | Self::Xml(_)
            | Self::ByteArray(_) => Vec::new(),
        }
    }

    /// Whether any sub value exists (Java
    /// `instanceof WithSubValues`).
    #[must_use]
    pub const fn has_sub_values(&self) -> bool {
        matches!(
            self,
            Self::Array(_)
                | Self::Object(_)
                | Self::Dictionary(_)
                | Self::VectorInt(_)
                | Self::VectorUInt(_)
                | Self::VectorDouble(_)
                | Self::VectorObject(_)
        )
    }
}

impl From<BasicType> for Amf3Value {
    fn from(value: BasicType) -> Self {
        Self::Basic(value)
    }
}

impl From<bool> for Amf3Value {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<i64> for Amf3Value {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl From<f64> for Amf3Value {
    fn from(value: f64) -> Self {
        Self::Double(value)
    }
}

impl From<String> for Amf3Value {
    fn from(value: String) -> Self {
        Self::Str(value)
    }
}

impl fmt::Display for Amf3Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Basic(basic) => write!(f, "{basic}"),
            Self::Bool(value) => write!(f, "{value}"),
            Self::Int(value) => write!(f, "{value}"),
            Self::Double(value) => write!(f, "{value}"),
            Self::Str(value) => write!(f, "{value}"),
            Self::XmlDoc(value) => write!(f, "{}", value.borrow()),
            Self::Date(value) => write!(f, "{}", value.borrow()),
            Self::Array(value) => write!(f, "{}", value.borrow()),
            Self::Object(value) => write!(f, "{}", value.borrow()),
            Self::Xml(value) => write!(f, "{}", value.borrow()),
            Self::ByteArray(value) => write!(f, "{}", value.borrow()),
            Self::VectorInt(value) => write!(f, "{}", value.borrow()),
            Self::VectorUInt(value) => write!(f, "{}", value.borrow()),
            Self::VectorDouble(value) => write!(f, "{}", value.borrow()),
            Self::VectorObject(value) => write!(f, "{}", value.borrow()),
            Self::Dictionary(value) => write!(f, "{}", value.borrow()),
        }
    }
}
