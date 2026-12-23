// SPDX-License-Identifier: LGPL-3.0-or-later
//! ABC namespace helpers for the dependency
//! parser (split for the layout limit; see
//! `super` module doc).

use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, Trait};

use crate::dotted_chain::DottedChain;
use crate::graph::avm2_constant_pool::Avm2ConstantPool;
use crate::graph::avm2_constant_pool::{KIND_PACKAGE, KIND_PACKAGE_INTERNAL};
use crate::graph::value_kind::is_namespace_value_kind;

const KIND_PRIVATE: i32 = 5;

/// `flash.utils.flash_proxy` chain (Java
/// `AVM2Deobfuscation.FLASH_PROXY`).
#[must_use]
pub fn builtin_flash_proxy() -> DottedChain {
    DottedChain::from_parts(&["flash", "utils", "flash_proxy"])
}

/// `-` chain (Java `AVM2Deobfuscation.BUILTIN`).
#[must_use]
pub fn builtin_ns_chain() -> DottedChain {
    DottedChain::from_parts(&["-"])
}

/// Built-in namespace value mapping (Java
/// `AVM2Deobfuscation.builtInNs`).
#[must_use]
pub fn builtin_ns(value: &str) -> Option<DottedChain> {
    match value {
        "http://www.adobe.com/2006/actionscript/flash/proxy" => Some(builtin_flash_proxy()),
        "http://adobe.com/AS3/2006/builtin" => Some(builtin_ns_chain()),
        _ => None,
    }
}

fn is_namespace_slotconst(trait_: &Trait) -> bool {
    (trait_.tag() == 0 || trait_.tag() == 6)
        && trait_.value_kind != 0
        && is_namespace_value_kind(trait_.value_kind)
}

/// Script trait slotconst declaring a
/// namespace value (Java
/// `TraitSlotConst.isNamespace`).
#[must_use]
pub fn trait_is_namespace(trait_: &Trait) -> bool {
    is_namespace_slotconst(trait_)
}

/// Namespace map name for an ABC (Java
/// `ABC.nsValueToName` minus the cached map).
#[must_use]
pub fn abc_ns_value_to_name(abc: &Rc<Abc>, value: &str) -> DottedChain {
    let pool = Avm2ConstantPool::new(abc.clone());
    for script in &abc.scripts {
        for trait_ in &script.traits {
            if !is_namespace_slotconst(trait_) {
                continue;
            }
            let name_idx = i32::try_from(trait_.name).unwrap_or(0);
            if pool.multiname_simple_namespace_kind(name_idx) == KIND_PRIVATE {
                continue;
            }
            let key = pool
                .namespace_name(i32::try_from(trait_.value).unwrap_or(0))
                .to_raw_string();
            if key == value {
                return pool.multiname_get_name_with_namespace(name_idx, &HashSet::new(), true);
            }
        }
    }
    builtin_ns(value).unwrap_or_else(DottedChain::empty)
}

/// File-private namespace alias in a script
/// (Java `ABC.findScriptPrivateNamespace`).
#[must_use]
pub fn find_script_private_namespace(
    abc: &Rc<Abc>,
    value: &str,
    script_index: i32,
) -> Option<DottedChain> {
    let script = abc.scripts.get(usize::try_from(script_index).ok()?)?;
    let pool = Avm2ConstantPool::new(abc.clone());
    for trait_ in &script.traits {
        if !is_namespace_slotconst(trait_) {
            continue;
        }
        let name_idx = i32::try_from(trait_.name).unwrap_or(0);
        if pool.multiname_simple_namespace_kind(name_idx) != KIND_PRIVATE {
            continue;
        }
        let raw = pool
            .namespace_name(i32::try_from(trait_.value).unwrap_or(0))
            .to_raw_string();
        if raw == value {
            return Some(pool.multiname_get_name_with_namespace(name_idx, &HashSet::new(), true));
        }
    }
    None
}

/// Namespace declaration on a class (Java
/// `ABC.findClassNamespace`).
#[must_use]
pub fn find_class_namespace(abc: &Rc<Abc>, uri: &str, class_index: i32) -> Option<DottedChain> {
    let class_pos = usize::try_from(class_index).ok()?;
    let class = abc.classes.get(class_pos)?;
    let instance = abc.instances.get(class_pos)?;
    let pool = Avm2ConstantPool::new(abc.clone());
    for trait_ in class.traits.iter().chain(&instance.traits) {
        if !is_namespace_slotconst(trait_) {
            continue;
        }
        let raw = pool
            .namespace_name(i32::try_from(trait_.value).unwrap_or(0))
            .to_raw_string();
        if raw == uri {
            let name = pool.multiname_get_name(
                i32::try_from(trait_.name).unwrap_or(0),
                &HashSet::new(),
                &[],
                true,
                true,
            );
            return Some(DottedChain::parse_with_suffix(Some(&name)));
        }
    }
    None
}

/// Method body by method index, shared (Java
/// `ScriptInfo` body lookup).
#[must_use]
pub fn find_body_rc(
    abc: &Rc<Abc>,
    method_index: u32,
) -> Option<Rc<ash_abc_core::structured::MethodBody>> {
    abc.bodies
        .iter()
        .find(|body| body.method == method_index)
        .map(|body| Rc::new(body.clone()))
}

/// Simple namespace kind of a trait name (Java
/// `getSimpleKind` core).
#[must_use]
pub fn simple_kind(pool: &Avm2ConstantPool, trait_: &Trait) -> i32 {
    pool.multiname_simple_namespace_kind(i32::try_from(trait_.name).unwrap_or(0))
}

/// Whether a kind is a package kind.
#[must_use]
pub fn is_package_kind(kind: i32) -> bool {
    kind == KIND_PACKAGE || kind == KIND_PACKAGE_INTERNAL
}
