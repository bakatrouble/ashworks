// SPDX-License-Identifier: LGPL-3.0-or-later
//! Multiname-to-type conversion for `AbcIndexing`
//! (Java static `multinameToType` plus the private
//! trait-type helpers; split of `types` for the
//! layout limit — see `super` module doc).

use std::collections::HashSet;

use ash_abc_core::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;

use super::types::{KIND_PRIVATE, TypeRef};

/// Cyclic-typename check (Java
/// `Multiname.checkCyclicTypeNameSub`,
/// Multiname.java:358-379; the per-index flag
/// Java maintains on decode is recomputed with a
/// fresh visited set, matching
/// `checkTypeNameCyclic`'s call shape). The
/// visited set is shared across the qname/params
/// recursion and never pruned (upstream quirk
/// preserved).
#[must_use]
pub fn is_cyclic_type_name(pool: &Avm2ConstantPool, name_index: i32) -> bool {
    fn check_sub(pool: &Avm2ConstantPool, name_index: i32, visited: &mut HashSet<i32>) -> bool {
        use ash_abc_core::constant_pool::Multiname;

        if name_index >= pool.get_multiname_count() {
            return false;
        }
        let Some(multiname) = pool.get_multiname(name_index) else {
            return false;
        };
        if let Multiname::TypeName { name, params } = multiname {
            if visited.contains(&name_index) {
                return true;
            }
            visited.insert(name_index);
            let qname_index = i32::try_from(*name).unwrap_or(0);
            if check_sub(pool, qname_index, visited) {
                return true;
            }
            for param in params {
                let param_index = i32::try_from(*param).unwrap_or(0);
                if check_sub(pool, param_index, visited) {
                    return true;
                }
            }
        }
        false
    }

    check_sub(pool, name_index, &mut HashSet::new())
}

/// Multiname to type (Java
/// `AbcIndexing.multinameToType`,
/// AbcIndexing.java:1048-1079); `None` = Java
/// `null` (cyclic typename or a null base/param
/// result). An out-of-range index also yields
/// `None` (Java dereferences the null multiname
/// there; the port guards instead).
#[must_use]
#[expect(
    clippy::implicit_hasher,
    reason = "Java Set<String> usedDeobfuscations is the port HashSet"
)]
pub fn multiname_to_type(
    pool: &Avm2ConstantPool,
    used_deobfuscations: &HashSet<String>,
    m_index: i32,
) -> Option<TypeRef> {
    use ash_abc_core::constant_pool::Multiname;

    let _ = used_deobfuscations;
    if m_index == 0 {
        return Some(TypeRef::Unbounded);
    }
    let multiname = pool.get_multiname(m_index)?;
    if is_cyclic_type_name(pool, m_index) {
        return None;
    }
    if let Multiname::TypeName { name, params } = multiname {
        let qname_index = i32::try_from(*name).unwrap_or(0);
        let obj = multiname_to_type(pool, used_deobfuscations, qname_index)?;
        let mut param_types = Vec::with_capacity(params.len());
        for param in params {
            let param_index = i32::try_from(*param).unwrap_or(0);
            let resolved = multiname_to_type(pool, used_deobfuscations, param_index)?;
            // Java replaces the param-0 result with a null item
            // after recursing (AbcIndexing.java:1067-1069).
            param_types.push(if param_index == 0 {
                TypeRef::Null
            } else {
                resolved
            });
        }
        return Some(TypeRef::ApplyType {
            base: Box::new(obj),
            params: param_types,
        });
    }
    let ns_index = pool.multiname_namespace_index(m_index);
    if ns_index != 0 && pool.namespace_kind(ns_index) == KIND_PRIVATE {
        return Some(TypeRef::Private(u32::try_from(m_index).unwrap_or(u32::MAX)));
    }
    Some(TypeRef::Multiname(
        u32::try_from(m_index).unwrap_or(u32::MAX),
    ))
}

/// Trait return type (Java AbcIndexing
/// `getTraitReturnType`, AbcIndexing.java:1104-1131).
/// A cyclic declared type maps Java's `null` return
/// to `Unbounded` (documented adaptation; the
/// non-null Java type slots are preserved).
pub(crate) fn trait_return_type(pool: &Avm2ConstantPool, abc: &Abc, trait_: &Trait) -> TypeRef {
    let empty = HashSet::new();
    let method_type = |index: u32| {
        i32::try_from(index)
            .ok()
            .and_then(|index| multiname_to_type(pool, &empty, index))
    };
    let method = || {
        abc.methods
            .get(usize::try_from(trait_.method_info()).unwrap_or(usize::MAX))
    };
    match trait_.tag() {
        // TraitSlotConst
        0 | 6 => {
            if trait_.type_or_target == 0 {
                TypeRef::Unbounded
            } else {
                method_type(trait_.type_or_target).unwrap_or(TypeRef::Unbounded)
            }
        }
        // TraitMethodGetterSetter plain method and
        // TraitFunction both yield FUNCTION.
        1 | 5 => TypeRef::Function,
        // Getter: the method return type.
        2 => method().map_or(TypeRef::Unbounded, |method| {
            method_type(method.return_type).unwrap_or(TypeRef::Unbounded)
        }),
        // Setter: the first parameter type.
        3 => match method() {
            Some(method) if !method.params.is_empty() => {
                method_type(method.params[0]).unwrap_or(TypeRef::Unbounded)
            }
            _ => TypeRef::Unbounded,
        },
        _ => TypeRef::Unbounded,
    }
}

/// Trait call return type (Java
/// `getTraitCallReturnType`, AbcIndexing.java:1081-1102).
pub(crate) fn trait_call_return_type(
    pool: &Avm2ConstantPool,
    abc: &Abc,
    trait_: &Trait,
) -> TypeRef {
    let empty = HashSet::new();
    let method_ret = |trait_: &Trait| {
        abc.methods
            .get(usize::try_from(trait_.method_info()).unwrap_or(usize::MAX))
            .and_then(|method| {
                i32::try_from(method.return_type)
                    .ok()
                    .and_then(|index| multiname_to_type(pool, &empty, index))
            })
            .unwrap_or(TypeRef::Unbounded)
    };
    match trait_.tag() {
        // Plain method (getter/setter are unbounded
        // upstream) and function traits.
        1 | 5 => method_ret(trait_),
        _ => TypeRef::Unbounded,
    }
}
