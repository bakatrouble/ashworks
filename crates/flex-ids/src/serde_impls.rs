//! `serde` impls for the identity types (feature `serde`).
//!
//! The leaf stays std-only by default; the feature exists for
//! consumers that persist typed unit metadata (the incremental
//! cache payload in `flex-compiler-core`, FLEX-295 S5). Wire forms
//! are content strings: a `Symbol`/`PackageName` is its text, a
//! `QName`/`NsQualifiedName` is the `(package, name)` pair as
//! strings (exact round-trip, unlike the dotted rendering, which
//! cannot distinguish a leading-dot local), and an id newtype is
//! its raw `u32`.

use crate::dep_kind::DepKinds;
use crate::ids::{FileId, NodeId, UnitId};
use crate::ns_name::NsQualifiedName;
use crate::qname::{PackageName, QName};
use crate::symbol::Symbol;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

impl Serialize for Symbol {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for Symbol {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Ok(Self::intern(&text))
    }
}

impl Serialize for PackageName {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for PackageName {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Ok(Self::intern(&text))
    }
}

impl Serialize for QName {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        (self.package.as_str(), self.name.as_str()).serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for QName {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let (package, name) = <(String, String)>::deserialize(deserializer)?;
        Ok(Self::from_parts(&package, &name))
    }
}

impl Serialize for NsQualifiedName {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        (self.qualifier.as_str(), self.name.as_str()).serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for NsQualifiedName {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let (qualifier, name) = <(String, String)>::deserialize(deserializer)?;
        Ok(Self {
            qualifier: Symbol::intern(&qualifier),
            name: Symbol::intern(&name),
        })
    }
}

macro_rules! id_serde {
    ($name:ident) => {
        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_u32(self.get())
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let value = u32::deserialize(deserializer)?;
                Ok(Self::new(value))
            }
        }
    };
}

impl Serialize for DepKinds {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(self.bits())
    }
}

impl<'de> Deserialize<'de> for DepKinds {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let bits = u8::deserialize(deserializer)?;
        Ok(Self::from_bits(bits))
    }
}

id_serde!(FileId);
id_serde!(UnitId);
id_serde!(NodeId);
