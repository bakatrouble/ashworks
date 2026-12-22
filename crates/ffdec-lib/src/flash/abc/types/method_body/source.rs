// SPDX-License-Identifier: LGPL-3.0-or-later
//! AST-source counterparts of the method-body token entry
//! points (Java `MethodBody.toString` AS branch): shared
//! naming-context construction, printing converted bodies
//! through IR->AST lowering.

use crate::graph::model::local_data::CreateArgs;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::model::local_data::LocalData;
use crate::ir::lower::body_source;
use crate::ir::names::PrintCtx;

/// Arguments for [`method_print_ctx`].
pub(super) struct MethodPrintCtxArgs<'a1, 'a2, 'a3, 'a4, 'a5> {
    pub abc: &'a1 Rc<Abc>,
    pub body: &'a2 MethodBody,
    pub swf_version: i32,
    pub script_index: i32,
    pub class_index: i32,
    pub call_stack: Vec<Rc<MethodBody>>,
    pub fully_qualified_names: &'a3 [DottedChain],
    pub seen_methods: &'a4 HashSet<i32>,
    pub used_deobfuscations: &'a5 HashSet<String>,
    pub local_reg_names: HashMap<i32, String>,
}

/// Naming context for printing one converted body
/// (fullyQualifiedNames minus the body's trait names, the
/// Java `toString` adjustment; shared by the token and AST
/// print paths).
#[must_use]
pub(super) fn method_print_ctx(args: MethodPrintCtxArgs<'_, '_, '_, '_, '_>) -> PrintCtx {
    let MethodPrintCtxArgs {
        abc,
        body,
        swf_version,
        script_index,
        class_index,
        call_stack,
        fully_qualified_names,
        seen_methods,
        used_deobfuscations,
        local_reg_names,
    } = args;
    let pool = Avm2ConstantPool::new(abc.clone());
    let mut fqn2: Vec<DottedChain> = fully_qualified_names.to_vec();
    for trait_ in &body.traits {
        let name = pool.multiname_get_name(
            i32::try_from(trait_.name).unwrap_or(0),
            used_deobfuscations,
            &[],
            false,
            true,
        );
        let chain = DottedChain::parse_with_suffix(Some(&name));
        fqn2.retain(|existing| *existing != chain);
    }
    let local_data = LocalData::create(CreateArgs {
        call_stack,
        abc,
        local_reg_names,
        fully_qualified_names: fqn2,
        seen_methods: seen_methods.clone(),
        swf_version,
        used_deobfuscations: used_deobfuscations.clone(),
        class_index,
        script_index,
    });
    PrintCtx::from_local_data(&local_data, crate::ir::Dialect::As3)
}

/// Arguments for [`method_body_source_full`].
pub struct MethodBodySourceFullArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6> {
    pub abc: &'a1 Rc<Abc>,
    pub body: &'a2 MethodBody,
    pub converted: &'a3 crate::ir::Body,
    pub swf_version: i32,
    pub script_index: i32,
    pub class_index: i32,
    pub call_stack: Vec<Rc<MethodBody>>,
    pub fully_qualified_names: &'a4 [DottedChain],
    pub seen_methods: &'a5 HashSet<i32>,
    pub used_deobfuscations: &'a6 HashSet<String>,
    pub heuristic_local_names: bool,
    pub deobfuscation_mode: i32,
}

/// The method body printed by lowering to the asc AST
/// (the former token-text entry point's successor).
#[must_use]
pub fn method_body_source_full(args: MethodBodySourceFullArgs<'_, '_, '_, '_, '_, '_>) -> String {
    let MethodBodySourceFullArgs {
        abc,
        body,
        converted,
        swf_version,
        script_index,
        class_index,
        call_stack,
        fully_qualified_names,
        seen_methods,
        used_deobfuscations,
        heuristic_local_names,
        deobfuscation_mode,
    } = args;
    let code = Avm2Code::from_code_bytes(&body.code, Some(body));
    let mut local_reg_names = super::get_local_reg_names(abc, body, &code);
    if heuristic_local_names {
        let extra = super::heuristic_local_names(abc, body, &code, &local_reg_names);
        local_reg_names.extend(extra);
    }
    let _ = deobfuscation_mode;
    method_body_source_full_with_names(MethodBodySourceFullWithNamesArgs {
        abc,
        body,
        converted,
        swf_version,
        script_index,
        class_index,
        call_stack,
        fully_qualified_names,
        seen_methods,
        used_deobfuscations,
        local_reg_names,
    })
}

/// Arguments for [`method_body_source_full_with_names`].
pub struct MethodBodySourceFullWithNamesArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6> {
    pub abc: &'a1 Rc<Abc>,
    pub body: &'a2 MethodBody,
    pub converted: &'a3 crate::ir::Body,
    pub swf_version: i32,
    pub script_index: i32,
    pub class_index: i32,
    pub call_stack: Vec<Rc<MethodBody>>,
    pub fully_qualified_names: &'a4 [DottedChain],
    pub seen_methods: &'a5 HashSet<i32>,
    pub used_deobfuscations: &'a6 HashSet<String>,
    pub local_reg_names: HashMap<i32, String>,
}

/// [`method_body_source_full`] with caller-computed local names.
#[must_use]
pub fn method_body_source_full_with_names(
    args: MethodBodySourceFullWithNamesArgs<'_, '_, '_, '_, '_, '_>,
) -> String {
    let MethodBodySourceFullWithNamesArgs {
        abc,
        body,
        converted,
        swf_version,
        script_index,
        class_index,
        call_stack,
        fully_qualified_names,
        seen_methods,
        used_deobfuscations,
        local_reg_names,
    } = args;
    let print_ctx = method_print_ctx(MethodPrintCtxArgs {
        abc,
        body,
        swf_version,
        script_index,
        class_index,
        call_stack,
        fully_qualified_names,
        seen_methods,
        used_deobfuscations,
        local_reg_names,
    });
    body_source(&print_ctx, converted)
}
