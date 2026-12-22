// SPDX-License-Identifier: LGPL-3.0-or-later
//! Lookup side of `AbcIndexing` (Java
//! `findClass`/`findProperty`/`findNsProperty`/
//! `findScriptProperty`/`getClassTraits`/
//! `isInstanceOf`/`isPropertyAmbiguous`).
//!
//! Documented deviations: the parent-indexing
//! consultation inside the static/instance
//! branches of `findProperty` only fires when a
//! local key maps to a null value upstream
//! (never in the port) — preserved as written.

use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::structured::Abc;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;

use super::{AbcIndexing, ClassDefKey, ClassIndexRec, PropertyDef, PropertyNsDef, TraitIndexRec};
use crate::flash::exporters::script::dependency_parser::abc_ns_value_to_name;
use crate::graph::dotted_chain::DottedChain;

impl AbcIndexing {
    /// Finds a class by type name (Java
    /// `findClass`: exact script key, then
    /// null-script key, then parent index).
    #[must_use]
    pub fn find_class(
        &self,
        type_name: &str,
        abc_pos: Option<usize>,
        script_index: Option<i32>,
    ) -> Option<&ClassIndexRec> {
        if abc_pos.is_none() {
            // Java `ClassDef` equality ignores the ABC
            // (AbcIndexing.java:479-495): a null-ABC lookup
            // matches any indexed class of this type name
            // (exact script index, then null script).
            if let Some(rec) = self
                .classes
                .iter()
                .find(|(key, _)| key.type_name == type_name && key.script_index == script_index)
                .map(|(_, rec)| rec)
            {
                return Some(rec);
            }
            if let Some(rec) = self
                .classes
                .iter()
                .find(|(key, _)| key.type_name == type_name && key.script_index.is_none())
                .map(|(_, rec)| rec)
            {
                return Some(rec);
            }
        }
        if let Some(pos) = abc_pos {
            let key = ClassDefKey {
                type_name: type_name.to_string(),
                abc_pos: pos,
                script_index,
            };
            if let Some(rec) = self.classes.get(&key) {
                return Some(rec);
            }
            let key_no_script = ClassDefKey {
                type_name: type_name.to_string(),
                abc_pos: pos,
                script_index: None,
            };
            if let Some(rec) = self.classes.get(&key_no_script) {
                return Some(rec);
            }
        }
        self.parent
            .as_deref()
            .and_then(|parent| parent.find_class(type_name, abc_pos, script_index))
    }

    /// Type name of a class record (Java
    /// instance name with namespace).
    pub(crate) fn class_type_name(&self, rec: &ClassIndexRec) -> String {
        let Some(abc) = self.abcs.get(rec.abc_pos) else {
            return String::new();
        };
        let Some(instance) = abc.instances.get(rec.index) else {
            return String::new();
        };
        let pool = Avm2ConstantPool::new(abc.clone());
        let index = i32::try_from(instance.name).unwrap_or(0);
        pool.multiname_get_name_with_namespace(index, &HashSet::new(), false)
            .to_string()
    }

    /// Parent class type name for a class
    /// record (Java `ciParent.abc.instance_info
    /// .get(ciParent.index).getName(...).
    /// getNameWithNamespace(..., true)`).
    pub(crate) fn parent_class_name(&self, parent_abc_pos: usize, parent_index: usize) -> String {
        let parent_rec = ClassIndexRec {
            index: parent_index,
            abc_pos: parent_abc_pos,
            parent: None,
            script_index: None,
        };
        self.classes
            .values()
            .find(|rec| rec.abc_pos == parent_abc_pos && rec.index == parent_index)
            .map_or_else(
                || self.class_type_name(&parent_rec),
                |rec| self.class_type_name(rec),
            )
    }

    /// Finds a property (Java `findProperty`,
    /// AbcIndexing.java:960-1038): static map,
    /// instance map, parent-class inheritance,
    /// protected-namespace retry, then the
    /// parent index. Returns the entry and
    /// whether it was static.
    #[must_use]
    pub fn find_property(
        &self,
        prop: &PropertyDef,
        find_static: bool,
        find_instance: bool,
        find_protected: bool,
    ) -> Option<(&TraitIndexRec, bool)> {
        // Java consults the parent index only
        // inside this branch on a null local
        // value; values are never null here.
        if find_static && let Some(found) = self.class_properties.get(prop) {
            return Some((found, true));
        }
        if find_instance && let Some(found) = self.instance_properties.get(prop) {
            return Some((found, false));
        }
        // Parent-class inheritance walk.
        let ci = self.find_class(&prop.parent_name, prop.abc_pos, None);
        if let Some(ci) = ci
            && let Some((parent_abc_pos, parent_index)) = ci.parent
            && (prop.abc_pos.is_none() || prop.prop_ns_index == 0)
        {
            let parent_name = self.parent_class_name(parent_abc_pos, parent_index);
            let parent_def = PropertyDef::with_ns_string(prop.prop_name.clone(), parent_name);
            if let Some(found) =
                self.find_property(&parent_def, find_static, find_instance, find_protected)
            {
                return Some(found);
            }
        }
        // Protected-namespace retry
        // (AbcIndexing.java:1011-1020).
        if find_protected
            && prop.prop_ns_index == 0
            && let Some(ci) = self.find_class(&prop.parent_name, prop.abc_pos, None)
        {
            let (ci_abc_pos, ci_index) = (ci.abc_pos, ci.index);
            let abc_rc = self.abcs.get(ci_abc_pos).cloned();
            if let (Some(abc_rc), Some(instance)) = (
                abc_rc,
                self.abc_at(ci_abc_pos)
                    .and_then(|abc| abc.instances.get(ci_index)),
            ) {
                let prot_ns = i32::try_from(instance.protected_ns).unwrap_or(0);
                let ns_kind = if prot_ns == 0 {
                    -1
                } else {
                    Avm2ConstantPool::new(abc_rc).namespace_kind(prot_ns)
                };
                let prop2 = PropertyDef::new(
                    prop.prop_name.clone(),
                    prop.parent_name.clone(),
                    Some(ci_abc_pos),
                    prot_ns,
                    ns_kind,
                );
                if let Some(found) = self.find_property(&prop2, find_static, find_instance, false) {
                    return Some(found);
                }
            }
        }
        // Parent index (AbcIndexing.java:1021-1035;
        // the namespace-translation block there is
        // commented out upstream).
        if let Some(parent) = &self.parent {
            return parent.find_property(prop, find_static, find_instance, find_protected);
        }
        None
    }

    /// Namespace value to name chain (Java
    /// `nsValueToName`): each ABC's namespace
    /// map, then the parent index; `None`
    /// when unmapped (Java `null`).
    #[must_use]
    pub fn ns_value_to_name(&self, value: &str) -> Option<DottedChain> {
        for abc in &self.abcs {
            let ret = abc_ns_value_to_name(abc, value);
            if !ret.is_empty() {
                return Some(ret);
            }
        }
        self.parent
            .as_deref()
            .and_then(|parent| parent.ns_value_to_name(value))
    }

    /// Finds a namespace property (Java
    /// `findNsProperty`): static NS map,
    /// instance NS map, then the parent index
    /// via a converted `PropertyDef`.
    #[must_use]
    pub fn find_ns_property(
        &self,
        prop: &PropertyNsDef,
        find_static: bool,
        find_instance: bool,
    ) -> Option<(&TraitIndexRec, bool)> {
        if find_static && let Some(found) = self.class_ns_properties.get(prop) {
            return Some((found, true));
        }
        if find_instance && let Some(found) = self.instance_ns_properties.get(prop) {
            return Some((found, false));
        }
        let parent = self.parent.as_deref()?;
        let converted = PropertyDef::with_ns_string(prop.prop_name.clone(), prop.ns_name.clone());
        parent.find_property(&converted, find_static, find_instance, true)
    }

    /// Finds a script property (Java
    /// `findScriptProperty(String, DottedChain)`).
    #[must_use]
    pub fn find_script_property(&self, prop_name: &str, ns_name: &str) -> Option<&TraitIndexRec> {
        let key = PropertyNsDef {
            prop_name: prop_name.to_string(),
            ns_name: ns_name.to_string(),
            prop_ns_index: 0,
            abc_pos: None,
        };
        if let Some(found) = self.script_properties.get(&key) {
            return Some(found);
        }
        self.parent
            .as_deref()
            .and_then(|parent| parent.find_script_property(prop_name, ns_name))
    }

    /// Finds a script property by dotted chain
    /// (Java `findScriptProperty(DottedChain)`:
    /// last segment is the name).
    #[must_use]
    pub fn find_script_property_by_chain(&self, chain: &str) -> Option<&TraitIndexRec> {
        match chain.rsplit_once('.') {
            Some((pkg, name)) => self.find_script_property(name, pkg),
            None => self.find_script_property(chain, ""),
        }
    }

    /// Whether a property name is ambiguous
    /// for a parent type (Java
    /// `isPropertyAmbiguous`; `None` = Java
    /// `null`).
    #[must_use]
    pub fn is_property_ambiguous(
        &self,
        abc_pos: Option<usize>,
        property_name: &str,
        parent_name: &str,
        find_static: bool,
        find_instance: bool,
    ) -> Option<bool> {
        let key = (property_name.to_string(), parent_name.to_string());
        if find_static && let Some(list) = self.class_ambiguous.get(&key) {
            return Some(list.len() > 1);
        }
        if find_instance && let Some(list) = self.instance_ambiguous.get(&key) {
            return Some(list.len() > 1);
        }
        let ci = self.find_class(parent_name, abc_pos, None)?;
        let (parent_abc_pos, parent_index) = ci.parent?;
        let parent_rec = ClassIndexRec {
            index: parent_index,
            abc_pos: parent_abc_pos,
            parent: None,
            script_index: None,
        };
        let parent_name = self
            .classes
            .values()
            .find(|rec| rec.abc_pos == parent_abc_pos && rec.index == parent_index)
            .map_or_else(
                || self.class_type_name(&parent_rec),
                |rec| self.class_type_name(rec),
            );
        self.is_property_ambiguous(
            Some(parent_abc_pos),
            property_name,
            &parent_name,
            find_static,
            find_instance,
        )
    }

    /// Whether a class is an instance of the
    /// searched type name (Java `isInstanceOf`).
    #[must_use]
    pub fn is_instance_of(&self, abc_pos: usize, class_index: usize, search: &str) -> bool {
        let Some(abc) = self.abcs.get(abc_pos) else {
            return false;
        };
        let Some(instance) = abc.instances.get(class_index) else {
            return false;
        };
        let cls_name = Self::instance_name(abc, instance.name);
        if cls_name == search {
            return true;
        }
        if instance.super_name == 0 {
            return false;
        }
        let parent_name = Self::instance_name(abc, instance.super_name);
        let Some(ci) = self.find_class(&parent_name, Some(abc_pos), None) else {
            return false;
        };
        let (parent_pos, parent_index) = (ci.abc_pos, ci.index);
        self.is_instance_of(parent_pos, parent_index, search)
    }

    fn instance_name(abc: &Rc<Abc>, name_index: u32) -> String {
        let pool = Avm2ConstantPool::new(abc.clone());
        let index = i32::try_from(name_index).unwrap_or(0);
        pool.multiname_get_name_with_namespace(index, &HashSet::new(), false)
            .to_string()
    }
}
