// SPDX-License-Identifier: LGPL-3.0-or-later
//! Type-side lookups of `AbcIndexing` (split
//! of `lookup` for the layout limit):
//! `findPropertyType`/`findPropertyCallType`/
//! `findLexicalPackageProperty`.

use std::rc::Rc;

use ash_abc_core::structured::Abc;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;

use super::{AbcIndexing, ClassIndexRec, PropertyDef, TypeRef};
use crate::flash::exporters::script::dependency_parser::abc_namespaces::find_script_private_namespace;
use crate::flash::helpers::utf8_codec::utf8_decode;
use crate::graph::dotted_chain::DottedChain;

/// Arguments for [`find_property_type_or_call_type`].
pub struct FindPropertyTypeOrCallTypeInputs<'a1, 'a2> {
    pub cls_chain: &'a1 DottedChain,
    pub prop_name: &'a2 str,
    pub ns_index: i32,
    pub abc_pos: Option<usize>,
    pub ns_kind: i32,
    pub find_static: bool,
    pub find_instance: bool,
    pub find_protected: bool,
}

impl AbcIndexing {
    /// Class record by `(abc_pos, index)`
    /// (Java `ClassIndex` identity lookup).
    #[must_use]
    pub fn class_rec_at(&self, abc_pos: usize, index: usize) -> Option<ClassIndexRec> {
        self.classes
            .values()
            .find(|rec| rec.abc_pos == abc_pos && rec.index == index)
            .cloned()
    }

    /// Property return type (Java
    /// `findPropertyType`; `Unbounded` when
    /// not found).
    #[must_use]
    pub fn find_property_type(
        &self,
        cls_chain: &DottedChain,
        prop_name: &str,
        ns_index: i32,
    ) -> TypeRef {
        let prop = PropertyDef::new(
            prop_name.to_string(),
            cls_chain.to_raw_string(),
            None,
            ns_index,
            -1,
        );
        self.find_property(&prop, true, true, true)
            .map_or(TypeRef::Unbounded, |(rec, _)| rec.return_type.clone())
    }

    /// Property call return type (Java
    /// `findPropertyCallType`).
    #[must_use]
    pub fn find_property_call_type(
        &self,
        cls_chain: &DottedChain,
        prop_name: &str,
        ns_index: i32,
    ) -> TypeRef {
        let prop = PropertyDef::new(
            prop_name.to_string(),
            cls_chain.to_raw_string(),
            None,
            ns_index,
            -1,
        );
        self.find_property(&prop, true, true, true)
            .map_or(TypeRef::Unbounded, |(rec, _)| rec.call_return_type.clone())
    }

    /// Property type and call type together
    /// (Java `findPropertyTypeOrCallType`,
    /// AbcIndexing.java:807-816): a miss yields
    /// `(Unknown, Unknown, None)` (Java
    /// `TypeItem.UNKNOWN` for both refs and the
    /// `foundStatic` reference untouched).
    #[must_use]
    pub fn find_property_type_or_call_type(
        &self,
        args: &FindPropertyTypeOrCallTypeInputs<'_, '_>,
    ) -> (TypeRef, TypeRef, Option<bool>) {
        let FindPropertyTypeOrCallTypeInputs {
            cls_chain,
            prop_name,
            ns_index,
            abc_pos,
            ns_kind,
            find_static,
            find_instance,
            find_protected,
        } = *args;
        let prop = PropertyDef::new(
            prop_name.to_string(),
            cls_chain.to_raw_string(),
            abc_pos,
            ns_index,
            ns_kind,
        );
        match self.find_property(&prop, find_static, find_instance, find_protected) {
            Some((rec, is_static)) => (
                rec.return_type.clone(),
                rec.call_return_type.clone(),
                Some(is_static),
            ),
            None => (TypeRef::Unknown, TypeRef::Unknown, None),
        }
    }

    /// Lexical package property chain (Java
    /// `findLexicalPackageProperty`).
    #[must_use]
    pub fn find_lexical_package_property(
        &self,
        abc: &Rc<Abc>,
        script_index: i32,
        multiname_index: i32,
    ) -> Option<DottedChain> {
        use ash_abc_core::constant_pool::Multiname as PoolMultiname;

        let pool = Avm2ConstantPool::new(abc.clone());
        let multiname = pool.get_multiname(multiname_index)?;
        let PoolMultiname::QName { ns, name } = multiname else {
            return None;
        };
        if *name == 0 {
            return None;
        }
        let ns_index = i32::try_from(*ns).unwrap_or(0);
        if pool.namespace_kind(ns_index) != 8 {
            return None;
        }
        let pkg = pool.namespace_name(ns_index);
        let member = pool.get_string(i32::try_from(*name).unwrap_or(0));
        if let Some(definition) = self.find_script_property(&member, &pkg.to_raw_string()) {
            let definition_abc = self.abc_at(definition.abc_pos)?;
            let def_pool = Avm2ConstantPool::new(Rc::new(definition_abc.clone()));
            let def_name_idx = i32::try_from(definition.trait_.name).unwrap_or(0);
            if def_pool.multiname_simple_namespace_kind(def_name_idx) != 22 {
                return None;
            }
        } else {
            let pkg_name = pkg.to_raw_string();
            if !qname_id_exists(abc, &member, 22, &pkg_name)
                || find_script_private_namespace(abc, &pkg_name, script_index).is_some()
            {
                return None;
            }
            if let Some(alias) = self.ns_value_to_name(&pkg_name)
                && !alias.is_empty()
            {
                return None;
            }
        }
        Some(pkg.add(false, &member, ""))
    }
}

fn qname_id_exists(abc: &Abc, name: &str, kind: i32, pkg: &str) -> bool {
    use ash_abc_core::constant_pool::Multiname as PoolMultiname;

    let mut name_id = 0_u32;
    for (index, entry) in abc.pool.strings.iter().enumerate() {
        if utf8_decode(entry) == name {
            name_id = u32::try_from(index).unwrap_or(u32::MAX);
            break;
        }
    }
    if name_id == 0 {
        return false;
    }
    let mut pkg_id = 0_u32;
    for (index, entry) in abc.pool.strings.iter().enumerate() {
        if utf8_decode(entry) == pkg {
            pkg_id = u32::try_from(index).unwrap_or(u32::MAX);
            break;
        }
    }
    if pkg_id == 0 {
        return false;
    }
    let mut ns_id = 0_u32;
    for (index, (entry_kind, entry_name)) in abc.pool.namespaces.iter().enumerate() {
        if i32::from(*entry_kind) == kind && *entry_name == pkg_id {
            ns_id = u32::try_from(index).unwrap_or(u32::MAX);
            break;
        }
    }
    if ns_id == 0 {
        return false;
    }
    abc.pool.multinames.iter().any(|multiname| {
        matches!(multiname, PoolMultiname::QName { ns, name: n } if *ns == ns_id && *n == name_id)
    })
}
