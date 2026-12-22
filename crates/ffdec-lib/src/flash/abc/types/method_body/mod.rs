// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.abc.types.MethodBody`
//! conversion helpers over in-tree
//! `ash_abc_core::structured::MethodBody` (the FFDec
//! `MethodBody` class surface used by the
//! decompiler export path; `to_source` lives in
//! the `to_source` submodule).
//!
//! Documented deviations:
//! - Configuration stand-ins at assumed shipped
//!   defaults (no Configuration port yet):
//!   `paramNamesEnable = true`,
//!   `getLocalNamesFromDebugInfo = true`.
//! - `convertMethodBody`'s deobfuscation
//!   failure fallback (clone + redo prelude on
//!   throwable, MethodBody.java:685-695) IS
//!   ported for the deobfuscate branch (panic
//!   caught, prelude redone, undeobfuscated
//!   body returned without the
//!   `AVM2DeobfuscatorPushFalseIfFalse` pass,
//!   exactly as upstream). The off branch runs
//!   `AVM2DeobfuscatorPushFalseIfFalse` (6e-54).
//!   The level dispatch follows Java
//!   `MethodBody.deobfuscate` (:316-324) with
//!   the convert path's label removal for the
//!   traps level only (:677-679); Java's
//!   `convertMethodBody(boolean)` receives
//!   traps-or-nothing from `autoDeobfuscate`,
//!   so the dead-code level reaching convert
//!   is a port extension (CLI flag).
//!   In-tree ABCs are immutable snapshots, so
//!   `removeTraps` edits cloned bodies only.

pub mod batch;
pub mod heuristic_names;
pub mod reachable;
pub mod source;
pub mod to_source;
pub mod write;

use crate::flash::abc::avm2::avm2_code::remove_traps::RemoveTrapsArgs;
use std::collections::HashMap;
use std::rc::Rc;

use ash_abc_core::structured::Abc;
use ash_abc_core::structured::{MethodBody, Trait};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::deobfuscation::DeobfuscationLevel;
use crate::flash::abc::avm2::deobfuscation::push_false_if_false;
use crate::flash::abc::avm2::instructions::generated::definition_table::DAT_MULTINAME_INDEX;
use crate::graph::graph_source_item::GraphSourceItem;

use crate::flash::abc::avm2::avm2_code::adr2pos_of;
use crate::flash::abc::avm2::avm2_code::end_offset_of;
pub use batch::{
    BatchBodyError, BatchBodyOutcome, BatchDecompileError, all_body_indices,
    decompile_abc_bodies_parallel, decompile_abc_bodies_sequential, decompile_bodies_parallel,
    decompile_bodies_sequential, install_panic_message_hook, panic_message,
};
pub use heuristic_names::heuristic_local_names;
pub use reachable::{decompile_abc_reachable_bodies_parallel, reachable_body_indices};
pub use source::{method_body_source_full, method_body_source_full_with_names};
pub use to_source::{convert_method_body_items, convert_method_body_items_with_names};
pub use write::{to_source_method_body, to_source_method_body_with_heuristic};

/// Method flags (Java `MethodInfo` flag bits).
const FLAG_NEED_ARGUMENTS: u8 = 0x01;
/// Need-rest flag bit.
const FLAG_NEED_REST_BYTE: u8 = 0x04;
/// Has-param-names flag bit.
const FLAG_HAS_PARAMNAMES: u8 = 0x80;
/// `newcatch` opcode (Java `NewCatchIns`
/// instanceof proxy used by the port).
const NEWCATCH_CODE: i32 = 90;

/// Local register names (Java
/// `getLocalRegNames`): `param<N>` or the
/// declared parameter names, then `arguments`/
/// `rest`, overlaid with debug-info names.
#[must_use]
pub fn get_local_reg_names(
    abc: &Rc<Abc>,
    body: &MethodBody,
    code: &Avm2Code,
) -> HashMap<i32, String> {
    let pool = Avm2ConstantPool::new(abc.clone());
    let mut result: HashMap<i32, String> = HashMap::new();
    let method = abc
        .methods
        .get(usize::try_from(body.method).unwrap_or(usize::MAX));
    let param_count = method.map_or(0, |m| m.params.len());
    if let Some(method) = method {
        for index in 1..=param_count {
            let param_name = if method.flags & FLAG_HAS_PARAMNAMES != 0 {
                method.param_names.get(index - 1).map_or_else(
                    || format!("param{index}"),
                    |name_index| pool.get_string(i32::try_from(*name_index).unwrap_or(0)),
                )
            } else {
                format!("param{index}")
            };
            result.insert(i32::try_from(index).unwrap_or(i32::MAX), param_name);
        }
        let mut pos = i32::try_from(param_count).unwrap_or(i32::MAX) + 1;
        if method.flags & FLAG_NEED_ARGUMENTS != 0 {
            result.insert(pos, String::from("arguments"));
            pos += 1;
        }
        if method.flags & FLAG_NEED_REST_BYTE != 0 {
            result.insert(pos, String::from("rest"));
        }
    }
    // getLocalNamesFromDebugInfo assumed true.
    for (key, value) in code.get_local_reg_names_from_debug(abc, body.max_locals.cast_signed()) {
        result.insert(key, value);
    }
    result
}

/// Marks instructions with out-of-range multiname
/// operands as deobfuscate-invalid (Java
/// `markInvalidMultinameOperands` +
/// `DeobfuscateInvalidIns`): the definition
/// becomes exit + not-compile-time upstream;
/// the port sets the exit flag and records the
/// reason on the instruction.
pub fn mark_invalid_multiname_operands(code: &mut Avm2Code, pool: &Avm2ConstantPool) {
    let count = pool.get_multiname_count();
    for instruction in &mut code.code {
        for (operand_pos, operand_type) in instruction.definition.operands.iter().enumerate() {
            if *operand_type != DAT_MULTINAME_INDEX {
                continue;
            }
            let Some(index) = instruction.operands.get(operand_pos).copied() else {
                continue;
            };
            if index >= 0 && index < count {
                continue;
            }
            let reason = format!(
                "Invalid multiname index {index} (pool size {count}) in {} at ofs{:04x}",
                instruction.definition.name,
                instruction.get_address()
            );
            instruction.definition.is_exit_instruction = true;
            instruction.invalid_reason = Some(reason);
            break;
        }
    }
}

/// Drops malformed exception handlers from the
/// conversion copy (Java
/// `removeInvalidExceptionHandlers`), remapping
/// `newcatch` operands; returns warning texts
/// (the Java SEVERE/WARNING logs are dropped).
pub fn remove_invalid_exception_handlers(
    code: &mut Avm2Code,
    body: &mut MethodBody,
    _path: &str,
) -> Vec<String> {
    let mut warnings: Vec<String> = Vec::new();
    if body.exceptions.is_empty() {
        return warnings;
    }
    let end = end_offset_of(&code.code);
    let mut indices: Vec<i32> = vec![-1; body.exceptions.len()];
    let mut valid: Vec<ash_abc_core::structured::Exception> = Vec::new();
    for (index, entry) in body.exceptions.iter().enumerate() {
        let start = i64::from(entry.from_offset);
        let range_end = i64::from(entry.to_offset);
        let target_addr = i64::from(entry.target_offset);
        let target = if target_addr >= 0 && target_addr < end {
            adr2pos_of(&code.code, target_addr)
                .unwrap_or(i32::try_from(code.code.len()).unwrap_or(i32::MAX))
        } else {
            i32::try_from(code.code.len()).unwrap_or(i32::MAX)
        };
        let target_ok = target >= 0
            && usize::try_from(target).is_ok_and(|pos| {
                code.code
                    .get(pos)
                    .is_some_and(|ins| ins.get_address() == target_addr)
            });
        if start >= 0 && start <= range_end && range_end <= end && target_ok {
            indices[index] = i32::try_from(valid.len()).unwrap_or(i32::MAX);
            valid.push(entry.clone());
        } else {
            warnings.push(format!(
                "Ignored invalid exception handler #{index} (from ofs{start:04x} to ofs{range_end:04x}, target ofs{target_addr:04x}). Exception handling may be incomplete."
            ));
        }
    }
    if valid.len() == body.exceptions.len() {
        return warnings;
    }
    let valid_count = i32::try_from(valid.len()).unwrap_or(i32::MAX);
    body.exceptions = valid;
    for instruction in &mut code.code {
        if instruction.definition.code == NEWCATCH_CODE {
            let index = instruction.operands.first().copied().unwrap_or(-1);
            if index >= 0
                && let Some(mapped) = indices.get(usize::try_from(index).unwrap_or(usize::MAX))
            {
                instruction.operands[0] = if *mapped < 0 { valid_count } else { *mapped };
            }
        }
    }
    warnings
}

/// Arguments for [`method_body_remove_traps`].
pub struct MethodBodyRemoveTrapsArgs<'a1, 'a2, 'a3, 'a4, 'a5> {
    pub code: &'a1 mut Avm2Code,
    pub body: &'a2 mut MethodBody,
    pub abc: &'a3 Rc<Abc>,
    pub trait_: Option<&'a4 Trait>,
    pub script_index: i32,
    pub class_index: i32,
    pub is_static: bool,
    pub path: &'a5 str,
}

/// Trap removal on a body (Java
/// `MethodBody.removeTraps`).
#[must_use]
pub fn method_body_remove_traps(args: MethodBodyRemoveTrapsArgs<'_, '_, '_, '_, '_>) -> i32 {
    let MethodBodyRemoveTrapsArgs {
        code,
        body,
        abc,
        trait_,
        script_index,
        class_index,
        is_static,
        path,
    } = args;
    let method_info = i32::try_from(body.method).unwrap_or(-1);
    code.remove_traps(RemoveTrapsArgs {
        body,
        abc,
        trait_,
        method_info,
        script_index,
        class_index,
        is_static,
        path,
    })
}

/// Arguments for [`method_body_deobfuscate`].
pub struct MethodBodyDeobfuscateArgs<'a1, 'a2, 'a3, 'a4, 'a5> {
    pub code: &'a1 mut Avm2Code,
    pub body: &'a2 mut MethodBody,
    pub abc: &'a3 Rc<Abc>,
    pub level: DeobfuscationLevel,
    pub trait_: Option<&'a4 Trait>,
    pub script_index: i32,
    pub class_index: i32,
    pub is_static: bool,
    pub path: &'a5 str,
}

/// Deobfuscation dispatch (Java
/// `MethodBody.deobfuscate`; the parent-tag
/// modified flag has no port counterpart).
pub fn method_body_deobfuscate(args: MethodBodyDeobfuscateArgs<'_, '_, '_, '_, '_>) {
    let MethodBodyDeobfuscateArgs {
        code,
        body,
        abc,
        level,
        trait_,
        script_index,
        class_index,
        is_static,
        path,
    } = args;
    match level {
        DeobfuscationLevel::RemoveDeadCode => {
            code.remove_dead_code(body);
        }
        DeobfuscationLevel::RemoveTraps => {
            let _ = method_body_remove_traps(MethodBodyRemoveTrapsArgs {
                code,
                body,
                abc,
                trait_,
                script_index,
                class_index,
                is_static,
                path,
            });
        }
    }
}

/// Arguments for [`convert_method_body`].
pub struct ConvertMethodBodyArgs<'a1, 'a2, 'a3, 'a4> {
    pub abc: &'a1 Rc<Abc>,
    pub body: &'a2 MethodBody,
    pub path: &'a3 str,
    pub level: Option<DeobfuscationLevel>,
    pub script_index: i32,
    pub class_index: i32,
    pub is_static: bool,
    pub trait_: Option<&'a4 Trait>,
}

/// Conversion-copy preparation (Java
/// `convertMethodBody`): clone, virtual
/// addresses, invalid-operand marking, invalid
/// exception removal, jump fixing, then the
/// deobfuscation branch (`removeTraps` when
/// `deobfuscate`, else
/// `AVM2DeobfuscatorPushFalseIfFalse`).
/// Returns the converted body, its code, and
/// warning texts.
///
/// `level` is the port dispatch (Java
/// `MethodBody.deobfuscate`, :316-324):
/// `None` (Java `autoDeobfuscate=false`,
/// `Configuration.java:91` default) runs only
/// `AVM2DeobfuscatorPushFalseIfFalse`;
/// `Some(RemoveTraps)` runs the full
/// `AVM2Code.removeTraps` chain plus label
/// removal (:677-679); `Some(RemoveDeadCode)`
/// runs dead-code removal only (port
/// extension: Java feeds only traps-or-off
/// here). A panic in the deobfuscate branch
/// follows Java :685-695: log dropped, prelude
/// redone on a fresh clone, undeobfuscated
/// body returned.
#[must_use]
pub fn convert_method_body(
    args: &ConvertMethodBodyArgs<'_, '_, '_, '_>,
) -> (MethodBody, Avm2Code, Vec<String>) {
    let ConvertMethodBodyArgs {
        abc,
        body,
        path,
        level,
        script_index,
        class_index,
        is_static,
        trait_,
    } = *args;
    let (mut converted, mut code, warnings) = convert_prelude(abc, body, path);
    let Some(level) = level else {
        push_false_if_false::avm2_code_remove_traps(&mut code, &converted);
        return (converted, code, warnings);
    };
    let attempt = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        method_body_deobfuscate(MethodBodyDeobfuscateArgs {
            code: &mut code,
            body: &mut converted,
            abc,
            level,
            trait_,
            script_index,
            class_index,
            is_static,
            path,
        });
        if level == DeobfuscationLevel::RemoveTraps {
            code.remove_labels_and_debug_line(Some(&mut converted));
        }
    }));
    if attempt.is_err() {
        // Java :685-695 failure fallback: redo
        // the prelude on a fresh clone and
        // return it undeobfuscated (no
        // PushFalseIfFalse pass).
        return convert_prelude(abc, body, path);
    }
    (converted, code, warnings)
}

/// Prelude shared by the normal and fallback
/// paths (Java :672-676 and :689-693).
fn convert_prelude(
    abc: &Rc<Abc>,
    body: &MethodBody,
    path: &str,
) -> (MethodBody, Avm2Code, Vec<String>) {
    let mut converted = body.clone();
    let mut code = Avm2Code::from_code_bytes(&converted.code, Some(&converted));
    code.mark_virtual_addresses();
    let pool = Avm2ConstantPool::new(abc.clone());
    mark_invalid_multiname_operands(&mut code, &pool);
    let warnings = remove_invalid_exception_handlers(&mut code, &mut converted, path);
    code.fix_jumps(path, Some(&mut converted));
    (converted, code, warnings)
}
