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

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::model::local_data::LocalData;
use crate::graph::scope_stack::ScopeStack;

/// Converts a method body to graph items (Java
/// `MethodBody.convert` AS branch core).
#[expect(
    clippy::too_many_arguments,
    clippy::implicit_hasher,
    reason = "Java convert arity mirrors the upstream signature; Java Set params are the port HashSet"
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
    reason = "Java convert arity mirrors the upstream signature; Java Set params are the port HashSet"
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
    let level = crate::flash::abc::avm2::deobfuscation::DeobfuscationLevel::by_level(
        convert_data.deobfuscation_mode,
    );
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
    let mut body_ir = code.to_graph_target_items(
        used_deobfuscations.clone(),
        swf_version,
        call_stack,
        Some(Rc::new(abc_index.clone()) as Rc<dyn std::any::Any>),
        convert_data.this_has_default_to_primitive,
        convert_data,
        path,
        i32::try_from(body.method).unwrap_or(i32::MAX),
        is_static,
        script_index,
        class_index,
        abc.clone(),
        Some(Rc::new(converted_body.clone())),
        local_reg_names,
        Rc::new(RefCell::new(ScopeStack::new(true))),
        initializer_type,
        fully_qualified_names.to_vec(),
        init_traits,
        0,
        Rc::new(RefCell::new(crate::graph::fast_hasher::fast_hash_map())),
        Vec::new(),
        seen_methods,
    );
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

/// [`write_method_body_items_with_heuristic`] plus the `ConvertData.deobfuscationMode` carry.
#[expect(
    clippy::too_many_arguments,
    clippy::implicit_hasher,
    reason = "Java toString arity mirrors the upstream signature; Java Set params are the port HashSet"
)]
#[must_use]
pub fn method_body_tokens_full(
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
) -> genco_lang_as3::Tokens {
    let code = Avm2Code::from_code_bytes(&body.code, Some(body));
    let mut local_reg_names = super::get_local_reg_names(abc, body, &code);
    if heuristic_local_names {
        let extra = super::heuristic_local_names(abc, body, &code, &local_reg_names);
        local_reg_names.extend(extra);
    }
    method_body_tokens_with_names(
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
        local_reg_names,
    )
}

#[expect(
    clippy::too_many_arguments,
    clippy::implicit_hasher,
    reason = "Java toString arity mirrors the upstream signature; Java Set params are the port HashSet"
)]
pub fn write_method_body_items_full(
    writer: &mut GraphTextWriter,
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
) {
    let tokens = method_body_tokens_full(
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
    );
    crate::ir::tokens::write_tokens(writer, &tokens);
}

/// [`write_method_body_items_full`] with local register names
/// already computed by conversion (no second code decode).
#[expect(
    clippy::too_many_arguments,
    clippy::implicit_hasher,
    reason = "Java toString arity mirrors the upstream signature; Java Set params are the port HashSet"
)]
#[must_use]
pub fn method_body_tokens_full_with_names(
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
    local_reg_names: HashMap<i32, String>,
) -> genco_lang_as3::Tokens {
    method_body_tokens_with_names(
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
        local_reg_names,
    )
}

#[expect(
    clippy::too_many_arguments,
    clippy::implicit_hasher,
    reason = "Java toString arity mirrors the upstream signature; Java Set params are the port HashSet"
)]
pub fn write_method_body_items_full_with_names(
    writer: &mut GraphTextWriter,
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
    local_reg_names: HashMap<i32, String>,
) {
    let tokens = method_body_tokens_full_with_names(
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
        local_reg_names,
    );
    crate::ir::tokens::write_tokens(writer, &tokens);
}

#[expect(
    clippy::too_many_arguments,
    clippy::implicit_hasher,
    reason = "Java toString arity mirrors the upstream signature; Java Set params are the port HashSet"
)]
#[must_use]
pub fn method_body_tokens_with_names(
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
    local_reg_names: HashMap<i32, String>,
) -> genco_lang_as3::Tokens {
    // fullyQualifiedNames minus this body's
    // trait names (Java `toString` adjustment).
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
    let mut local_data = LocalData::create(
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
    local_data.heuristic_local_names = heuristic_local_names;
    local_data.deobfuscation_mode = deobfuscation_mode;
    // The structured body (conversion, final passes, and
    // the toGraphTargetItems post-processing) is produced
    // by `to_graph_target_items` (the cutover); printing is
    // the naming pass over this LocalData.
    let print_ctx =
        crate::ir::names::PrintCtx::from_local_data(&local_data, crate::ir::Dialect::As3);
    crate::ir::tokens::body_tokens(&print_ctx, converted)
}
