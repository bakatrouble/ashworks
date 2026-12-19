//! `ClassCatalog` construction from decoded ABC payloads.

use std::collections::{HashMap, HashSet};

use super::member::{
    member_info, merge_member, merge_trait_detail, trait_namespaces, trait_sig_types,
};
use super::meta::harvest_class_meta;
use super::qname::{
    dotted_multiname, multiname_candidates, multiname_local, multiname_name, multiname_qname,
    namespace_uri,
};
use super::swc_member::{
    declared_member, declared_return, insert_library_member, skin_part_required,
};
use super::{CatalogClassMeta, CatalogMember, CatalogMemberDetail, ClassInfo};
use crate::constant_pool::C_NAMESPACE;
use crate::model::{Abc, TraitTag};

/// Per-`library.swf` class catalog: every class from every ABC
/// payload, in payload order, plus package-level functions and
/// namespace-definition values. Built once; consumers project
/// their historical maps from it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClassCatalog {
    classes: Vec<ClassInfo>,
    package_functions: HashSet<String>,
    /// `(dotted namespace name, URI)` in encounter order.
    namespace_values: Vec<(String, String)>,
    /// `(dotted class, metadata name, items)` for every
    /// script-trait metadata entry, in encounter order. Items are
    /// `(key, value)` with `None` where a pool index is 0 or
    /// unresolvable (the flex-swc metadata-maps projection).
    script_metadata: Vec<super::ScriptMetadataEntry>,
}

impl ClassCatalog {
    /// Build from already-decoded ABC models, in order.
    #[must_use]
    pub fn from_abcs<'a>(abcs: impl IntoIterator<Item = &'a Abc>) -> Self {
        let mut catalog = Self::default();
        for abc in abcs {
            catalog.add_abc(abc);
        }
        catalog
    }

    /// Assemble from already-built parts (the cache codec decode
    /// side in `super::codec_read`; public so codec round-trip
    /// tests in `tests/unit` can build fixtures).
    #[must_use]
    pub fn from_parts(
        classes: Vec<ClassInfo>,
        package_functions: HashSet<String>,
        namespace_values: Vec<(String, String)>,
        script_metadata: Vec<super::ScriptMetadataEntry>,
    ) -> Self {
        ClassCatalog {
            classes,
            package_functions,
            namespace_values,
            script_metadata,
        }
    }

    /// Build from raw ABC payloads (undecodable payloads skipped,
    /// matching the historical readers).
    #[must_use]
    pub fn from_payloads(payloads: &[&[u8]]) -> Self {
        let decoded: Vec<Abc> = payloads
            .iter()
            .filter_map(|p| crate::model::decode(p).ok())
            .collect();
        Self::from_abcs(decoded.iter())
    }

    #[must_use]
    pub fn classes(&self) -> &[ClassInfo] {
        &self.classes
    }

    /// Classes by compiler-rule QName, last entry wins (the
    /// historical `HashMap::insert` harvest semantics).
    #[must_use]
    pub fn by_qname(&self) -> HashMap<String, &ClassInfo> {
        let mut map = HashMap::new();
        for class in &self.classes {
            if let Some(qname) = &class.qname {
                map.insert(qname.clone(), class);
            }
        }
        map
    }

    #[must_use]
    pub fn package_functions(&self) -> &HashSet<String> {
        &self.package_functions
    }

    #[must_use]
    pub fn namespace_values(&self) -> &[(String, String)] {
        &self.namespace_values
    }

    #[must_use]
    pub fn script_metadata(&self) -> &[super::ScriptMetadataEntry] {
        &self.script_metadata
    }

    fn add_abc(&mut self, abc: &Abc) {
        let base_idx = self.classes.len();
        for (inst, cls) in abc.instances.iter().zip(&abc.classes) {
            self.classes.push(build_class(abc, inst, cls));
        }
        // Script-trait folds: package functions, namespace values,
        // and class-level metadata (`Deprecated`/`Bindable` only
        // fire at class level, matching the historical harvest).
        for script in &abc.scripts {
            for t in &script.traits {
                self.fold_script_trait(abc, t, base_idx);
            }
        }
    }

    fn fold_script_trait(&mut self, abc: &Abc, t: &crate::model::Trait, base_idx: usize) {
        let pool = &abc.pool;
        if matches!(t.tag(), Some(TraitTag::Method | TraitTag::Function))
            && let Some(qname) = multiname_qname(pool, t.name)
        {
            self.package_functions.insert(qname);
        }
        if matches!(t.tag(), Some(TraitTag::Slot | TraitTag::Const))
            && t.value.index != 0
            && is_namespace_kind(t.value.kind)
            && let Some(dotted) = dotted_multiname(pool, t.name)
            && let Some(uri) = namespace_uri(pool, crate::model::NsIdx(t.value.index))
            && !self
                .namespace_values
                .iter()
                .any(|(name, _)| *name == dotted)
        {
            self.namespace_values.push((dotted, uri));
        }
        if let Some(dotted) = dotted_multiname(pool, t.name)
            && let Some(metas) = &t.metadata
        {
            for idx in metas {
                let Some(md) = abc.metadata.get(idx.get()) else {
                    continue;
                };
                let Some(name) = super::qname::pool_str(pool, md.name) else {
                    continue;
                };
                let items = md
                    .keys
                    .iter()
                    .zip(&md.values)
                    .map(|(k, v)| {
                        (
                            super::qname::pool_str(pool, *k),
                            super::qname::pool_str(pool, *v),
                        )
                    })
                    .collect();
                self.script_metadata.push((dotted.clone(), name, items));
            }
        }
        let Some(qname) = multiname_qname(pool, t.name) else {
            return;
        };
        // Fold into the last class with this qname within this
        // payload; cross-payload classes of the same name are
        // separate entries (consumers apply their own merge).
        let local_idx = abc
            .instances
            .iter()
            .rposition(|inst| multiname_qname(pool, inst.name).as_deref() == Some(qname.as_str()));
        if let Some(local) = local_idx {
            let meta = &mut self.classes[base_idx + local].meta;
            harvest_class_meta(pool, abc, t, meta, true);
        }
    }
}

fn build_class(abc: &Abc, inst: &crate::model::Instance, cls: &crate::model::Class) -> ClassInfo {
    let pool = &abc.pool;
    let mut members: Vec<CatalogMember> = Vec::new();
    let mut member_details: Vec<CatalogMemberDetail> = Vec::new();
    let mut meta = CatalogClassMeta::default();
    let mut library_members: Vec<(String, super::CatalogLibraryMember)> = Vec::new();
    let mut instance_members: Vec<(String, super::CatalogLibraryMember)> = Vec::new();
    let mut static_members: Vec<(String, super::CatalogLibraryMember)> = Vec::new();
    let mut member_returns: Vec<(String, String)> = Vec::new();
    let mut interface_members: Vec<String> = Vec::new();
    let mut skin_parts: Vec<(String, bool)> = Vec::new();
    for (is_static, traits) in [(false, &inst.traits), (true, &cls.traits)] {
        for t in traits {
            harvest_class_meta(pool, abc, t, &mut meta, false);
            if !is_static {
                if let Some(local) = multiname_local(pool, t.name)
                    && !interface_members.contains(&local)
                {
                    interface_members.push(local);
                }
                if matches!(t.tag(), Some(TraitTag::Slot | TraitTag::Getter))
                    && let Some(required) = skin_part_required(pool, abc, t)
                    && let Some(local) = multiname_local(pool, t.name)
                    && !skin_parts.iter().any(|(n, _)| *n == local)
                {
                    skin_parts.push((local, required));
                }
                if let Some((local, ret)) = declared_return(pool, abc, t) {
                    member_returns.push((local, ret));
                }
            }
            if let Some((local, member)) = declared_member(pool, abc, t) {
                insert_library_member(&mut library_members, local.clone(), &member);
                let split = if is_static {
                    &mut static_members
                } else {
                    &mut instance_members
                };
                insert_library_member(split, local, &member);
            }
            let Some(name) = multiname_name(pool, t.name) else {
                continue;
            };
            let (param_types, value_type, is_method_trait) = trait_sig_types(pool, abc, t);
            merge_trait_detail(
                &mut member_details,
                &name,
                trait_namespaces(pool, t.name),
                t,
                is_static,
                param_types,
                value_type,
                is_method_trait,
            );
            let info = member_info(pool, abc, name, t, is_static);
            if let Some(existing) = members.iter_mut().find(|m| m.name == info.name) {
                merge_member(existing, &info);
            } else {
                members.push(info);
            }
        }
    }
    // Raw flattened candidates (consumers dedup where their
    // historical harvest did; member_tables keeps duplicates).
    let mut interface_candidates: Vec<String> = Vec::new();
    for iface in &inst.interfaces {
        interface_candidates.extend(multiname_candidates(pool, *iface));
    }
    ClassInfo {
        qname: multiname_qname(pool, inst.name),
        qname_swc: dotted_multiname(pool, inst.name),
        base: multiname_qname(pool, inst.super_name),
        base_swc: dotted_multiname(pool, inst.super_name),
        interfaces: inst
            .interfaces
            .iter()
            .filter_map(|i| multiname_qname(pool, *i))
            .collect(),
        interface_candidates,
        is_interface: inst.is_interface(),
        is_final: inst.is_final(),
        is_dynamic: !inst.is_sealed(),
        members,
        member_details,
        meta,
        skin_parts,
        library_members,
        member_returns,
        interface_members,
        instance_members,
        static_members,
    }
}

fn is_namespace_kind(kind: u8) -> bool {
    matches!(
        kind,
        C_NAMESPACE
            | crate::constant_pool::C_PRIVATE_NS
            | crate::constant_pool::C_PACKAGE_NS
            | crate::constant_pool::C_PACKAGE_INTERNAL_NS
            | crate::constant_pool::C_PROTECTED_NS
            | crate::constant_pool::C_EXPLICIT_NS
            | crate::constant_pool::C_STATIC_PROTECTED_NS
    )
}
