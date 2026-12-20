// SPDX-License-Identifier: LGPL-3.0-or-later
//! Numeric `getslot`/`setslot` operand scan
//! for the sloppy-ABC warnings (trait-list
//! scans live in `super::trait_scan`).

use std::collections::HashMap;

use ash_abc_core::structured::Abc;

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;

use super::trait_scan::resolved_slots;
use super::{ResolvedSlotList, SloppyWarning, SloppyWarningKind, plain_name};

/// Method owner context for slot-operand
/// resolution: class index (instance traits)
/// and/or script index.
struct Owner {
    class_index: Option<usize>,
    script_index: Option<usize>,
}

pub(crate) fn scan_bodies(
    pool: &Avm2ConstantPool,
    abc: &Abc,
    abc_index: usize,
    out: &mut Vec<SloppyWarning>,
) {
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
