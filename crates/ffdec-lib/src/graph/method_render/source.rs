// SPDX-License-Identifier: LGPL-3.0-or-later
//! AST-source counterparts of the method-body token entry
//! points (Java `MethodBody.toString` AS branch): shared
//! naming-context construction, printing converted bodies
//! through IR->AST lowering.

use crate::graph::model::local_data::CreateInputs;
use std::collections::{HashMap, HashSet};
use std::hash::BuildHasher;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::dotted_chain::DottedChain;
use crate::graph::avm2_code::Avm2Code;
use crate::graph::avm2_constant_pool::Avm2ConstantPool;
use crate::graph::ir::Dialect;
use crate::graph::ir::lower::body_source;
use crate::graph::ir::names::PrintCtx;
use crate::graph::method_render::heuristic_names::heuristic_local_names as heuristic_local_names_impl;
use crate::graph::model::local_data::LocalDataParts;

/// Read-only inputs of [`method_print_ctx`].
pub(super) struct MethodPrintCtxInputs<'a, S> {
    pub abc: &'a Rc<Abc>,
    pub body: &'a MethodBody,
    pub swf_version: i32,
    pub script_index: i32,
    pub class_index: i32,
    pub call_stack: Vec<Rc<MethodBody>>,
    pub fully_qualified_names: &'a [DottedChain],
    pub seen_methods: &'a HashSet<i32, S>,
    /// Trait-conversion hooks installed by the flash
    /// driver (copied into the shared print context).
    pub trait_convert_hooks: Option<Rc<dyn crate::graph::trait_convert_hooks::TraitConvertHooks>>,
}

/// Naming context for printing one converted body
/// (fullyQualifiedNames minus the body's trait names, the
/// Java `toString` adjustment; shared by the token and AST
/// print paths).
#[must_use]
pub(super) fn method_print_ctx<S1: BuildHasher, S2: BuildHasher, S3: BuildHasher>(
    used_deobfuscations: &HashSet<String, S1>,
    local_reg_names: HashMap<i32, String, S2>,
    inputs: &MethodPrintCtxInputs<'_, S3>,
) -> PrintCtx {
    let abc = inputs.abc;
    let body = inputs.body;
    let swf_version = inputs.swf_version;
    let script_index = inputs.script_index;
    let class_index = inputs.class_index;
    let call_stack = inputs.call_stack.clone();
    let fully_qualified_names = inputs.fully_qualified_names;
    let seen_methods = inputs.seen_methods;
    let used_deobfuscations: HashSet<String> = used_deobfuscations.iter().cloned().collect();
    let local_reg_names: HashMap<i32, String> = local_reg_names.into_iter().collect();
    let pool = Avm2ConstantPool::new(abc.clone());
    let mut fqn2: Vec<DottedChain> = fully_qualified_names.to_vec();
    for trait_ in &body.traits {
        let name = pool.multiname_get_name(
            i32::try_from(trait_.name).unwrap_or(0),
            &used_deobfuscations,
            &[],
            false,
            true,
        );
        let chain = DottedChain::parse_with_suffix(Some(&name));
        fqn2.retain(|existing| *existing != chain);
    }
    let mut local_data = LocalDataParts::create(
        script_index,
        &CreateInputs {
            call_stack,
            abc,
            local_reg_names,
            fully_qualified_names: fqn2,
            seen_methods: seen_methods.iter().copied().collect(),
            swf_version,
            used_deobfuscations,
            class_index,
        },
    );
    local_data.shared.trait_convert_hooks = inputs.trait_convert_hooks.clone();
    PrintCtx::from_local_data(&local_data.shared, &local_data.state, Dialect::As3)
}

/// Read-only inputs of [`method_body_source_full`].
pub struct MethodBodySourceFullInputs<'a> {
    pub abc: &'a Rc<Abc>,
    pub body: &'a MethodBody,
    pub converted: &'a crate::ir::Body,
    pub swf_version: i32,
    pub script_index: i32,
    pub class_index: i32,
    pub call_stack: Vec<Rc<MethodBody>>,
    pub fully_qualified_names: &'a [DottedChain],
    /// Trait-conversion hooks installed by the flash
    /// driver (copied into the shared print context).
    pub trait_convert_hooks: Option<Rc<dyn crate::graph::trait_convert_hooks::TraitConvertHooks>>,
}

/// The method body printed by lowering to the asc AST
/// (the former token-text entry point's successor).
#[must_use]
pub fn method_body_source_full<S1: BuildHasher, S2: BuildHasher>(
    seen_methods: &HashSet<i32, S1>,
    used_deobfuscations: &HashSet<String, S2>,
    heuristic_local_names: bool,
    deobfuscation_mode: i32,
    inputs: &MethodBodySourceFullInputs<'_>,
) -> String {
    let abc = inputs.abc;
    let body = inputs.body;
    let converted = inputs.converted;
    let swf_version = inputs.swf_version;
    let script_index = inputs.script_index;
    let class_index = inputs.class_index;
    let call_stack = inputs.call_stack.clone();
    let fully_qualified_names = inputs.fully_qualified_names;
    let code = Avm2Code::from_code_bytes(&body.code, Some(body));
    let mut local_reg_names = get_local_reg_names(abc, body, &code);
    if heuristic_local_names {
        let extra = heuristic_local_names_impl(abc, body, &code, &local_reg_names);
        local_reg_names.extend(extra);
    }
    let _ = deobfuscation_mode;
    method_body_source_full_with_names(
        seen_methods,
        used_deobfuscations,
        local_reg_names,
        &MethodBodySourceFullWithNamesInputs {
            abc,
            body,
            converted,
            swf_version,
            script_index,
            class_index,
            call_stack,
            fully_qualified_names,
            trait_convert_hooks: inputs.trait_convert_hooks.clone(),
        },
    )
}

/// Read-only inputs of [`method_body_source_full_with_names`].
pub struct MethodBodySourceFullWithNamesInputs<'a> {
    pub abc: &'a Rc<Abc>,
    pub body: &'a MethodBody,
    pub converted: &'a crate::ir::Body,
    pub swf_version: i32,
    pub script_index: i32,
    pub class_index: i32,
    pub call_stack: Vec<Rc<MethodBody>>,
    pub fully_qualified_names: &'a [DottedChain],
    /// Trait-conversion hooks installed by the flash
    /// driver (copied into the shared print context).
    pub trait_convert_hooks: Option<Rc<dyn crate::graph::trait_convert_hooks::TraitConvertHooks>>,
}

/// [`method_body_source_full`] with caller-computed local names.
#[must_use]
pub fn method_body_source_full_with_names<S1: BuildHasher, S2: BuildHasher, S3: BuildHasher>(
    seen_methods: &HashSet<i32, S1>,
    used_deobfuscations: &HashSet<String, S2>,
    local_reg_names: HashMap<i32, String, S3>,
    inputs: &MethodBodySourceFullWithNamesInputs<'_>,
) -> String {
    let abc = inputs.abc;
    let body = inputs.body;
    let converted = inputs.converted;
    let swf_version = inputs.swf_version;
    let script_index = inputs.script_index;
    let class_index = inputs.class_index;
    let call_stack = inputs.call_stack.clone();
    let fully_qualified_names = inputs.fully_qualified_names;
    let print_ctx = method_print_ctx(
        used_deobfuscations,
        local_reg_names,
        &MethodPrintCtxInputs {
            abc,
            body,
            swf_version,
            script_index,
            class_index,
            call_stack,
            fully_qualified_names,
            seen_methods,
            trait_convert_hooks: inputs.trait_convert_hooks.clone(),
        },
    );
    body_source(&print_ctx, converted)
}

/// Method flags (Java `MethodInfo` flag bits).
const FLAG_NEED_ARGUMENTS: u8 = 0x01;

/// Need-rest flag bit.
const FLAG_NEED_REST_BYTE: u8 = 0x04;

/// Has-param-names flag bit.
const FLAG_HAS_PARAMNAMES: u8 = 0x80;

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
