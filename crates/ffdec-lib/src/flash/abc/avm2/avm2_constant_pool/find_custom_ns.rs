// SPDX-License-Identifier: LGPL-3.0-or-later
//! Custom-namespace resolution ports (split of
//! `name_resolution`): Java
//! `ABC.findCustomNsOfMultiname` plus its
//! `findScriptOrGlobalNamespace` /
//! `findScriptPrivateNamespace` / `findClassNamespace`
//! helpers, over the in-tree ABC traits, including the
//! `ABC.nsValueToName` namespace-map fallback (script
//! namespace traits by value URI, then the built-in
//! proxy/builtin URIs); the multi-ABC parent walk of
//! `AbcIndexing.nsValueToName` stays a stand-in (this
//! crate resolves within one ABC).

use std::collections::HashSet;

use crate::graph::dotted_chain::DottedChain;

use super::Avm2ConstantPool;
use super::name_resolution::{
    KIND_NAMESPACE, KIND_PACKAGE_INTERNAL, KIND_PRIVATE, trait_is_namespace,
};

impl Avm2ConstantPool {
    fn find_script_private_namespace(
        &self,
        value_str: &str,
        script_index: i32,
    ) -> Option<DottedChain> {
        let abc = self.abc();
        let script = usize::try_from(script_index)
            .ok()
            .and_then(|idx| abc.scripts.get(idx))?;
        for trait_ in &script.traits {
            if trait_is_namespace(trait_) {
                let trait_name = i32::try_from(trait_.name).unwrap_or(i32::MAX);
                if self.multiname_simple_namespace_kind(trait_name) == KIND_PRIVATE {
                    let ns_index = i32::try_from(trait_.value).unwrap_or(i32::MAX);
                    if value_str == self.namespace_name(ns_index).to_raw_string() {
                        let used: HashSet<String> = HashSet::new();
                        return Some(
                            self.multiname_get_name_with_namespace(trait_name, &used, true),
                        );
                    }
                }
            }
        }
        None
    }

    fn find_script_or_global_namespace(
        &self,
        index: i32,
        script_index: i32,
    ) -> Option<DottedChain> {
        let nskind = self.multiname_simple_namespace_kind(index);
        if nskind != KIND_NAMESPACE && nskind != KIND_PACKAGE_INTERNAL {
            return None;
        }
        let name = self.multiname_simple_namespace_name(index)?.to_raw_string();
        if name == "http://adobe.com/AS3/2006/builtin" {
            return Some(DottedChain::parse_no_suffix(Some("AS3")));
        }
        let local = self.find_script_private_namespace(&name, script_index);
        local.or_else(|| self.ns_value_to_name(&name))
    }

    /// Java `ABC.nsValueToName`: the namespace map built
    /// from every script's non-private namespace traits
    /// (value URI to trait name chain), then the built-in
    /// proxy/builtin URIs; `None` where Java returns the
    /// empty chain.
    fn ns_value_to_name(&self, value_str: &str) -> Option<DottedChain> {
        let abc = self.abc();
        for script in &abc.scripts {
            for trait_ in &script.traits {
                if trait_is_namespace(trait_) {
                    let trait_name = i32::try_from(trait_.name).unwrap_or(i32::MAX);
                    if self.multiname_simple_namespace_kind(trait_name) != KIND_PRIVATE {
                        let ns_index = i32::try_from(trait_.value).unwrap_or(i32::MAX);
                        if value_str == self.namespace_name(ns_index).to_raw_string() {
                            let used: HashSet<String> = HashSet::new();
                            return Some(
                                self.multiname_get_name_with_namespace(trait_name, &used, true),
                            );
                        }
                    }
                }
            }
        }
        match value_str {
            "http://www.adobe.com/2006/actionscript/flash/proxy" => Some(
                DottedChain::parse_no_suffix(Some("flash.utils.flash_proxy")),
            ),
            "http://adobe.com/AS3/2006/builtin" => Some(DottedChain::parse_no_suffix(Some("-"))),
            _ => None,
        }
    }

    /// Custom namespace of a namespace pool entry (Java
    /// `ABC.findCustomNsOfNamespace`).
    #[must_use]
    pub fn find_custom_ns_of_namespace(
        &self,
        link_ns_index: i32,
        script_index: i32,
    ) -> Option<DottedChain> {
        let kind = self.namespace_kind(link_ns_index);
        if kind != KIND_NAMESPACE && kind != KIND_PACKAGE_INTERNAL {
            return None;
        }
        let name = self.namespace_raw_name(link_ns_index);
        if name == "http://adobe.com/AS3/2006/builtin" {
            return Some(DottedChain::parse_no_suffix(Some("AS3")));
        }
        self.find_script_private_namespace(&name, script_index)
            .or_else(|| self.ns_value_to_name(&name))
    }

    fn find_class_namespace(&self, uri: &str, class_index: i32) -> Option<DottedChain> {
        let abc = self.abc();
        let class_idx = usize::try_from(class_index).ok()?;
        let class = abc.classes.get(class_idx)?;
        let instance = abc.instances.get(class_idx)?;
        for trait_ in class.traits.iter().chain(instance.traits.iter()) {
            if trait_is_namespace(trait_) {
                let ns_index = i32::try_from(trait_.value).unwrap_or(i32::MAX);
                if uri == self.namespace_name(ns_index).to_raw_string() {
                    let trait_name = i32::try_from(trait_.name).unwrap_or(i32::MAX);
                    let used: HashSet<String> = HashSet::new();
                    let text = self.multiname_get_name(trait_name, &used, &[], true, true);
                    return Some(DottedChain::parse_with_suffix(Some(&text)));
                }
            }
        }
        None
    }

    /// Custom namespace of a multiname (Java
    /// `ABC.findCustomNsOfMultiname`).
    #[must_use]
    pub fn find_custom_ns_of_multiname(
        &self,
        index: i32,
        class_index: i32,
        script_index: i32,
    ) -> Option<DottedChain> {
        let resolved = self.find_script_or_global_namespace(index, script_index);
        if resolved.as_ref().is_some_and(|chain| !chain.is_empty())
            || self.multiname_simple_namespace_kind(index) != KIND_NAMESPACE
        {
            return resolved;
        }
        let Some(simple_name) = self.multiname_simple_namespace_name(index) else {
            return resolved;
        };
        let uri = simple_name.to_raw_string();
        let local = self.find_class_namespace(&uri, class_index);
        local.or(resolved)
    }
}
