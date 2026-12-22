// SPDX-License-Identifier: LGPL-3.0-or-later
//! Usage collection for the rename pass (Java
//! `ABC.getStringUsages` `ABC.java:503-530`,
//! `getStringUsageTypes` :539-620).

use std::collections::{HashMap, HashSet};

use ash_abc_core::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::generated::definition_table::DAT_STRING_INDEX;

use super::pool_rename::mn_name_index;

/// Value kind `CONSTANT_Utf8` (Java
/// `ValueKind.java:53`).
const VC_UTF8: u8 = 1;

/// Literal string usages (Java `getStringUsages`,
/// `ABC.java:503-530`).
pub(super) fn collect_string_usages(abc: &Abc) -> HashSet<u32> {
    fn trait_usages(
        abc: &Abc,
        traits: &[Trait],
        ret: &mut HashSet<u32>,
        visited: &mut HashSet<usize>,
    ) {
        for tr in traits {
            match tr.tag() {
                4 => {
                    let ci = usize::try_from(tr.type_or_target).unwrap_or(usize::MAX);
                    if visited.insert(ci) {
                        if let Some(instance) = abc.instances.get(ci) {
                            trait_usages(abc, &instance.traits, ret, visited);
                        }
                        if let Some(class) = abc.classes.get(ci) {
                            trait_usages(abc, &class.traits, ret, visited);
                        }
                    }
                }
                0 | 6 if tr.value_kind == VC_UTF8 && tr.value != 0 => {
                    ret.insert(tr.value);
                }
                _ => {}
            }
        }
    }
    let mut ret: HashSet<u32> = HashSet::new();
    let mut visited = HashSet::new();
    for script in &abc.scripts {
        trait_usages(abc, &script.traits, &mut ret, &mut visited);
    }
    for method in &abc.methods {
        if method.flags & 8 != 0 {
            for &(value, kind) in &method.optional {
                if kind == VC_UTF8 {
                    ret.insert(value);
                }
            }
        }
    }
    for body in &abc.bodies {
        trait_usages(abc, &body.traits, &mut ret, &mut visited);
        let decoded = Avm2Code::from_code_bytes(&body.code, Some(body));
        for ins in &decoded.code {
            for (pos, operand_kind) in ins.definition.operands.iter().enumerate() {
                if *operand_kind == DAT_STRING_INDEX
                    && let Some(&operand) = ins.operands.get(pos)
                    && operand > 0
                {
                    ret.insert(u32::try_from(operand).unwrap_or(0));
                }
            }
        }
    }
    ret
}

/// Usage types (Java `getStringUsageTypes`,
/// `ABC.java:539-620`): `class` wins conflicts,
/// else `name` (:543-547).
#[expect(
    clippy::too_many_lines,
    reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
)]
pub(super) fn collect_usage_types(abc: &Abc) -> HashMap<u32, String> {
    fn set_type(ret: &mut HashMap<u32, String>, index: u32, usage: &str) {
        if index == 0 {
            return;
        }
        match ret.get(&index) {
            None => {
                ret.insert(index, usage.to_string());
            }
            Some(existing) if usage != "name" && existing != usage => {
                let winner = if usage == "class" || existing == "class" {
                    "class"
                } else {
                    "name"
                };
                ret.insert(index, winner.to_string());
            }
            _ => {}
        }
    }
    fn mn_name(abc: &Abc, mn_index: u32) -> u32 {
        abc.pool
            .multinames
            .get(usize::try_from(mn_index).unwrap_or(usize::MAX))
            .map_or(0, mn_name_index)
    }
    fn walk(
        abc: &Abc,
        traits: &[Trait],
        ret: &mut HashMap<u32, String>,
        visited_classes: &mut HashSet<usize>,
        visited_bodies: &mut HashSet<usize>,
    ) {
        for tr in traits {
            let str_index = mn_name(abc, tr.name);
            let usage_type = match tr.tag() {
                4 => {
                    let ci = usize::try_from(tr.type_or_target).unwrap_or(usize::MAX);
                    if visited_classes.insert(ci) {
                        if let Some(class) = abc.classes.get(ci) {
                            walk(abc, &class.traits, ret, visited_classes, visited_bodies);
                        }
                        if let Some(instance) = abc.instances.get(ci) {
                            walk(abc, &instance.traits, ret, visited_classes, visited_bodies);
                            set_type(ret, mn_name(abc, instance.name), "class");
                            set_type(ret, mn_name(abc, instance.super_name), "class");
                            for &iface in &instance.interfaces {
                                set_type(ret, mn_name(abc, iface), "class");
                            }
                        }
                    }
                    "class"
                }
                1..=3 => {
                    walk_body(abc, tr.method_info(), ret, visited_classes, visited_bodies);
                    "method"
                }
                5 => {
                    walk_body(abc, tr.method_info(), ret, visited_classes, visited_bodies);
                    "function"
                }
                0 => "var",
                6 => "const",
                _ => "",
            };
            set_type(ret, str_index, usage_type);
        }
    }
    fn walk_body(
        abc: &Abc,
        method_index: u32,
        ret: &mut HashMap<u32, String>,
        visited_classes: &mut HashSet<usize>,
        visited_bodies: &mut HashSet<usize>,
    ) {
        let Some(pos) = abc
            .bodies
            .iter()
            .position(|body| body.method == method_index)
        else {
            return;
        };
        if visited_bodies.insert(pos) {
            walk(
                abc,
                &abc.bodies[pos].traits,
                ret,
                visited_classes,
                visited_bodies,
            );
        }
    }
    let mut ret: HashMap<u32, String> = HashMap::new();
    let mut visited_classes = HashSet::new();
    let mut visited_bodies = HashSet::new();
    for script in &abc.scripts {
        walk(
            abc,
            &script.traits,
            &mut ret,
            &mut visited_classes,
            &mut visited_bodies,
        );
    }
    ret
}
