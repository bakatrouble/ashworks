// SPDX-License-Identifier: LGPL-3.0-or-later
//! Sloppy-ABC structural warnings (FLEX-228).
//!
//! AVM2 permits traits without explicit slot ids
//! (id 0 = auto-assigned by the runtime in trait
//! order), namespace sets with repeated entries,
//! and numeric `getslot`/`setslot` operands that
//! resolve only through that auto-assignment.
//! Such ABCs are runtime-valid, but the missing
//! explicit anchors make trait/slot association
//! fragile for tools. This scan reports those
//! shapes as structured warnings; it never
//! changes decompilation results (the CLI layers
//! aggregate counts / verbose lines on top).
//!
//! General structural rules only: nothing here
//! keys on class, file, or SWF names.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use abc::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;

/// Warning kind (stable CLI/report strings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SloppyWarningKind {
    /// Slot-bearing trait with slot id 0
    /// (auto-assigned by the runtime).
    AutoSlot,
    /// One trait list mixing explicit and
    /// auto-assigned slot ids.
    MixedSlotLinkage,
    /// A namespace set repeating one namespace
    /// pool index.
    DuplicateNsSet,
    /// `getslot`/`setslot` operand resolving to
    /// an auto-assigned slot.
    SlotOperandToAuto,
}

impl SloppyWarningKind {
    /// Stable kind string for reports.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AutoSlot => "auto-slot",
            Self::MixedSlotLinkage => "mixed-slot-linkage",
            Self::DuplicateNsSet => "duplicate-ns-set",
            Self::SlotOperandToAuto => "slot-operand-to-auto",
        }
    }
}

/// Resolved slot list: (slot id, trait name, auto).
type ResolvedSlotList = Vec<(u32, String, bool)>;

/// One structured warning instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SloppyWarning {
    /// Warning kind.
    pub kind: SloppyWarningKind,
    /// Index of the owning ABC within the SWF.
    pub abc_index: usize,
    /// Owning class plain name, when resolvable.
    pub class_name: Option<String>,
    /// Structural context (trait/multiname/method
    /// indices and names; generically resolved).
    pub context: String,
    /// Human-readable detail.
    pub detail: String,
}

impl SloppyWarning {
    /// One-line verbose rendering
    /// (`warning[<kind>]: abc=<i> class=<name|-> ...`).
    #[must_use]
    pub fn format_line(&self) -> String {
        let class = self.class_name.as_deref().filter(|n| !n.is_empty());
        format!(
            "warning[{}]: abc={} class={} {} {}",
            self.kind.as_str(),
            self.abc_index,
            class.unwrap_or("-"),
            self.context,
            self.detail
        )
    }
}

fn plain_name(pool: &Avm2ConstantPool, name_index: u32) -> String {
    pool.multiname_get_name(
        i32::try_from(name_index).unwrap_or(0),
        &HashSet::new(),
        &[],
        false,
        true,
    )
}

/// Slot-bearing trait: carries a slot id
/// (tags slot/const/class/function).
fn is_slot_bearing(trait_: &Trait) -> bool {
    matches!(trait_.tag(), 0 | 4 | 5 | 6)
}

/// Runtime slot assignment over one trait list
/// (AVM2: explicit id kept; id 0 takes the
/// smallest free positive id in trait order).
/// Returns `resolved_id -> (trait_position, auto)`.
fn resolved_slots(traits: &[Trait]) -> HashMap<u32, (usize, bool)> {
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
            abc::constant_pool::Multiname::Multiname { ns_set, .. }
            | abc::constant_pool::Multiname::MultinameA { ns_set, .. }
            | abc::constant_pool::Multiname::MultinameL { ns_set }
            | abc::constant_pool::Multiname::MultinameLA { ns_set } => *ns_set,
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

/// Method owner context for slot-operand
/// resolution: class index (instance traits)
/// and/or script index.
struct Owner {
    class_index: Option<usize>,
    script_index: Option<usize>,
}

fn scan_bodies(pool: &Avm2ConstantPool, abc: &Abc, abc_index: usize, out: &mut Vec<SloppyWarning>) {
    // method_info -> owner
    let mut owners: HashMap<u32, Owner> = HashMap::new();
    for (ci, inst) in abc.instances.iter().enumerate() {
        for trait_ in &inst.traits {
            if matches!(trait_.tag(), 1..=3 | 5) {
                owners.entry(trait_.method_info()).or_insert(Owner {
                    class_index: Some(ci),
                    script_index: None,
                });
            }
        }
        owners.entry(inst.init_method).or_insert(Owner {
            class_index: Some(ci),
            script_index: None,
        });
    }
    for (si, script) in abc.scripts.iter().enumerate() {
        owners.entry(script.init_method).or_insert(Owner {
            class_index: None,
            script_index: Some(si),
        });
    }
    for body in &abc.bodies {
        let owner = owners.get(&body.method);
        // Resolution contexts in priority order:
        // activation (body traits), then the
        // owning class instance traits, then
        // script (global) traits.
        let mut contexts: Vec<(String, ResolvedSlotList)> = Vec::new();
        let body_slots: ResolvedSlotList = resolved_slots(&body.traits)
            .into_iter()
            .map(|(id, (pos, auto))| (id, plain_name(pool, body.traits[pos].name), auto))
            .collect();
        contexts.push(("activation".to_string(), body_slots));
        if let Some(owner) = owner
            && let Some(ci) = owner.class_index
            && let Some(inst) = abc.instances.get(ci)
        {
            contexts.push((
                "instance".to_string(),
                resolved_slots(&inst.traits)
                    .into_iter()
                    .map(|(id, (pos, auto))| (id, plain_name(pool, inst.traits[pos].name), auto))
                    .collect(),
            ));
        }
        if let Some(owner) = owner
            && let Some(si) = owner.script_index
            && let Some(script) = abc.scripts.get(si)
        {
            contexts.push((
                "script".to_string(),
                resolved_slots(&script.traits)
                    .into_iter()
                    .map(|(id, (pos, auto))| (id, plain_name(pool, script.traits[pos].name), auto))
                    .collect(),
            ));
        }
        if contexts.iter().all(|(_, slots)| slots.is_empty()) {
            continue;
        }
        let class_name = owner
            .and_then(|o| o.class_index)
            .and_then(|ci| abc.instances.get(ci))
            .map(|inst| plain_name(pool, inst.name));
        let code = Avm2Code::from_code_bytes(&body.code, Some(body));
        for instruction in &code.code {
            let op_name = instruction.definition.name;
            if op_name != "setslot" && op_name != "getslot" {
                continue;
            }
            let Some(&operand) = instruction.operands.first() else {
                continue;
            };
            let Ok(slot_id) = u32::try_from(operand) else {
                continue;
            };
            for (where_, slots) in &contexts {
                let Some((_, trait_name, auto)) = slots.iter().find(|(id, _, _)| *id == slot_id)
                else {
                    continue;
                };
                if *auto {
                    let shown = if trait_name.is_empty() {
                        "-"
                    } else {
                        trait_name.as_str()
                    };
                    out.push(SloppyWarning {
                        kind: SloppyWarningKind::SlotOperandToAuto,
                        abc_index,
                        class_name: class_name.clone(),
                        context: format!(
                            "method={} operand={op_name}:{slot_id} via={where_} trait={shown}",
                            body.method
                        ),
                        detail: "numeric slot operand resolves to auto-assigned slot".to_string(),
                    });
                }
                break;
            }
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

/// Scan several ABCs (index = position in slice).
#[must_use]
pub fn scan_abcs(abcs: &[Rc<Abc>]) -> Vec<SloppyWarning> {
    let mut out = Vec::new();
    for (index, abc) in abcs.iter().enumerate() {
        out.extend(scan_abc(abc, index));
    }
    out
}

/// Scan raw ABC byte blocks (undecodable blocks
/// are skipped: decode failures surface through
/// the verbs' own error paths).
#[must_use]
pub fn scan_abc_blocks(blocks: &[Vec<u8>]) -> Vec<SloppyWarning> {
    let mut out = Vec::new();
    for (index, block) in blocks.iter().enumerate() {
        if let Ok(abc) = abc::structured::decode_abc(block) {
            out.extend(scan_abc(&abc, index));
        }
    }
    out
}
