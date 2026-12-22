// SPDX-License-Identifier: LGPL-3.0-or-later
//! Multiname display-name ports (split of
//! `name_resolution` at the `Multiname.getName*` seam):
//! Java `Multiname.getName` /
//! `getNameAndCustomNamespace` / `getNameWithNamespace` /
//! `typeNameToStr` onto the in-tree pool data. See
//! `name_resolution` for the stand-in list shared by
//! both parts.

use std::collections::HashSet;

use ash_abc_core::constant_pool::Multiname;

use crate::graph::dotted_chain::DottedChain;

use super::Avm2ConstantPool;
use super::name_resolution::{
    KIND_NAMESPACE, KIND_PACKAGE, KIND_PACKAGE_INTERNAL, printable_identifier,
};

impl Avm2ConstantPool {
    fn type_name_to_str<S: std::hash::BuildHasher + Clone>(
        &self,
        qname_index: i32,
        params: &[u32],
        used_deobfuscations: &HashSet<String, S>,
        fully_qualified_names: &[DottedChain],
        dont_deobfuscate: bool,
        with_suffix: bool,
    ) -> String {
        // Java guards re-entrant cycles with a `cyclic`
        // flag on the FFDec multiname; the in-tree data
        // has no such flag (see module doc).
        let mut ret = self.multiname_get_name(
            qname_index,
            used_deobfuscations,
            fully_qualified_names,
            dont_deobfuscate,
            with_suffix,
        );
        if !params.is_empty() {
            ret.push_str(".<");
            for (i, param) in params.iter().enumerate() {
                if i > 0 {
                    ret.push(',');
                }
                if *param == 0 {
                    ret.push('*');
                } else {
                    ret.push_str(&self.multiname_get_name(
                        i32::try_from(*param).unwrap_or(i32::MAX),
                        used_deobfuscations,
                        fully_qualified_names,
                        dont_deobfuscate,
                        with_suffix,
                    ));
                }
            }
            ret.push('>');
        }
        ret
    }

    /// Multiname display name (Java `Multiname.getName`).
    /// `fully_qualified_names` empty corresponds to Java
    /// null/empty checks; `used_deobfuscations` is threaded
    /// for signature fidelity (identity stand-in).
    #[must_use]
    pub fn multiname_get_name<S: std::hash::BuildHasher + Clone>(
        &self,
        index: i32,
        used_deobfuscations: &HashSet<String, S>,
        fully_qualified_names: &[DottedChain],
        dont_deobfuscate: bool,
        with_suffix: bool,
    ) -> String {
        let Some(multiname) = self.get_multiname(index) else {
            return String::new();
        };
        if let Multiname::TypeName { name, params } = multiname {
            let qname_index = i32::try_from(*name).unwrap_or(i32::MAX);
            return self.type_name_to_str(
                qname_index,
                params,
                used_deobfuscations,
                fully_qualified_names,
                dont_deobfuscate,
                with_suffix,
            );
        }
        let name_index = self.multiname_name_index_or_minus_one(index);
        if name_index == -1 {
            return String::new();
        }
        if name_index == 0 {
            return if self.multiname_is_attribute(index) {
                "@*".to_string()
            } else {
                "*".to_string()
            };
        }
        let name = self.get_string(name_index);
        let mut ns = self.multiname_namespace(index);
        if ns.is_none() {
            let set_index = self.multiname_namespace_set_index(index);
            let set = self.namespace_set(set_index);
            if set.len() == 1 {
                let ns_index = i32::try_from(set[0]).unwrap_or(i32::MAX);
                ns = Some((
                    self.namespace_kind(ns_index),
                    self.namespace_name_index(ns_index),
                ));
            }
        }
        let is_public =
            ns.is_some_and(|(kind, _)| kind == KIND_PACKAGE || kind == KIND_PACKAGE_INTERNAL);
        if is_public
            && fully_qualified_names
                .iter()
                .any(|qualified| *qualified == DottedChain::parse_with_suffix(Some(&name)))
        {
            let chain =
                self.multiname_get_name_with_namespace(index, used_deobfuscations, with_suffix);
            // Java: dontDeobfuscate ? toRawString:
            // toPrintableString(used, swf, true)
            // (Multiname.java:705). Documented deviation
            // (6e-95): the adapter carries no SWF (None);
            // the used set is cloned for the &mut print
            // (tracking writes discarded).
            if dont_deobfuscate {
                return chain.to_raw_string();
            }
            let mut used = used_deobfuscations.clone();
            return chain.to_printable_string(&mut used, None, true);
        }
        let mut ret = String::new();
        if self.multiname_is_attribute(index) {
            ret.push('@');
        }
        if dont_deobfuscate {
            ret.push_str(&name);
        } else {
            ret.push_str(&printable_identifier(&name));
        }
        if with_suffix {
            ret.push_str(&self.multiname_namespace_suffix(index));
        }
        ret
    }

    /// Multiname name with its custom namespace resolved
    /// (Java `getNameAndCustomNamespace`): returns the
    /// display name plus the custom-namespace reference
    /// value Java writes through `customNamespaceRef`.
    #[must_use]
    pub fn multiname_get_name_and_custom_namespace<S: std::hash::BuildHasher + Clone>(
        &self,
        index: i32,
        used_deobfuscations: &HashSet<String, S>,
        fully_qualified_names: &[DottedChain],
        dont_deobfuscate: bool,
        with_suffix: bool,
        script_index: i32,
    ) -> (String, Option<DottedChain>) {
        let Some(multiname) = self.get_multiname(index) else {
            return (String::new(), None);
        };
        if let Multiname::TypeName { name, params } = multiname {
            let qname_index = i32::try_from(*name).unwrap_or(i32::MAX);
            return (
                self.type_name_to_str(
                    qname_index,
                    params,
                    used_deobfuscations,
                    fully_qualified_names,
                    dont_deobfuscate,
                    with_suffix,
                ),
                None,
            );
        }
        let name_index = self.multiname_name_index_or_minus_one(index);
        if name_index == -1 {
            return (String::new(), None);
        }
        if name_index == 0 {
            let star = if self.multiname_is_attribute(index) {
                "@*".to_string()
            } else {
                "*".to_string()
            };
            return (star, None);
        }
        let name = self.get_string(name_index);
        let nskind = self.multiname_simple_namespace_kind(index);
        let mut custom_ns: Option<DottedChain> = None;
        if (nskind == KIND_NAMESPACE || nskind == KIND_PACKAGE_INTERNAL)
            && let Some(dc) = self.find_custom_ns_of_multiname(index, -1, script_index)
        {
            let ns_name = dc.get_last().to_string();
            // Java: identifier = dontDeobfuscate ? nsname:
            // printIdentifier(nsname) (identity stand-in).
            if ns_name != "AS3" && !ns_name.is_empty() {
                custom_ns = Some(dc);
            }
        }
        if nskind == KIND_PACKAGE
            && fully_qualified_names
                .iter()
                .any(|qualified| *qualified == DottedChain::parse_with_suffix(Some(&name)))
        {
            let chain =
                self.multiname_get_name_with_namespace(index, used_deobfuscations, with_suffix);
            let rendered = if dont_deobfuscate {
                chain.to_raw_string()
            } else {
                let mut used = used_deobfuscations.clone();
                chain.to_printable_string(&mut used, None, true)
            };
            return (rendered, custom_ns);
        }
        let mut ret = String::new();
        if self.multiname_is_attribute(index) {
            ret.push('@');
        }
        if dont_deobfuscate {
            ret.push_str(&name);
        } else {
            ret.push_str(&printable_identifier(&name));
        }
        if with_suffix {
            ret.push_str(&self.multiname_namespace_suffix(index));
        }
        (ret, custom_ns)
    }

    /// Multiname name with namespace as a chain (Java
    /// `getNameWithNamespace`; the Java result cache is
    /// skipped — see module doc).
    #[must_use]
    pub fn multiname_get_name_with_namespace<S: std::hash::BuildHasher + Clone>(
        &self,
        index: i32,
        used_deobfuscations: &HashSet<String, S>,
        with_suffix: bool,
    ) -> DottedChain {
        let mut ns_name = self.multiname_simple_namespace_name(index);
        if ns_name.is_none() {
            let mut ns = self.multiname_namespace(index);
            if ns.is_none() {
                let set_index = self.multiname_namespace_set_index(index);
                let set = self.namespace_set(set_index);
                if set.len() == 1 {
                    let ns_index = i32::try_from(set[0]).unwrap_or(i32::MAX);
                    ns = Some((
                        self.namespace_kind(ns_index),
                        self.namespace_name_index(ns_index),
                    ));
                }
            }
            if let Some((_, name_index)) = ns {
                // Java: ns.getName(constants) — the chain
                // for the namespace name index.
                ns_name = Some(self.namespace_name_by_name_index(name_index));
            }
        }
        let name = self.multiname_get_name(index, used_deobfuscations, &[], true, false);
        let suffix = if with_suffix {
            self.multiname_namespace_suffix(index)
        } else {
            String::new()
        };
        match ns_name {
            Some(ns_chain) => ns_chain.add(false, &name, &suffix),
            None => DottedChain::from_attributed(&[false], &[&name], &[&suffix]),
        }
    }
}
