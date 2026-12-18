// SPDX-License-Identifier: LGPL-3.0-or-later
//! Index storage and building for
//! `AbcIndexing` (see `super` module doc).

use std::collections::HashMap;
use std::rc::Rc;

use abc::structured::Abc;

use super::types::{ClassDefKey, ClassIndexRec, PropertyDef, PropertyNsDef, TraitIndexRec};

/// ABC index (Java `AbcIndexing`).
///
/// FLEX-265: shared-inner storage — `Clone` is an
/// `Rc` clone (Java shares the one index object;
/// the port previously deep-cloned every map per
/// body conversion, `Rc::new(abc_index.clone())`
/// in `convert_method_body_items`). Field access
/// is unchanged via `Deref`/`DerefMut` to the
/// inner storage (mutations copy-on-write through
/// `Rc::make_mut`, build-time only in practice).
pub struct AbcIndexing {
    inner: Rc<AbcIndexingInner>,
}

#[derive(Debug, Clone, Default)]
pub struct AbcIndexingInner {
    pub(crate) parent: Option<Box<AbcIndexing>>,
    pub(crate) abcs: Vec<Rc<Abc>>,
    pub(crate) selected_pos: Option<usize>,
    pub(crate) pkg_to_objects: HashMap<String, Vec<String>>,
    pub(crate) classes: HashMap<ClassDefKey, ClassIndexRec>,
    pub(crate) instance_properties: HashMap<PropertyDef, TraitIndexRec>,
    pub(crate) class_properties: HashMap<PropertyDef, TraitIndexRec>,
    pub(crate) instance_ns_properties: HashMap<PropertyNsDef, TraitIndexRec>,
    pub(crate) class_ns_properties: HashMap<PropertyNsDef, TraitIndexRec>,
    pub(crate) script_properties: HashMap<PropertyNsDef, TraitIndexRec>,
    pub(crate) instance_ambiguous: HashMap<(String, String), Vec<TraitIndexRec>>,
    pub(crate) class_ambiguous: HashMap<(String, String), Vec<TraitIndexRec>>,
    pub(crate) script_ambiguous: HashMap<(String, String), Vec<TraitIndexRec>>,
}

impl Clone for AbcIndexing {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl Default for AbcIndexing {
    fn default() -> Self {
        Self {
            inner: Rc::new(AbcIndexingInner::default()),
        }
    }
}

impl std::fmt::Debug for AbcIndexing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&self.inner, f)
    }
}

impl std::ops::Deref for AbcIndexing {
    type Target = AbcIndexingInner;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl std::ops::DerefMut for AbcIndexing {
    fn deref_mut(&mut self) -> &mut Self::Target {
        Rc::make_mut(&mut self.inner)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TraitMapKind {
    Script,
    Instance,
    Class,
}

impl AbcIndexing {
    /// Empty index (Java `AbcIndexing()`).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Index with a parent chain (Java
    /// `AbcIndexing(parent)`).
    #[must_use]
    pub fn with_parent(parent: Option<Box<AbcIndexing>>) -> Self {
        Self {
            inner: Rc::new(AbcIndexingInner {
                parent,
                ..AbcIndexingInner::default()
            }),
        }
    }

    /// Index preloaded with ABCs (Java
    /// `AbcIndexing(SWF, parent)` over its ABC
    /// list; the port takes the ABCs directly).
    #[must_use]
    pub fn with_abcs(parent: Option<Box<AbcIndexing>>, abcs: &[Rc<Abc>]) -> Self {
        let mut indexing = Self::with_parent(parent);
        for abc in abcs {
            indexing.add_abc(abc.clone());
        }
        indexing.rebuild_pkg_to_objects_name_map();
        indexing
    }

    /// Parent index (Java `parent` chain).
    #[must_use]
    pub fn parent(&self) -> Option<&AbcIndexing> {
        self.parent.as_deref()
    }

    /// Indexed ABCs (Java `abcs`).
    #[must_use]
    pub fn abcs(&self) -> &[Rc<Abc>] {
        &self.abcs
    }

    /// ABC at a position.
    #[must_use]
    pub fn abc_at(&self, pos: usize) -> Option<&Abc> {
        self.abcs.get(pos).map(AsRef::as_ref)
    }

    /// Selected ABC (Java `getSelectedAbc`).
    #[must_use]
    pub fn get_selected_abc(&self) -> Option<&Abc> {
        self.selected_pos.and_then(|pos| self.abc_at(pos))
    }

    /// Selected ABC handle (Java `getSelectedAbc`
    /// identity for `refreshSelected`).
    #[must_use]
    pub fn get_selected_abc_rc(&self) -> Option<Rc<Abc>> {
        self.selected_pos
            .and_then(|pos| self.abcs.get(pos).cloned())
    }

    /// Position of an indexed ABC by identity
    /// (Java `abcs.contains(abc)` / `abcs.remove(abc)`).
    #[must_use]
    pub fn abc_pos_of(&self, abc: &Rc<Abc>) -> Option<usize> {
        self.abcs
            .iter()
            .position(|candidate| Rc::ptr_eq(candidate, abc))
    }

    /// Selects an ABC by position (Java
    /// `selectAbc`).
    pub fn select_abc_pos(&mut self, pos: usize) {
        if pos < self.abcs.len() {
            self.selected_pos = Some(pos);
        }
    }

    /// Whether any indexed ABC contains the
    /// string (Java `containsString`).
    #[must_use]
    pub fn contains_string(&self, name: &str) -> bool {
        for abc in &self.abcs {
            // Java getStringId(name, false): raw-byte
            // equality against the constant strings.
            if abc.pool.strings.iter().any(|s| s == name.as_bytes()) {
                return true;
            }
        }
        self.parent
            .as_deref()
            .is_some_and(|parent| parent.contains_string(name))
    }

    /// Package -> object names (Java
    /// `getPackageObjects` + parent chain).
    #[must_use]
    pub fn get_package_objects(&self, pkg: &str) -> Vec<String> {
        let mut result: Vec<String> = Vec::new();
        if let Some(names) = self.pkg_to_objects.get(pkg) {
            for name in names {
                if !result.contains(name) {
                    result.push(name.clone());
                }
            }
        }
        if let Some(parent) = &self.parent {
            for name in parent.get_package_objects(pkg) {
                if !result.contains(&name) {
                    result.push(name);
                }
            }
        }
        result
    }

    /// Rebuilds the package map (Java
    /// `rebuildPkgToObjectsNameMap`).
    pub fn rebuild_pkg_to_objects_name_map(&mut self) {
        self.pkg_to_objects.clear();
        let class_keys: Vec<ClassDefKey> = self.classes.keys().cloned().collect();
        for key in class_keys {
            let type_name = &key.type_name;
            let (pkg, object) = match type_name.rsplit_once('.') {
                Some((pkg, object)) => (pkg.to_string(), object.to_string()),
                None => (String::new(), type_name.clone()),
            };
            let entry = self.pkg_to_objects.entry(pkg).or_default();
            if !entry.contains(&object) {
                entry.push(object);
            }
        }
        let script_keys: Vec<PropertyNsDef> = self.script_properties.keys().cloned().collect();
        for key in script_keys {
            let entry = self.pkg_to_objects.entry(key.ns_name.clone()).or_default();
            if !entry.contains(&key.prop_name) {
                entry.push(key.prop_name.clone());
            }
        }
    }

    // Accessors used by `lookup`.

    /// Instance property map (see `lookup`).
    #[must_use]
    pub fn instance_properties(&self) -> &HashMap<PropertyDef, TraitIndexRec> {
        &self.instance_properties
    }

    /// Class property map (see `lookup`).
    #[must_use]
    pub fn class_properties(&self) -> &HashMap<PropertyDef, TraitIndexRec> {
        &self.class_properties
    }

    /// Instance namespace-property map.
    #[must_use]
    pub fn instance_ns_properties(&self) -> &HashMap<PropertyNsDef, TraitIndexRec> {
        &self.instance_ns_properties
    }

    /// Class namespace-property map.
    #[must_use]
    pub fn class_ns_properties(&self) -> &HashMap<PropertyNsDef, TraitIndexRec> {
        &self.class_ns_properties
    }

    /// Script namespace-property map.
    #[must_use]
    pub fn script_properties(&self) -> &HashMap<PropertyNsDef, TraitIndexRec> {
        &self.script_properties
    }

    /// Class map (see `lookup`).
    #[must_use]
    pub fn classes(&self) -> &HashMap<ClassDefKey, ClassIndexRec> {
        &self.classes
    }

    /// Ambiguous instance map.
    #[must_use]
    pub fn instance_ambiguous(&self) -> &HashMap<(String, String), Vec<TraitIndexRec>> {
        &self.instance_ambiguous
    }

    /// Ambiguous class map.
    #[must_use]
    pub fn class_ambiguous(&self) -> &HashMap<(String, String), Vec<TraitIndexRec>> {
        &self.class_ambiguous
    }

    /// Ambiguous script map.
    #[must_use]
    pub fn script_ambiguous(&self) -> &HashMap<(String, String), Vec<TraitIndexRec>> {
        &self.script_ambiguous
    }
}
