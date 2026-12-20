// SPDX-License-Identifier: LGPL-3.0-or-later
//! Trait-list and namespace-set scans for the
//! sloppy-ABC warnings (`super` holds the
//! warning types; `super::operands` covers
//! numeric slot operands).

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ash_abc_core::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;

use super::operands::scan_bodies;
use super::{SloppyWarning, SloppyWarningKind, plain_name};

/// Slot-bearing trait: carries a slot id
/// (tags slot/const/class/function).
fn is_slot_bearing(trait_: &Trait) -> bool {
    matches!(trait_.tag(), 0 | 4 | 5 | 6)
}

/// Runtime slot assignment over one trait list
/// (AVM2: explicit id kept; id 0 takes the
/// smallest free positive id in trait order).
/// Returns `resolved_id -> (trait_position, auto)`.
pub(crate) fn resolved_slots(traits: &[Trait]) -> HashMap<u32, (usize, bool)> {
    let mut used: HashSet<u32> = HashSet::new();
    let mut out: HashMap<u32, (usize, bool)> = HashMap::new();
    for (pos, trait_) in traits.iter().enumerate() {
        if !is_slot_bearing(trait_) {
            continue;
        }
        let (id, auto) = if trait_.slot_or_disp != 0 {
            (trait_.slot_or_disp, false)
        } else {
            let mut cand = 1_u32;
            while used.contains(&cand) {
                cand += 1;
            }
            (cand, true)
        };
        used.insert(id);
        out.entry(id).or_insert((pos, auto));
    }
    out
}

fn scan_trait_list(
    pool: &Avm2ConstantPool,
    abc_index: usize,
    class_name: Option<String>,
    where_: &str,
    traits: &[Trait],
    out: &mut Vec<SloppyWarning>,
) {
    let resolved = resolved_slots(traits);
    let mut explicit = 0_usize;
    let mut auto_count = 0_usize;
    for (pos, trait_) in traits.iter().enumerate() {
        if !is_slot_bearing(trait_) {
            continue;
        }
        let name = plain_name(pool, trait_.name);
        let shown = if name.is_empty() { "-" } else { &name };
        if trait_.slot_or_disp == 0 {
            auto_count += 1;
            let id = resolved
                .iter()
                .find_map(|(id, (p, _))| (*p == pos).then_some(*id))
                .unwrap_or(0);
            out.push(SloppyWarning {
                kind: SloppyWarningKind::AutoSlot,
                abc_index,
                class_name: class_name.clone(),
                context: format!("{where_} trait={shown} trait_index={pos} slot=auto:{id}"),
                detail: "slot trait has no explicit slot id (auto-assigned)".to_string(),
            });
        } else {
            explicit += 1;
        }
    }
    if explicit > 0 && auto_count > 0 {
        out.push(SloppyWarning {
            kind: SloppyWarningKind::MixedSlotLinkage,
            abc_index,
            class_name,
            context: format!("{where_} explicit={explicit} auto={auto_count}"),
            detail: "trait list mixes explicit and auto-assigned slot ids".to_string(),
        });
    }
}

fn scan_ns_sets(
    pool: &Avm2ConstantPool,
    abc: &Abc,
    abc_index: usize,
    out: &mut Vec<SloppyWarning>,
) {
    let _ = pool;
    // Multiname indices per ns_set (first 8 kept
    // for context; the rest summarized).
    let mut users: HashMap<u32, Vec<u32>> = HashMap::new();
    for (idx, mn) in abc.pool.multinames.iter().enumerate().skip(1) {
        let set_idx = match mn {
            ash_abc_core::constant_pool::Multiname::Multiname { ns_set, .. }
            | ash_abc_core::constant_pool::Multiname::MultinameA { ns_set, .. }
            | ash_abc_core::constant_pool::Multiname::MultinameL { ns_set }
            | ash_abc_core::constant_pool::Multiname::MultinameLA { ns_set } => *ns_set,
            _ => continue,
        };
        users
            .entry(set_idx)
            .or_default()
            .push(u32::try_from(idx).unwrap_or(0));
    }
    for (set_idx, entries) in abc.pool.ns_sets.iter().enumerate().skip(1) {
        let mut counts: HashMap<u32, usize> = HashMap::new();
        for entry in entries {
            *counts.entry(*entry).or_insert(0) += 1;
        }
        let mut repeated: Vec<u32> = counts
            .iter()
            .filter(|(_, count)| **count > 1)
            .map(|(ns, _)| *ns)
            .collect();
        repeated.sort_unstable();
        for ns in repeated {
            let using = users.get(&u32::try_from(set_idx).unwrap_or(0));
            let (shown, extra) = match using {
                Some(list) if list.len() > 8 => (
                    list[..8]
                        .iter()
                        .map(u32::to_string)
                        .collect::<Vec<_>>()
                        .join(","),
                    format!("+{}", list.len() - 8),
                ),
                Some(list) => (
                    list.iter()
                        .map(u32::to_string)
                        .collect::<Vec<_>>()
                        .join(","),
                    String::new(),
                ),
                None => (String::new(), String::new()),
            };
            out.push(SloppyWarning {
                kind: SloppyWarningKind::DuplicateNsSet,
                abc_index,
                class_name: None,
                context: format!(
                    "ns_set={set_idx} namespace={ns} count={} multinames={shown}{extra}",
                    counts[&ns]
                ),
                detail: "namespace set repeats one namespace entry".to_string(),
            });
        }
    }
}

/// Scan one ABC for sloppy structures.
#[must_use]
pub fn scan_abc(abc: &Abc, abc_index: usize) -> Vec<SloppyWarning> {
    let mut out = Vec::new();
    let pool = Avm2ConstantPool::new(Rc::new(abc.clone()));
    for (ci, inst) in abc.instances.iter().enumerate() {
        let class_name = plain_name(&pool, inst.name);
        let class_label = if class_name.is_empty() {
            None
        } else {
            Some(class_name)
        };
        scan_trait_list(
            &pool,
            abc_index,
            class_label.clone(),
            &format!("instance class={ci}"),
            &inst.traits,
            &mut out,
        );
        if let Some(class) = abc.classes.get(ci) {
            scan_trait_list(
                &pool,
                abc_index,
                class_label,
                &format!("static class={ci}"),
                &class.traits,
                &mut out,
            );
        }
    }
    for (si, script) in abc.scripts.iter().enumerate() {
        scan_trait_list(
            &pool,
            abc_index,
            None,
            &format!("script script={si}"),
            &script.traits,
            &mut out,
        );
    }
    for (bi, body) in abc.bodies.iter().enumerate() {
        scan_trait_list(
            &pool,
            abc_index,
            None,
            &format!("body method={} body={bi}", body.method),
            &body.traits,
            &mut out,
        );
    }
    scan_ns_sets(&pool, abc, abc_index, &mut out);
    scan_bodies(&pool, abc, abc_index, &mut out);
    out
}
