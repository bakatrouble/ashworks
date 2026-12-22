// SPDX-License-Identifier: LGPL-3.0-or-later
//! AST-source counterparts of the method-body token entry
//! points (Java `MethodBody.toString` AS branch): shared
//! naming-context construction, printing converted bodies
//! through IR->AST lowering.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::model::local_data::LocalData;
use crate::ir::lower::body_source;
use crate::ir::names::PrintCtx;

/// Naming context for printing one converted body
/// (fullyQualifiedNames minus the body's trait names, the
/// Java `toString` adjustment; shared by the token and AST
/// print paths).
#[expect(
    clippy::too_many_arguments,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
pub(super) fn method_print_ctx(
    abc: &Rc<Abc>,
    body: &MethodBody,
    swf_version: i32,
    script_index: i32,
    class_index: i32,
    call_stack: Vec<Rc<MethodBody>>,
    fully_qualified_names: &[DottedChain],
    seen_methods: &HashSet<i32>,
    used_deobfuscations: &HashSet<String>,
    local_reg_names: HashMap<i32, String>,
) -> PrintCtx {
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
    let local_data = LocalData::create(
        call_stack,
        abc,
        local_reg_names,
        fqn2,
        seen_methods.clone(),
        swf_version,
        used_deobfuscations.clone(),
        class_index,
        script_index,
    );
    PrintCtx::from_local_data(&local_data, crate::ir::Dialect::As3)
}

/// The method body printed by lowering to the asc AST
/// (the former token-text entry point's successor).
#[expect(
    clippy::too_many_arguments,
    clippy::implicit_hasher,
    reason = "toString entry arity is positional for call compatibility; set params are std-hasher sets stored in std-typed fields"
)]
#[must_use]
pub fn method_body_source_full(
    abc: &Rc<Abc>,
    body: &MethodBody,
    converted: &crate::ir::Body,
    swf_version: i32,
    script_index: i32,
    class_index: i32,
    call_stack: Vec<Rc<MethodBody>>,
    fully_qualified_names: &[DottedChain],
    seen_methods: &HashSet<i32>,
    used_deobfuscations: &HashSet<String>,
    heuristic_local_names: bool,
    deobfuscation_mode: i32,
) -> String {
    let code = Avm2Code::from_code_bytes(&body.code, Some(body));
    let mut local_reg_names = super::get_local_reg_names(abc, body, &code);
    if heuristic_local_names {
        let extra = super::heuristic_local_names(abc, body, &code, &local_reg_names);
        local_reg_names.extend(extra);
    }
    let _ = deobfuscation_mode;
    method_body_source_full_with_names(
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
    )
}

/// [`method_body_source_full`] with caller-computed local names.
#[expect(
    clippy::too_many_arguments,
    clippy::implicit_hasher,
    reason = "toString entry arity is positional for call compatibility; set params are std-hasher sets stored in std-typed fields"
)]
#[must_use]
pub fn method_body_source_full_with_names(
    abc: &Rc<Abc>,
    body: &MethodBody,
    converted: &crate::ir::Body,
    swf_version: i32,
    script_index: i32,
    class_index: i32,
    call_stack: Vec<Rc<MethodBody>>,
    fully_qualified_names: &[DottedChain],
    seen_methods: &HashSet<i32>,
    used_deobfuscations: &HashSet<String>,
    local_reg_names: HashMap<i32, String>,
) -> String {
    let print_ctx = method_print_ctx(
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
    );
    body_source(&print_ctx, converted)
}
