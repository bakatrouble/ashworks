// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `ABCSimpleUsageDetector.java`
//! (flash/abc/usages/simple/ABCSimpleUsageDetector.java)
//! onto in-tree `ash_abc_core::structured::Abc` records.
//! The Java anonymous `ABCWalker` subclass becomes
//! `walk::DetectorWalker` (`hooks` module) over the
//! `expand` helpers; this module holds the detector
//! state, `ItemKind`, and the `detect()` driver.
//!
//! Documented deviations:
//! - The upstream warning log for out-of-range usage
//!   indices (ABCSimpleUsageDetector.java:544) has no
//!   logging port; recording is skipped instead.
//! - Accessors that throw in Java (`getUsages(kind,
//!   index)` on a missing kind) return `None` here.
//! - The in-tree pool has no float section, so the
//!   `FLOAT` count is 0 (one reserved slot) whenever
//!   float support is present; `FLOAT4` usages are
//!   never initialized upstream and stay absent.

pub mod expand;
pub mod hooks;
pub mod walk;

pub use walk::DetectorWalker;

use std::collections::HashMap;
use std::rc::Rc;

use ash_abc_core::structured::Abc;

use super::walker::walk_abc;

/// Method flag: has optional parameters (Java
/// `MethodInfo.FLAG_HAS_OPTIONAL = 8`,
/// MethodInfo.java:84; `flagHas_optional`,
/// MethodInfo.java:228-230).
pub const FLAG_HAS_OPTIONAL: u8 = 8;
/// Method flag: has parameter names (Java
/// `MethodInfo.FLAG_HAS_PARAMNAMES = 128`,
/// MethodInfo.java:96; `flagHas_paramnames`,
/// MethodInfo.java:244-246).
pub const FLAG_HAS_PARAMNAMES: u8 = 0x80;

/// Whether the ABC has float support (Java
/// `ABC.hasFloatSupport() = minVersionCheck(47, 16)`,
/// ABC.java:911-922; version order is major diff,
/// then minor diff, ABCVersion.java compareTo).
#[must_use]
pub fn has_float_support(abc: &Abc) -> bool {
    (i32::from(abc.major), i32::from(abc.minor)) >= (47, 16)
}

/// Whether the ABC has decimal support (Java
/// `ABC.hasDecimalSupport() = minor >= 17`,
/// ABC.java:138,883-885).
#[must_use]
pub fn has_decimal_support(abc: &Abc) -> bool {
    abc.minor >= 17
}

/// Simple-usage item kind (Java `ItemKind`,
/// ABCSimpleUsageDetector.java:54-132).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemKind {
    /// Integer (Java `INT(true)`).
    Int,
    /// Unsigned integer (Java `UINT(true)`).
    Uint,
    /// Double (Java `DOUBLE(true)`).
    Double,
    /// Decimal (Java `DECIMAL(true)`).
    Decimal,
    /// Float (Java `FLOAT(true)`).
    Float,
    /// Float4 (Java `FLOAT4(true)`; never initialized
    /// by the detector upstream).
    Float4,
    /// String (Java `STRING(true)`).
    String,
    /// Namespace (Java `NAMESPACE(true)`).
    Namespace,
    /// Namespace set (Java `NAMESPACESET(true)`).
    NamespaceSet,
    /// Multiname (Java `MULTINAME(true)`).
    Multiname,
    /// Metadata info (Java `METADATAINFO(false)`).
    MetadataInfo,
    /// Method info (Java `METHODINFO(false)`).
    MethodInfo,
    /// Method body (Java `METHODBODY(false)`).
    MethodBody,
    /// Class (Java `CLASS(false)`).
    Class,
}

impl ItemKind {
    /// Whether the kind has a reserved zero index
    /// (Java `hasReservedZeroIndex`,
    /// ABCSimpleUsageDetector.java:129-131).
    #[must_use]
    pub const fn has_reserved_zero_index(&self) -> bool {
        matches!(
            self,
            Self::Int
                | Self::Uint
                | Self::Double
                | Self::Decimal
                | Self::Float
                | Self::Float4
                | Self::String
                | Self::Namespace
                | Self::NamespaceSet
                | Self::Multiname
        )
    }
}

/// One usage list per pool index (Java `usages` map,
/// ABCSimpleUsageDetector.java:134).
pub type UsagesMap = HashMap<ItemKind, Vec<Vec<String>>>;

/// Unreferenced indices per kind (Java `zeroUsages`
/// map, ABCSimpleUsageDetector.java:135).
pub type ZeroUsagesMap = HashMap<ItemKind, Vec<i32>>;

/// Simple usage detector (Java
/// `ABCSimpleUsageDetector`).
pub struct AbcSimpleUsageDetector {
    abc: Rc<Abc>,
    usages: UsagesMap,
    zero_usages: ZeroUsagesMap,
}

impl AbcSimpleUsageDetector {
    /// Constructs a detector over an ABC (Java
    /// constructor, ABCSimpleUsageDetector.java:143-145).
    #[must_use]
    pub fn new(abc: Rc<Abc>) -> Self {
        Self {
            abc,
            usages: HashMap::new(),
            zero_usages: HashMap::new(),
        }
    }

    /// The wrapped ABC.
    #[must_use]
    pub fn abc(&self) -> &Rc<Abc> {
        &self.abc
    }

    /// Initializes one kind's usage lists (Java
    /// `initUsages`, ABCSimpleUsageDetector.java:152-161).
    fn init_usages(&mut self, kind: ItemKind, item_count: usize) {
        let count = if kind.has_reserved_zero_index() && item_count == 0 {
            1
        } else {
            item_count
        };
        self.usages
            .insert(kind, (0..count).map(|_| Vec::new()).collect());
    }

    /// Detects usages (Java `detect`,
    /// ABCSimpleUsageDetector.java:166-533).
    pub fn detect(&mut self) {
        self.usages.clear();
        let abc = self.abc.clone();
        self.init_usages(ItemKind::Int, abc.pool.ints.len());
        self.init_usages(ItemKind::Uint, abc.pool.uints.len());
        self.init_usages(ItemKind::Double, abc.pool.doubles.len());
        if has_float_support(&abc) {
            // In-tree pool has no float section (0).
            self.init_usages(ItemKind::Float, 0);
        }
        if has_decimal_support(&abc) {
            let count = abc.pool.decimals.as_ref().map_or(0, Vec::len);
            self.init_usages(ItemKind::Decimal, count);
        }
        self.init_usages(ItemKind::String, abc.pool.strings.len());
        self.init_usages(ItemKind::Namespace, abc.pool.namespaces.len());
        self.init_usages(ItemKind::NamespaceSet, abc.pool.ns_sets.len());
        self.init_usages(ItemKind::Multiname, abc.pool.multinames.len());
        self.init_usages(ItemKind::MetadataInfo, abc.metadata.len());
        self.init_usages(ItemKind::MethodInfo, abc.methods.len());
        self.init_usages(ItemKind::MethodBody, abc.bodies.len());
        self.init_usages(ItemKind::Class, abc.instances.len());

        // Java ABCSimpleUsageDetector.java:188-522
        // builds an anonymous ABCWalker; see `hooks`.
        // Usages and ABC are disjoint objects, so the
        // walker state is split out of `self`.
        let mut state = std::mem::take(&mut self.usages);
        let mut walker = DetectorWalker::new(&mut state);
        walk_abc(&mut walker, &abc, false);
        self.usages = state;

        self.zero_usages.clear();
        for (kind, lists) in &self.usages {
            let start = usize::from(kind.has_reserved_zero_index());
            let zeros: Vec<i32> = (start..lists.len())
                .filter(|&i| lists[i].is_empty())
                .map(|i| i32::try_from(i).unwrap_or(i32::MAX))
                .collect();
            self.zero_usages.insert(*kind, zeros);
        }
    }

    /// All usages (Java `getUsages`,
    /// ABCSimpleUsageDetector.java:557-559).
    #[must_use]
    pub fn usages(&self) -> &UsagesMap {
        &self.usages
    }

    /// Usages of one kind and index (Java
    /// `getUsages(kind, index)`,
    /// ABCSimpleUsageDetector.java:567-569; `None` =
    /// Java throwing on a missing kind).
    #[must_use]
    pub fn usages_of(&self, kind: ItemKind, index: i32) -> Option<&[String]> {
        let lists = self.usages.get(&kind)?;
        let pos = usize::try_from(index).ok()?;
        lists.get(pos).map(Vec::as_slice)
    }

    /// Usages of one kind (Java `getUsages(kind)`,
    /// ABCSimpleUsageDetector.java:576-578).
    #[must_use]
    pub fn usages_of_kind(&self, kind: ItemKind) -> Option<&[Vec<String>]> {
        self.usages.get(&kind).map(Vec::as_slice)
    }

    /// Zero usages (Java `getZeroUsages`,
    /// ABCSimpleUsageDetector.java:584-586).
    #[must_use]
    pub fn zero_usages(&self) -> &ZeroUsagesMap {
        &self.zero_usages
    }

    /// Zero usages of one kind (Java
    /// `getZeroUsages(kind)`,
    /// ABCSimpleUsageDetector.java:593-595).
    #[must_use]
    pub fn zero_usages_of(&self, kind: ItemKind) -> Option<&[i32]> {
        self.zero_usages.get(&kind).map(Vec::as_slice)
    }

    /// Zero usages count (Java `getZeroUsagesCount`,
    /// ABCSimpleUsageDetector.java:601-607).
    #[must_use]
    pub fn zero_usages_count(&self) -> usize {
        self.zero_usages.values().map(Vec::len).sum()
    }

    /// Zero usages count of one kind (Java
    /// `getZeroUsagesCount(kind)`,
    /// ABCSimpleUsageDetector.java:614-616; 0 when the
    /// kind is absent, where Java would throw).
    #[must_use]
    pub fn zero_usages_count_of(&self, kind: ItemKind) -> usize {
        self.zero_usages.get(&kind).map_or(0, Vec::len)
    }
}

/// Records one usage description; true when it is the
/// first (Java `handleUsage`,
/// ABCSimpleUsageDetector.java:542-551; the warning
/// log on missing kind / out-of-range index is skipped
/// — see module doc).
pub fn handle_usage(
    usages: &mut UsagesMap,
    kind: ItemKind,
    index: i32,
    usage_description: &str,
) -> bool {
    let Some(lists) = usages.get_mut(&kind) else {
        return false;
    };
    let Ok(pos) = usize::try_from(index) else {
        return false;
    };
    let Some(list) = lists.get_mut(pos) else {
        return false;
    };
    list.push(usage_description.to_string());
    list.len() == 1
}
