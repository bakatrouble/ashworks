// SPDX-License-Identifier: LGPL-3.0-or-later
//! Export-reachable method bodies of an ABC (the bodies
//! Java FFDec's AS3 exporter converts).
//!
//! Java roots conversion at the ABC's scripts:
//! `ABC.getScriptPacks` (`ABC.java:1697-1705`) builds
//! one pack per `script_info` entry; a pack converts
//! the script initializer and its traits. Trait
//! method/function bodies resolve through
//! `ABC.findBody` (`ABC.java:585,592`), a class trait
//! reaches the class initializer, the instance
//! initializer, and both trait lists (`ABC.java:565-567`
//! plus the class/instance packs), and a nested
//! function body converts when its `newfunction`
//! item renders (`NewFunctionAVM2Item.java:114`).
//! Bodies no root reaches are never converted by the
//! exporter, so a validator mirroring the exporter
//! must not convert (or fail on) them either.
//!
//! One body per method: Java's body index maps each
//! method to the LAST body carrying it
//! (`ABCMethodIndexing.createBodyIdxFromMethodIdxMap`,
//! `ABCMethodIndexing.java:65-74`; `map.put` inside the
//! scan overwrites), and `findBody` returns that
//! entry. Earlier duplicates are exporter orphans.

use std::collections::{HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};

use ash_abc_core::structured::{Abc, MethodBody, Trait};

use crate::flash::abc::avm2::avm2_code::Avm2Code;

use super::batch::{
    BatchBodyOutcome, BatchDecompileError, decompile_bodies_parallel, install_panic_message_hook,
};

/// `newfunction` opcode (Java `NewFunctionIns`).
const NEWFUNCTION_CODE: i32 = 0x40;

/// Trait tags carrying a method index (Java
/// `TraitMethodGetterSetter` tags 1-3 and
/// `TraitFunction` tag 5).
const TRAIT_METHOD_TAGS: [u8; 4] = [1, 2, 3, 5];
/// Trait tag carrying a class index (Java
/// `TraitClass`).
const TRAIT_CLASS_TAG: u8 = 4;

/// Queues the methods/classes one trait list reaches
/// (Java tag dispatch in `ABC.java:565-597`).
fn push_trait_targets(traits: &[Trait], method_stack: &mut Vec<u32>, class_stack: &mut Vec<usize>) {
    for trait_ in traits {
        if TRAIT_METHOD_TAGS.contains(&trait_.tag()) {
            method_stack.push(trait_.method_info());
        } else if trait_.tag() == TRAIT_CLASS_TAG
            && let Ok(class_index) = usize::try_from(trait_.type_or_target)
        {
            class_stack.push(class_index);
        }
    }
}

/// `newfunction` method targets of one body (Java
/// `NewFunctionAVM2Item.appendTo` converts the target
/// body, `NewFunctionAVM2Item.java:114`). A decode
/// failure yields no targets; the body itself is
/// still selected and fails in the decompile worker.
fn newfunction_targets(body: &MethodBody) -> Vec<u32> {
    let targets = catch_unwind(AssertUnwindSafe(|| {
        let code = Avm2Code::from_code_bytes(&body.code, Some(body));
        code.code
            .iter()
            .filter(|ins| ins.definition.code == NEWFUNCTION_CODE)
            .filter_map(|ins| u32::try_from(ins.operands.first().copied().unwrap_or(-1)).ok())
            .collect::<Vec<u32>>()
    }));
    targets.unwrap_or_default()
}

/// Indices (ascending) of the bodies the Java AS3
/// exporter converts for this ABC: the selected body
/// of every method reachable from a script root (see
/// module doc). Methods with no body contribute
/// nothing.
#[must_use]
pub fn reachable_body_indices(abc: &Abc) -> Vec<usize> {
    // Java: last body per method wins
    // (ABCMethodIndexing.java:65-74).
    let mut selected: HashMap<u32, usize> = HashMap::new();
    for (index, body) in abc.bodies.iter().enumerate() {
        selected.insert(body.method, index);
    }
    let mut reachable: HashSet<u32> = HashSet::new();
    let mut seen_classes: HashSet<usize> = HashSet::new();
    let mut method_stack: Vec<u32> = Vec::new();
    let mut class_stack: Vec<usize> = Vec::new();
    // Roots: every script initializer and trait list
    // (ABC.java:1697-1705).
    for script in &abc.scripts {
        method_stack.push(script.init_method);
        push_trait_targets(&script.traits, &mut method_stack, &mut class_stack);
    }
    loop {
        while let Some(method) = method_stack.pop() {
            if !reachable.insert(method) {
                continue;
            }
            let Some(&body_index) = selected.get(&method) else {
                continue;
            };
            let body = &abc.bodies[body_index];
            push_trait_targets(&body.traits, &mut method_stack, &mut class_stack);
            method_stack.extend(newfunction_targets(body));
        }
        while let Some(class_index) = class_stack.pop() {
            if !seen_classes.insert(class_index) {
                continue;
            }
            if let Some(class) = abc.classes.get(class_index) {
                method_stack.push(class.init_method);
                push_trait_targets(&class.traits, &mut method_stack, &mut class_stack);
            }
            if let Some(instance) = abc.instances.get(class_index) {
                method_stack.push(instance.init_method);
                push_trait_targets(&instance.traits, &mut method_stack, &mut class_stack);
            }
        }
        if method_stack.is_empty() && class_stack.is_empty() {
            break;
        }
    }
    let mut indices: Vec<usize> = reachable
        .iter()
        .filter_map(|method| selected.get(method).copied())
        .collect();
    indices.sort_unstable();
    indices.dedup();
    indices
}

/// Bytes entry (parallel): decode once, then
/// decompile only the export-reachable bodies (see
/// module doc) on the pool. The reachability scan
/// runs on the caller thread: it decodes reachable
/// bodies once to find `newfunction` targets and
/// swallows decode panics per body (the decompile
/// worker reports such bodies as failures).
pub fn decompile_abc_reachable_bodies_parallel(
    abc_bytes: &[u8],
    threads: usize,
) -> Result<Vec<BatchBodyOutcome>, BatchDecompileError> {
    install_panic_message_hook();
    let abc = ash_abc_core::structured::decode_abc(abc_bytes).map_err(|e| {
        BatchDecompileError::DecodeAbc {
            message: e.to_string(),
        }
    })?;
    let indices = reachable_body_indices(&abc);
    Ok(decompile_bodies_parallel(&abc, &indices, threads))
}
