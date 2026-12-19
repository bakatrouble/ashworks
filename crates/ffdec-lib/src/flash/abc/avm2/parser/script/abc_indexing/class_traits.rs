// SPDX-License-Identifier: LGPL-3.0-or-later
//! `getClassTraits` side of `AbcIndexing`
//! (see `super` module doc for the split).

use std::collections::HashSet;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;

use super::{
    AbcIndexing, ClassIndexRec, KIND_PRIVATE, KIND_PROTECTED, KIND_STATIC_PROTECTED, PropertyDef,
};

/// Object-class traits skipped by
/// `getClassIndexTraitNames` (Java list).
const IGNORED_OBJECT_TRAITS: [&str; 3] =
    ["_init", "_dontEnumPrototype", "_setPropertyIsEnumerable"];

impl AbcIndexing {
    /// Class trait property defs (Java
    /// `getClassTraits` core): instance/class
    /// defs for the class (optionally walking
    /// inheritance and the parent index),
    /// `(def, is_static)` pairs sorted by name
    /// for determinism (Java iterates HashMaps).
    #[must_use]
    #[expect(
        clippy::too_many_arguments,
        clippy::fn_params_excessive_bools,
        reason = "Java getClassTraits arity/flag set mirrors the upstream signature"
    )]
    pub fn get_class_traits(
        &self,
        type_name: &str,
        abc_pos: Option<usize>,
        script_index: Option<i32>,
        get_static: bool,
        get_instance: bool,
        get_inheritance: bool,
        get_private: bool,
        get_protected: bool,
    ) -> Vec<(PropertyDef, bool)> {
        let Some(ci) = self.find_class(type_name, abc_pos, script_index) else {
            return Vec::new();
        };
        let ci_name = self.class_type_name(ci);
        let mut used: HashSet<(String, bool)> = HashSet::new();
        let mut result: Vec<(PropertyDef, bool)> = Vec::new();
        self.collect_class_traits(
            ci,
            &ci_name,
            get_static,
            get_instance,
            get_inheritance,
            get_private,
            get_protected,
            &mut used,
            &mut result,
        );
        result.sort_by(|a, b| {
            a.0.prop_name
                .cmp(&b.0.prop_name)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.0.prop_ns_index.cmp(&b.0.prop_ns_index))
        });
        result
    }

    #[expect(
        clippy::too_many_arguments,
        clippy::fn_params_excessive_bools,
        reason = "recursive Java helper arity/flags (used-set threaded)"
    )]
    fn collect_class_traits(
        &self,
        ci: &ClassIndexRec,
        ci_name: &str,
        get_static: bool,
        get_instance: bool,
        get_inheritance: bool,
        get_private: bool,
        get_protected: bool,
        used: &mut HashSet<(String, bool)>,
        result: &mut Vec<(PropertyDef, bool)>,
    ) {
        let is_object = ci_name == "Object";
        if get_instance {
            for def in self.instance_properties.keys() {
                self.push_trait_def(
                    def,
                    ci_name,
                    false,
                    is_object,
                    get_private,
                    get_protected,
                    used,
                    result,
                );
            }
        }
        if get_static {
            for def in self.class_properties.keys() {
                self.push_trait_def(
                    def,
                    ci_name,
                    true,
                    is_object,
                    get_private,
                    get_protected,
                    used,
                    result,
                );
            }
        }
        if let Some(parent) = &self.parent {
            parent.collect_class_traits_pub(
                ci,
                get_static,
                get_instance,
                get_inheritance,
                get_private,
                get_protected,
                used,
                result,
            );
        }
        if get_inheritance
            && let Some((parent_abc_pos, parent_index)) = ci.parent
            && let Some(parent_rec) = self
                .classes
                .values()
                .find(|rec| rec.abc_pos == parent_abc_pos && rec.index == parent_index)
        {
            let parent_name = self.class_type_name(parent_rec);
            let parent_rec = parent_rec.clone();
            self.collect_class_traits(
                &parent_rec,
                &parent_name,
                get_static,
                get_instance,
                get_inheritance,
                false,
                get_protected,
                used,
                result,
            );
        }
    }

    #[expect(
        clippy::too_many_arguments,
        clippy::fn_params_excessive_bools,
        reason = "parent-index delegation mirrors Java recursion"
    )]
    fn collect_class_traits_pub(
        &self,
        ci: &ClassIndexRec,
        get_static: bool,
        get_instance: bool,
        get_inheritance: bool,
        get_private: bool,
        get_protected: bool,
        used: &mut HashSet<(String, bool)>,
        result: &mut Vec<(PropertyDef, bool)>,
    ) {
        let ci_name = self.class_type_name(ci);
        self.collect_class_traits(
            ci,
            &ci_name,
            get_static,
            get_instance,
            get_inheritance,
            get_private,
            get_protected,
            used,
            result,
        );
    }

    /// Namespace kind of a def (Java reads
    /// `def.abc.constants.getNamespace(
    /// def.propNsIndex).kind` when retained).
    fn def_ns_kind(&self, def: &PropertyDef) -> i32 {
        if def.prop_ns_index == 0 {
            return -1;
        }
        let Some(pos) = def.abc_pos else {
            return -1;
        };
        let Some(abc) = self.abcs.get(pos) else {
            return -1;
        };
        Avm2ConstantPool::new(abc.clone()).namespace_kind(def.prop_ns_index)
    }

    #[expect(
        clippy::too_many_arguments,
        clippy::fn_params_excessive_bools,
        reason = "Java filter set threaded through the walk"
    )]
    fn push_trait_def(
        &self,
        def: &PropertyDef,
        ci_name: &str,
        is_static: bool,
        is_object: bool,
        get_private: bool,
        get_protected: bool,
        used: &mut HashSet<(String, bool)>,
        result: &mut Vec<(PropertyDef, bool)>,
    ) {
        if is_object && IGNORED_OBJECT_TRAITS.contains(&def.prop_name.as_str()) {
            return;
        }
        let ns_kind = self.def_ns_kind(def);
        if ns_kind == KIND_PRIVATE && !get_private {
            return;
        }
        if (ns_kind == KIND_PROTECTED || ns_kind == KIND_STATIC_PROTECTED) && !get_protected {
            return;
        }
        if def.parent_name != ci_name {
            return;
        }
        if !used.insert((def.prop_name.clone(), is_static)) {
            return;
        }
        result.push((def.clone(), is_static));
    }
}
