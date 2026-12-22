// SPDX-License-Identifier: LGPL-3.0-or-later
//! Inherited slot/const shadow detection: instance traits
//! that redeclare an ancestor trait under the same QName
//! (Flash timeline-generated classes declare traits for
//! their timeline instances even when the authored base
//! class already declares them). AVM2 accepts the duplicate
//! slot traits, but ActionScript source cannot redeclare an
//! inherited var/const, so the redeclaration is omitted at
//! emission and references resolve to the inherited trait.

use std::collections::HashSet;

use ash_abc_core::structured::{Abc, Instance, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::avm2_constant_pool::KIND_PRIVATE;
use crate::flash::abc::types::convert_data::{ConvertData, TraitKey};
use crate::ir::Stmt;

/// QName key (namespace kind, namespace URI, local name) of a
/// QName-kind multiname; `None` for multinames without a single
/// namespace or with a private namespace (private traits are
/// class-scoped, so a same-named ancestor trait is a different
/// trait and never shadows).
fn multiname_qname_key(pool: &Avm2ConstantPool, multiname: u32) -> Option<(i32, String, String)> {
    let index = i32::try_from(multiname).ok()?;
    let ns_index = pool.multiname_namespace_index(index);
    if ns_index == 0 {
        return None;
    }
    let kind = pool.namespace_kind(ns_index);
    if kind == KIND_PRIVATE {
        return None;
    }
    Some((
        kind,
        pool.namespace_raw_name(ns_index),
        pool.multiname_get_name(index, &HashSet::new(), &[], false, true),
    ))
}

/// Whether an instance slot/const trait of `instance` shadows
/// an ancestor instance slot/const trait under the same QName
/// (see [`inherited_shadow_names`] for the emission rule).
#[must_use]
pub(crate) fn trait_shadows_ancestor(
    abc: &Abc,
    pool: &Avm2ConstantPool,
    instance: &Instance,
    trait_: &Trait,
) -> bool {
    type Key = (i32, String, String);
    let Some(trait_key) = multiname_qname_key(pool, trait_.name) else {
        return false;
    };
    if !matches!(trait_.tag(), 0 | 6) {
        return false;
    }
    // Ancestor instance slot/const QNames (consts keyed with
    // their default value for the equality arm).
    let mut by_name: std::collections::HashMap<Key, usize> = std::collections::HashMap::new();
    for (index, ancestor) in abc.instances.iter().enumerate() {
        if let Some(key) = multiname_qname_key(pool, ancestor.name) {
            by_name.entry(key).or_insert(index);
        }
    }
    // Ancestor slots keyed by QName with (nearest type, all
    // default values); consts keyed with their default value.
    let mut ancestor_slots: std::collections::HashMap<Key, (u32, Vec<(u32, u8)>)> =
        std::collections::HashMap::new();
    let mut ancestor_consts: HashSet<(Key, u32, u8)> = HashSet::new();
    let mut visited: HashSet<usize> = HashSet::new();
    let mut next = instance.super_name;
    while let Some(key) = multiname_qname_key(pool, next) {
        let Some(&index) = by_name.get(&key) else {
            break;
        };
        if !visited.insert(index) {
            break;
        }
        let Some(ancestor) = abc.instances.get(index) else {
            break;
        };
        for trait_ in &ancestor.traits {
            let Some(trait_key) = multiname_qname_key(pool, trait_.name) else {
                continue;
            };
            match trait_.tag() {
                0 => {
                    let entry = ancestor_slots
                        .entry(trait_key)
                        .or_insert((trait_.type_or_target, Vec::new()));
                    entry.1.push((trait_.value, trait_.value_kind));
                }
                6 => {
                    ancestor_consts.insert((trait_key, trait_.value, trait_.value_kind));
                }
                _ => {}
            }
        }
        next = ancestor.super_name;
    }
    match trait_.tag() {
        0 => {
            let Some((ancestor_type, values)) = ancestor_slots.get(&trait_key) else {
                return false;
            };
            if !values.contains(&(trait_.value, trait_.value_kind)) {
                return false;
            }
            if *ancestor_type == trait_.type_or_target {
                return true;
            }
            // Differing slot type: merge only when the subclass
            // declares no method besides its constructor (whose
            // name is the class local name), so nothing can use
            // the narrower subclass type.
            let class_plain = multiname_qname_key(pool, instance.name)
                .map_or_else(String::new, |(_, _, local)| local);
            !instance.traits.iter().any(|other| {
                matches!(other.tag(), 1..=3 | 5)
                    && pool.multiname_get_name(
                        i32::try_from(other.name).unwrap_or(0),
                        &HashSet::new(),
                        &[],
                        false,
                        true,
                    ) != class_plain
            })
        }
        6 => ancestor_consts.contains(&(trait_key, trait_.value, trait_.value_kind)),
        _ => false,
    }
}

/// Plain names of instance slot/const traits that redeclare an
/// ancestor trait (see [`trait_shadows_ancestor`]). Flash's
/// generated timeline classes declare traits for their
/// timeline instances even when the authored base class already
/// declares them (AVM2 accepts the duplicate slot traits, but
/// ActionScript source cannot redeclare an inherited var/const),
/// so the redeclaration is omitted and references resolve to
/// the inherited trait; a promoted subclass initializer is
/// reinserted into the constructor after `super()` (see
/// `constructor_stmt`).
#[must_use]
pub(crate) fn inherited_shadow_names(
    abc: &Abc,
    instance: &Instance,
    pool: &Avm2ConstantPool,
) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for trait_ in &instance.traits {
        if !trait_shadows_ancestor(abc, pool, instance, trait_) {
            continue;
        }
        let plain = pool.multiname_get_name(
            i32::try_from(trait_.name).unwrap_or(0),
            &HashSet::new(),
            &[],
            false,
            true,
        );
        // The ignore list matches by plain name (the existing
        // `traits_stmts` mechanism): only omit when the name is
        // unique in this class, so a same-named trait in another
        // namespace still emits.
        let unique = instance
            .traits
            .iter()
            .filter(|other| {
                pool.multiname_get_name(
                    i32::try_from(other.name).unwrap_or(0),
                    &HashSet::new(),
                    &[],
                    false,
                    true,
                ) == plain
            })
            .count()
            == 1;
        if unique && !names.contains(&plain) {
            names.push(plain);
        }
    }
    names
}

/// Insert `reinserts` right after the `super()` call in a
/// constructor body statement list (index 0 when absent).
pub(crate) fn insert_after_super_call(stmts: &mut Vec<Stmt>, reinserts: Vec<Stmt>) {
    let at = stmts
        .iter()
        .position(|stmt| {
            matches!(stmt, Stmt::Expr(e) if matches!(e.kind, crate::ir::ExprKind::SuperConstruct { .. }))
        })
        .map_or(0, |index| index + 1);
    for (offset, stmt) in reinserts.into_iter().enumerate() {
        stmts.insert(at + offset, stmt);
    }
}

/// Original assignment statements for shadowed traits with a
/// promoted initializer, in trait order (the declaration is
/// omitted, so the subclass initializer must stay in the
/// constructor body after `super()`).
#[must_use]
pub(crate) fn shadow_reinsert_stmts(
    abc: &Abc,
    instance: &Instance,
    convert_data: &ConvertData,
    pool: &Avm2ConstantPool,
) -> Vec<Stmt> {
    let mut out: Vec<Stmt> = Vec::new();
    for trait_ in &instance.traits {
        if trait_shadows_ancestor(abc, pool, instance, trait_)
            && let Some(assigned) = convert_data.assigned_value(&TraitKey::of(trait_))
            && let Some(command) = &assigned.command
        {
            out.push(command.clone());
        }
    }
    out
}
