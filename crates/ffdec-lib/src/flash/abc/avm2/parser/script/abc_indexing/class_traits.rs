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

/// Trait-kind selector flags for the class-trait walk.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct TraitFilter(u8);

impl TraitFilter {
    pub const STATIC: Self = Self(1 << 0);
    pub const INSTANCE: Self = Self(1 << 1);
    pub const INHERITANCE: Self = Self(1 << 2);
    pub const PRIVATE: Self = Self(1 << 3);
    pub const PROTECTED: Self = Self(1 << 4);

    #[must_use]
    pub fn contains(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    #[must_use]
    pub fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }
}

impl std::ops::BitOr for TraitFilter {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

/// Arguments for [`push_trait_def`].
struct PushTraitDefArgs<'a1, 'a2, 'a3, 'a4> {
    pub def: &'a1 PropertyDef,
    pub ci_name: &'a2 str,
    pub is_static: bool,
    pub is_object: bool,
    pub filter: TraitFilter,
    pub used: &'a3 mut HashSet<(String, bool)>,
    pub result: &'a4 mut Vec<(PropertyDef, bool)>,
}

impl AbcIndexing {
    /// Class trait property defs (Java
    /// `getClassTraits` core): instance/class
    /// defs for the class (optionally walking
    /// inheritance and the parent index),
    /// `(def, is_static)` pairs sorted by name
    /// for determinism (Java iterates HashMaps).
    #[must_use]
    pub fn get_class_traits(
        &self,
        type_name: &str,
        abc_pos: Option<usize>,
        script_index: Option<i32>,
        filter: TraitFilter,
    ) -> Vec<(PropertyDef, bool)> {
        let Some(ci) = self.find_class(type_name, abc_pos, script_index) else {
            return Vec::new();
        };
        let ci_name = self.class_type_name(ci);
        let mut used: HashSet<(String, bool)> = HashSet::new();
        let mut result: Vec<(PropertyDef, bool)> = Vec::new();
        self.collect_class_traits(ci, &ci_name, filter, &mut used, &mut result);
        result.sort_by(|a, b| {
            a.0.prop_name
                .cmp(&b.0.prop_name)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.0.prop_ns_index.cmp(&b.0.prop_ns_index))
        });
        result
    }

    fn collect_class_traits(
        &self,
        ci: &ClassIndexRec,
        ci_name: &str,
        filter: TraitFilter,
        used: &mut HashSet<(String, bool)>,
        result: &mut Vec<(PropertyDef, bool)>,
    ) {
        let get_static = filter.contains(TraitFilter::STATIC);
        let get_instance = filter.contains(TraitFilter::INSTANCE);
        let get_inheritance = filter.contains(TraitFilter::INHERITANCE);
        let is_object = ci_name == "Object";
        if get_instance {
            for def in self.instance_properties.keys() {
                self.push_trait_def(PushTraitDefArgs {
                    def,
                    ci_name,
                    is_static: false,
                    is_object,
                    filter,
                    used,
                    result,
                });
            }
        }
        if get_static {
            for def in self.class_properties.keys() {
                self.push_trait_def(PushTraitDefArgs {
                    def,
                    ci_name,
                    is_static: true,
                    is_object,
                    filter,
                    used,
                    result,
                });
            }
        }
        if let Some(parent) = &self.parent {
            parent.collect_class_traits_pub(ci, filter, used, result);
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
                filter.without(TraitFilter::PRIVATE),
                used,
                result,
            );
        }
    }

    fn collect_class_traits_pub(
        &self,
        ci: &ClassIndexRec,
        filter: TraitFilter,
        used: &mut HashSet<(String, bool)>,
        result: &mut Vec<(PropertyDef, bool)>,
    ) {
        let ci_name = self.class_type_name(ci);
        self.collect_class_traits(ci, &ci_name, filter, used, result);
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

    fn push_trait_def(&self, args: PushTraitDefArgs<'_, '_, '_, '_>) {
        let PushTraitDefArgs {
            def,
            ci_name,
            is_static,
            is_object,
            filter,
            used,
            result,
        } = args;
        let get_private = filter.contains(TraitFilter::PRIVATE);
        let get_protected = filter.contains(TraitFilter::PROTECTED);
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
