// SPDX-License-Identifier: LGPL-3.0-or-later
//! Signature parts of method/function trait
//! declarations (split of `method` for the layout
//! limit).

use std::rc::Rc;

use ash_abc_core::structured::{Abc, Trait};

use crate::avm2_constant_pool::Avm2ConstantPool;
use ffdec_swf::dotted_chain::DottedChain;

use std::collections::HashSet;

use super::common::{ModifiersInputs, modifiers_string, owned_parameters};
use super::method::{FLAG_NATIVE, lookup_body_by_index, plain_name};
use crate::abc_indexing::AbcIndexing;
use crate::avm2_code::method_asm::return_type_raw;

/// Read-only inputs of [`signature_parts`].
pub(super) struct SignaturePartsInputs<'a> {
    pub abc: &'a Rc<Abc>,
    pub pool: &'a Avm2ConstantPool,
    pub trait_: &'a Trait,
    pub is_static: bool,
    pub inside_interface: bool,
    pub class_index: i32,
    pub script_index: i32,
    pub fully_qualified_names: &'a [DottedChain],
    pub abc_index: Option<&'a AbcIndexing>,
}

#[must_use]
pub(super) fn signature_parts(
    add_kind: &str,
    native_first: bool,
    inputs: &SignaturePartsInputs<'_>,
) -> (
    String,
    String,
    Vec<crate::ir::As3Param>,
    Option<String>,
    bool,
) {
    let abc = inputs.abc;
    let pool = inputs.pool;
    let trait_ = inputs.trait_;
    let is_static = inputs.is_static;
    let inside_interface = inputs.inside_interface;
    let class_index = inputs.class_index;
    let script_index = inputs.script_index;
    let fully_qualified_names = inputs.fully_qualified_names;
    let method = abc
        .methods
        .get(usize::try_from(trait_.method_info()).unwrap_or(usize::MAX));
    let body_ref = lookup_body_by_index(abc, trait_.method_info());
    let is_native = method.is_some_and(|m| m.flags & FLAG_NATIVE != 0);
    let base = modifiers_string(&ModifiersInputs {
        abc,
        pool,
        trait_,
        is_static,
        inside_interface,
        class_index,
        script_index,
        abc_index: inputs.abc_index,
    });
    let mut modifiers = String::new();
    if native_first && body_ref.is_none() {
        modifiers.push_str("native ");
    }
    modifiers.push_str(&base);
    if !native_first && is_native {
        modifiers.push_str("native ");
    }
    let name = if trait_.tag() == 5 {
        pool.multiname_get_name(
            i32::try_from(trait_.name).unwrap_or(0),
            &HashSet::new(),
            fully_qualified_names,
            false,
            true,
        )
    } else {
        plain_name(pool, trait_)
    };
    let (params, return_type) = if let Some(method) = method {
        let params = owned_parameters(
            pool,
            abc,
            method,
            body_ref.as_deref(),
            fully_qualified_names,
        );
        let ret = Some(return_type_raw(pool, method, fully_qualified_names));
        (params, ret)
    } else {
        (Vec::new(), None)
    };
    (
        modifiers.trim_end().to_owned(),
        format!("{add_kind}{name}"),
        params,
        return_type,
        body_ref.is_some(),
    )
}
