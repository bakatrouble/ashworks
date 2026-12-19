// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `MethodBody.toSource` + `convert`/`toString`
//! AS branch over in-tree `abc::structured::MethodBody`.
//!
//! Documented deviations:
//! - ASM export modes (`exportMode != AS`) are deferred to the
//!   ASM pipeline slice; this entry is AS-only like Java.
//! - Java prints converted items twice (NulWriter pass, then
//!   the real writer); the port prints once into the real writer.
//! - Deobfuscation follows `ConvertData.deobfuscationMode`
//!   (FLEX-256; default 0 = PushFalseIfFalse only, see `super`
//!   doc); `Configuration.decompile` skip/timeout not ported.
//! - A fresh `ScopeStack` per conversion (Java threads caller's).
//! - Java returns `null` on interruption; port panics (SDT probe).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use abc::structured::{Abc, MethodBody};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::comment_item::CommentItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::scope_stack::ScopeStack;

/// Converts a method body to graph items (Java
/// `MethodBody.convert` AS branch core).
#[allow(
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
    init_traits: Option<Vec<abc::structured::Trait>>,
    seen_methods: &mut HashSet<i32>,
    used_deobfuscations: &HashSet<String>,
) -> Vec<Box<dyn GraphTargetItem>> {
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
#[allow(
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
    init_traits: Option<Vec<abc::structured::Trait>>,
    seen_methods: &mut HashSet<i32>,
    used_deobfuscations: &HashSet<String>,
) -> (Vec<Box<dyn GraphTargetItem>>, HashMap<i32, String>) {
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
    let mut items = code.to_graph_target_items(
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
    );
    convert_data.remove_ignored_method_calls(abc, class_index, &mut items);
    if let Some(filter) = &convert_data.restored_statement_filter {
        filter(body, &mut items);
    }
    for warning in warnings.iter().rev() {
        items.insert(0, Box::new(CommentItem::new(warning.clone())));
    }
    (items, cached_local_reg_names)
}

/// [`write_method_body_items_with_heuristic`] plus the `ConvertData.deobfuscationMode` carry (FLEX-256).
#[allow(
    clippy::too_many_arguments,
    clippy::implicit_hasher,
    reason = "Java toString arity mirrors the upstream signature; Java Set params are the port HashSet"
)]
#[must_use]
pub fn method_body_tokens_full(
    abc: &Rc<Abc>,
    body: &MethodBody,
    items: &[Box<dyn GraphTargetItem>],
    swf_version: i32,
    script_index: i32,
    class_index: i32,
    call_stack: Vec<Rc<MethodBody>>,
    fully_qualified_names: &[DottedChain],
    seen_methods: &HashSet<i32>,
    used_deobfuscations: &HashSet<String>,
    heuristic_local_names: bool,
    deobfuscation_mode: i32,
) -> genco_as3::Tokens {
    let code = Avm2Code::from_code_bytes(&body.code, Some(body));
    let mut local_reg_names = super::get_local_reg_names(abc, body, &code);
    if heuristic_local_names {
        let extra = super::heuristic_local_names(abc, body, &code, &local_reg_names);
        local_reg_names.extend(extra);
    }
    method_body_tokens_with_names(
        abc,
        body,
        items,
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

#[allow(
    clippy::too_many_arguments,
    clippy::implicit_hasher,
    reason = "Java toString arity mirrors the upstream signature; Java Set params are the port HashSet"
)]
pub fn write_method_body_items_full(
    writer: &mut GraphTextWriter,
    abc: &Rc<Abc>,
    body: &MethodBody,
    items: &[Box<dyn GraphTargetItem>],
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
        items,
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
#[allow(
    clippy::too_many_arguments,
    clippy::implicit_hasher,
    reason = "Java toString arity mirrors the upstream signature; Java Set params are the port HashSet"
)]
#[must_use]
pub fn method_body_tokens_full_with_names(
    abc: &Rc<Abc>,
    body: &MethodBody,
    items: &[Box<dyn GraphTargetItem>],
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
) -> genco_as3::Tokens {
    method_body_tokens_with_names(
        abc,
        body,
        items,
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

#[allow(
    clippy::too_many_arguments,
    clippy::implicit_hasher,
    reason = "Java toString arity mirrors the upstream signature; Java Set params are the port HashSet"
)]
pub fn write_method_body_items_full_with_names(
    writer: &mut GraphTextWriter,
    abc: &Rc<Abc>,
    body: &MethodBody,
    items: &[Box<dyn GraphTargetItem>],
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
        items,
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

#[allow(
    clippy::too_many_arguments,
    clippy::implicit_hasher,
    reason = "Java toString arity mirrors the upstream signature; Java Set params are the port HashSet"
)]
#[must_use]
pub fn method_body_tokens_with_names(
    abc: &Rc<Abc>,
    body: &MethodBody,
    items: &[Box<dyn GraphTargetItem>],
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
) -> genco_as3::Tokens {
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
    // FLEX-275 S3 print flip: the finished structured body tree
    // prints through the closed IR printer (converter + naming
    // pass). The legacy per-item append_to renderer stays as
    // transitional fallback for non-AVM2 trees until S4.
    let mut ctx = crate::ir::convert::ConvertCtx::new(&local_data, crate::ir::Dialect::As3);
    ctx.budget = Some(crate::ir::convert::BODY_CONVERSION_BUDGET);
    ctx.computed_limit = Some(crate::ir::convert::size::COMPUTED_LIMIT);
    let mut stmts = crate::ir::convert::convert_body_ctx(&mut ctx, items);
    // FLEX-282 final passes on the IR tree (`ir::final_passes`).
    crate::ir::final_passes::drop_trailing_script_ends(&mut stmts);
    crate::ir::final_passes::remove_unreachable_commands(&mut stmts, crate::ir::Dialect::As3);
    crate::ir::final_passes::remove_unread_set_temporaries(&mut stmts);
    let temp_declarations = crate::ir::final_passes::handle_set_temporary_declarations(
        &mut stmts,
        crate::ir::Dialect::As3,
    );
    crate::ir::final_passes::drop_trailing_void_returns(&mut stmts);
    let print_ctx =
        crate::ir::names::PrintCtx::from_local_data(&local_data, crate::ir::Dialect::As3);
    let body_ir = crate::ir::Body {
        stmts,
        dialect: crate::ir::Dialect::As3,
        temp_declarations,
    };
    crate::ir::tokens::body_tokens(&print_ctx, &body_ir)
}
