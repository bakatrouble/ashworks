// SPDX-License-Identifier: LGPL-3.0-or-later
//! Method/function trait declaration conversion to IR
//! (Java `TraitMethodGetterSetter` / `TraitFunction`).

use crate::flash::abc::types::method_body::to_source::ConvertMethodBodyItemsWithNamesArgs;
use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody, Trait};

use crate::flash::abc::avm2::avm2_code::method_asm::return_type_raw;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::graph::dotted_chain::DottedChain;
use crate::ir::{As3MethodBody, As3MethodKind, Stmt};

use super::super::namespaces::GeneratedNamespaces;
use super::common::{adjusted_fqn, metadata_entries, modifiers_string, owned_parameters};
use crate::flash::abc::types::method_body::convert_method_body_items_with_names;
use crate::flash::abc::types::method_cache::CachedMethod;
use crate::flash::abc::types::method_cache::MethodCacheKey;

const CLASS_INTERFACE: u8 = 0x04;
const FLAG_NATIVE: u8 = 0x20;

fn find_body(abc: &Rc<Abc>, method_index: u32) -> Option<Rc<MethodBody>> {
    abc.bodies
        .iter()
        .find(|body| body.method == method_index)
        .map(|body| Rc::new(body.clone()))
}

fn is_interface_class(abc: &Abc, class_index: i32) -> bool {
    if class_index < 0 {
        return false;
    }
    abc.instances
        .get(usize::try_from(class_index).unwrap_or(usize::MAX))
        .is_some_and(|instance| instance.flags & CLASS_INTERFACE != 0)
}

fn plain_name(pool: &Avm2ConstantPool, trait_: &Trait) -> String {
    pool.multiname_get_name(
        i32::try_from(trait_.name).unwrap_or(0),
        &HashSet::new(),
        &[],
        false,
        true,
    )
}

/// Read-only inputs of [`method_trait_body`].
pub struct MethodTraitBodyInputs<'a> {
    pub abc: &'a Rc<Abc>,
    pub abc_index: &'a AbcIndexing,
    pub trait_: &'a Trait,
    pub swf_version: i32,
    pub is_static: bool,
    pub class_index: i32,
    pub script_index: i32,
    pub fully_qualified_names: &'a [DottedChain],
}

/// Mutable outputs of [`method_trait_body`].
pub struct MethodTraitBodyOutputs<'a> {
    pub convert_data: &'a mut ConvertData,
}

/// Converted method body with its naming context (Java
/// `TraitMethodGetterSetter` body part, with cache reuse
/// and prepass conversion). `None` when the method has no
/// body. During the prepass the returned body is empty
/// (conversion side effects only; the statement is
/// discarded by the prepass caller).
#[must_use]
pub fn method_trait_body(
    inputs: &MethodTraitBodyInputs<'_>,
    outputs: &mut MethodTraitBodyOutputs<'_>,
) -> Option<As3MethodBody> {
    let abc = inputs.abc;
    let abc_index = inputs.abc_index;
    let trait_ = inputs.trait_;
    let swf_version = inputs.swf_version;
    let is_static = inputs.is_static;
    let class_index = inputs.class_index;
    let script_index = inputs.script_index;
    let fully_qualified_names = inputs.fully_qualified_names;
    let convert_data = &mut *outputs.convert_data;
    let key = MethodCacheKey {
        method: trait_.method_info(),
        class_index,
        script_index,
        is_static,
        initializer: 0,
    };
    let body_rc = find_body(abc, trait_.method_info())?;
    let cached = if let Some(cached) = convert_data.cached_method(&key) {
        cached
    } else {
        let body = (*body_rc).clone();
        let mut seen_methods: HashSet<i32> = HashSet::new();
        let used_deobfuscations: HashSet<String> = HashSet::new();
        let (items, local_reg_names) =
            convert_method_body_items_with_names(ConvertMethodBodyItemsWithNamesArgs {
                abc,
                abc_index,
                body: &body,
                swf_version,
                script_index,
                class_index,
                convert_data,
                call_stack: vec![body_rc.clone()],
                path: "",
                fully_qualified_names,
                is_static,
                initializer_type: 0,
                init_traits: Some(Vec::new()),
                seen_methods: &mut seen_methods,
                used_deobfuscations: &used_deobfuscations,
            });
        convert_data.store_method(
            key,
            CachedMethod {
                body: items,
                seen_methods,
                used_deobfuscations,
                local_reg_names,
            },
        )
    };
    if convert_data.prepass {
        return Some(As3MethodBody::empty());
    }
    let body = (*body_rc).clone();
    Some(As3MethodBody {
        fully_qualified_names: adjusted_fqn(
            abc,
            fully_qualified_names,
            &body.traits,
            &cached.used_deobfuscations,
        ),
        reg_names: cached.local_reg_names.clone(),
        used_deobfuscations: cached.used_deobfuscations.clone(),
        body: cached.body.clone(),
    })
}

/// Arguments for [`signature_parts`].
struct SignaturePartsArgs<'a> {
    pub abc: &'a Rc<Abc>,
    pub pool: &'a Avm2ConstantPool,
    pub trait_: &'a Trait,
    pub is_static: bool,
    pub inside_interface: bool,
    pub class_index: i32,
    pub script_index: i32,
    pub fully_qualified_names: &'a [DottedChain],
    pub add_kind: &'a str,
    pub native_first: bool,
}

#[must_use]
fn signature_parts(
    args: &SignaturePartsArgs,
) -> (
    String,
    String,
    Vec<crate::ir::As3Param>,
    Option<String>,
    bool,
) {
    let SignaturePartsArgs {
        abc,
        pool,
        trait_,
        is_static,
        inside_interface,
        class_index,
        script_index,
        fully_qualified_names,
        add_kind,
        native_first,
    } = *args;
    let method = abc
        .methods
        .get(usize::try_from(trait_.method_info()).unwrap_or(usize::MAX));
    let body_ref = find_body(abc, trait_.method_info());
    let is_native = method.is_some_and(|m| m.flags & FLAG_NATIVE != 0);
    let base = modifiers_string(
        abc,
        pool,
        trait_,
        is_static,
        inside_interface,
        class_index,
        script_index,
    );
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

/// Arguments for [`method_trait_stmt`].
pub struct MethodTraitStmtArgs<'a> {
    pub abc: &'a Rc<Abc>,
    pub abc_index: &'a AbcIndexing,
    pub trait_: &'a Trait,
    pub convert_data: &'a mut ConvertData,
    pub swf_version: i32,
    pub is_static: bool,
    pub class_index: i32,
    pub script_index: i32,
    pub inside_interface: bool,
    pub fully_qualified_names: &'a [DottedChain],
    pub generated: &'a mut GeneratedNamespaces,
}

/// Method/getter/setter trait declaration statement.
#[must_use]
pub fn method_trait_stmt(args: MethodTraitStmtArgs) -> Stmt {
    let MethodTraitStmtArgs {
        abc,
        abc_index,
        trait_,
        convert_data,
        swf_version,
        is_static,
        class_index,
        script_index,
        inside_interface,
        fully_qualified_names,
        generated,
    } = args;
    let _ = generated;
    let pool = Avm2ConstantPool::new(abc.clone());
    let (kind, add_kind) = match trait_.tag() {
        2 => (As3MethodKind::Getter, "get "),
        3 => (As3MethodKind::Setter, "set "),
        _ => (As3MethodKind::Function, ""),
    };
    let (modifiers, name, parameters, return_type, has_body) =
        signature_parts(&SignaturePartsArgs {
            abc,
            pool: &pool,
            trait_,
            is_static,
            inside_interface,
            class_index,
            script_index,
            fully_qualified_names,
            add_kind,
            native_first: false,
        });
    let body = if is_interface_class(abc, class_index) || !has_body {
        None
    } else {
        Some(
            method_trait_body(
                &MethodTraitBodyInputs {
                    abc,
                    abc_index,
                    trait_,
                    swf_version,
                    is_static,
                    class_index,
                    script_index,
                    fully_qualified_names,
                },
                &mut MethodTraitBodyOutputs { convert_data },
            )
            .unwrap_or_default(),
        )
    };
    // The token form stripped the `get `/`set ` prefix for
    // the function item and re-added it for signatures; the
    // IR node stores the bare name and the printer re-adds.
    let name = match kind {
        As3MethodKind::Getter => name.strip_prefix("get ").unwrap_or(&name).to_string(),
        As3MethodKind::Setter => name.strip_prefix("set ").unwrap_or(&name).to_string(),
        As3MethodKind::Function => name,
    };
    Stmt::As3Method {
        modifiers: Rc::from(modifiers.as_str()),
        name: Rc::from(name.as_str()),
        kind,
        parameters,
        return_type: return_type.as_ref().map(|ty| Rc::from(ty.as_str())),
        body: body.map(Box::new),
        metadata: metadata_entries(abc, &pool, trait_),
    }
}

/// Arguments for [`function_trait_stmt`].
pub struct FunctionTraitStmtArgs<'a> {
    pub abc: &'a Rc<Abc>,
    pub abc_index: &'a AbcIndexing,
    pub trait_: &'a Trait,
    pub convert_data: &'a mut ConvertData,
    pub swf_version: i32,
    pub is_static: bool,
    pub class_index: i32,
    pub script_index: i32,
    pub inside_interface: bool,
    pub fully_qualified_names: &'a [DottedChain],
    pub generated: &'a mut GeneratedNamespaces,
}

/// Function trait declaration statement.
#[must_use]
pub fn function_trait_stmt(args: FunctionTraitStmtArgs) -> Stmt {
    let FunctionTraitStmtArgs {
        abc,
        abc_index,
        trait_,
        convert_data,
        swf_version,
        is_static,
        class_index,
        script_index,
        inside_interface,
        fully_qualified_names,
        generated,
    } = args;
    let _ = generated;
    let pool = Avm2ConstantPool::new(abc.clone());
    let (modifiers, name, parameters, return_type, _) = signature_parts(&SignaturePartsArgs {
        abc,
        pool: &pool,
        trait_,
        is_static,
        inside_interface,
        class_index,
        script_index,
        fully_qualified_names,
        add_kind: "",
        native_first: true,
    });
    let body = method_trait_body(
        &MethodTraitBodyInputs {
            abc,
            abc_index,
            trait_,
            swf_version,
            is_static,
            class_index,
            script_index,
            fully_qualified_names,
        },
        &mut MethodTraitBodyOutputs { convert_data },
    )
    .unwrap_or_default();
    Stmt::As3Method {
        modifiers: Rc::from(modifiers.as_str()),
        name: Rc::from(name.as_str()),
        kind: As3MethodKind::Function,
        parameters,
        return_type: return_type.as_ref().map(|ty| Rc::from(ty.as_str())),
        body: Some(Box::new(body)),
        metadata: metadata_entries(abc, &pool, trait_),
    }
}
