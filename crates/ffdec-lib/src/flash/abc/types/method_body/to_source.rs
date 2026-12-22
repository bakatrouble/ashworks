// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `MethodBody.toSource` + `convert`/`toString`
//! AS branch over in-tree `ash_abc_core::structured::MethodBody`.
//!
//! Documented deviations:
//! - ASM export modes (`exportMode != AS`) are deferred to the
//!   ASM pipeline slice; this entry is AS-only like Java.
//! - Java prints converted items twice (NulWriter pass, then
//!   the real writer); the port prints once into the real writer.
//! - Deobfuscation follows `ConvertData.deobfuscationMode`
//!   (default 0 = PushFalseIfFalse only, see `super`
//!   doc); `Configuration.decompile` skip/timeout not ported.
//! - A fresh `ScopeStack` per conversion (Java threads caller's).
//! - Java returns `null` on interruption; port panics (sample probe).

use crate::flash::abc::avm2::avm2_code::to_graph_target_items_args::ToGraphTargetItemsArgs;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::flash::abc::avm2::deobfuscation::DeobfuscationLevel;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::fast_hasher::fast_hash_map;
use crate::graph::scope_stack::ScopeStack;

/// Converts a method body to graph items (Java
/// `MethodBody.convert` AS branch core).
#[expect(
    clippy::too_many_arguments,
    clippy::implicit_hasher,
    reason = "convert entry arity is positional for call compatibility; set params are std-hasher sets stored in std-typed fields"
)]
pub fn convert_method_body_items(
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    body: &MethodBody,
    swf_version: i32,
    script_index: i32,
    class_index: i32,
    convert_data: &mut ConvertData,
    call_stack: Vec<Rc<MethodBody>>,
    path: &str,
    fully_qualified_names: &[DottedChain],
    is_static: bool,
    initializer_type: i32,
    init_traits: Option<Vec<ash_abc_core::structured::Trait>>,
    seen_methods: &mut HashSet<i32>,
    used_deobfuscations: &HashSet<String>,
) -> crate::ir::Body {
    convert_method_body_items_with_names(
        abc,
        abc_index,
        body,
        swf_version,
        script_index,
        class_index,
        convert_data,
        call_stack,
        path,
        fully_qualified_names,
        is_static,
        initializer_type,
        init_traits,
        seen_methods,
        used_deobfuscations,
    )
    .0
}

/// [`convert_method_body_items`] returning the local register
/// names computed during conversion for reuse when printing.
#[expect(
    clippy::too_many_arguments,
    clippy::implicit_hasher,
    reason = "convert entry arity is positional for call compatibility; set params are std-hasher sets stored in std-typed fields"
)]
pub fn convert_method_body_items_with_names(
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    body: &MethodBody,
    swf_version: i32,
    script_index: i32,
    class_index: i32,
    convert_data: &mut ConvertData,
    call_stack: Vec<Rc<MethodBody>>,
    path: &str,
    fully_qualified_names: &[DottedChain],
    is_static: bool,
    initializer_type: i32,
    init_traits: Option<Vec<ash_abc_core::structured::Trait>>,
    seen_methods: &mut HashSet<i32>,
    used_deobfuscations: &HashSet<String>,
) -> (crate::ir::Body, HashMap<i32, String>) {
    seen_methods.insert(i32::try_from(body.method).unwrap_or(i32::MAX));
    // Java: `convertMethodBody(convertData.
    // deobfuscationMode != 0, ...)`
    // (MethodBody.java:481) with the trait
    // threaded; the port trait context is
    // unavailable here (`None` — the landed
    // removers consume no trait, only the
    // plugin fire does). Mode 0 (default)
    // keeps the PushFalseIfFalse-only path.
    let level = DeobfuscationLevel::by_level(convert_data.deobfuscation_mode);
    let (converted_body, mut code, warnings) = super::convert_method_body(
        abc,
        body,
        path,
        level,
        script_index,
        class_index,
        is_static,
        None,
    );
    let mut local_reg_names = super::get_local_reg_names(abc, &converted_body, &code);
    if convert_data.heuristic_local_names {
        let extra = super::heuristic_local_names(abc, &converted_body, &code, &local_reg_names);
        local_reg_names.extend(extra);
    }
    let cached_local_reg_names = local_reg_names.clone();
    let mut body_ir = code.to_graph_target_items(ToGraphTargetItemsArgs {
        used_deobfuscations: used_deobfuscations.clone(),
        swf_version,
        call_stack,
        abc_index: Some(Rc::new(abc_index.clone()) as Rc<dyn std::any::Any>),
        this_has_default_to_primitive: convert_data.this_has_default_to_primitive,
        convert_data,
        path,
        method_index: i32::try_from(body.method).unwrap_or(i32::MAX),
        is_static,
        script_index,
        class_index,
        abc: abc.clone(),
        body: Some(Rc::new(converted_body.clone())),
        local_reg_names,
        scope_stack: Rc::new(RefCell::new(ScopeStack::new(true))),
        initializer_type,
        fully_qualified_names: fully_qualified_names.to_vec(),
        init_traits,
        static_operation: 0,
        local_reg_assignment_ips: Rc::new(RefCell::new(fast_hash_map())),
        init_trait_classes: Vec::new(),
        seen_methods,
    });
    convert_data.remove_ignored_method_calls(abc, class_index, &mut body_ir.stmts);
    if let Some(filter) = &convert_data.restored_statement_filter {
        filter(body, &mut body_ir.stmts);
    }
    for warning in warnings.iter().rev() {
        body_ir
            .stmts
            .insert(0, crate::ir::Stmt::Comment(Rc::from(warning.clone())));
    }
    (body_ir, cached_local_reg_names)
}
