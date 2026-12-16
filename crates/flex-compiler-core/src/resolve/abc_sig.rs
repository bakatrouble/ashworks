//! ABC trait signature types for argument coercion
//! (`MemberDetail.param_types`/`value_type`): printed dotted
//! forms from ABC methods/slots, `?` optional, `...` rest.

use super::abc_parse::{Pool, multiname_qname};

/// Parameter/value types for one trait, from its ABC method or
/// slot type (`ConstantEvaluator` argument-coercion expected types,
/// `ArgumentListNode`): printed dotted forms, `*` for any/rest.
pub(crate) fn trait_sig_types(
    pool: &Pool,
    methods: &[swf::avm2::types::Method],
    kind: &swf::avm2::types::TraitKind,
) -> (Vec<String>, Option<String>, bool) {
    use swf::avm2::types::{MethodFlags, TraitKind};
    let type_name =
        |index: swf::avm2::types::Index<swf::avm2::types::Multiname>| multiname_qname(pool, index);
    let method_sig = |index: swf::avm2::types::Index<swf::avm2::types::Method>| {
        // `Index<Method>` is already a 0-based vec index in this
        // reader (same convention as `abc_meta::member_info`).
        let Some(method) = methods.get(index.0 as usize) else {
            return (Vec::new(), None);
        };
        let rest = method.flags.contains(MethodFlags::NEED_REST);
        let last = method.params.len().saturating_sub(1);
        // Native varargs methods (`Array.push`) carry the rest flag
        // with no declared parameter entries.
        if rest && method.params.is_empty() {
            return (vec!["...".to_string()], type_name(method.return_type));
        }
        let params = method
            .params
            .iter()
            .enumerate()
            .map(|(at, param)| {
                if rest && at == last {
                    "...".to_string()
                } else {
                    let ty = type_name(param.kind).unwrap_or_else(|| "*".to_string());
                    if param.default_value.is_some() {
                        format!("?{ty}")
                    } else {
                        ty
                    }
                }
            })
            .collect();
        (params, type_name(method.return_type))
    };
    match kind {
        TraitKind::Slot { type_name: at, .. } | TraitKind::Const { type_name: at, .. } => {
            (Vec::new(), type_name(*at), false)
        }
        TraitKind::Method { method, .. } => {
            let (params, value) = method_sig(*method);
            (params, value, true)
        }
        TraitKind::Function { function, .. } => {
            let (params, value) = method_sig(*function);
            (params, value, true)
        }
        TraitKind::Getter { method, .. } => {
            let (_, value) = method_sig(*method);
            (Vec::new(), value, false)
        }
        TraitKind::Setter { method, .. } => {
            let (params, _) = method_sig(*method);
            (params, None, false)
        }
        TraitKind::Class { .. } => (Vec::new(), None, false),
    }
}

/// Merge one trait into the detail list by (name, static).
#[allow(
    clippy::too_many_arguments,
    reason = "single call site merging ABC trait parts (kind/static/signature); bundling would obscure the merge"
)]
pub(crate) fn merge_trait_detail(
    details: &mut Vec<asc_frontend::typed::MemberDetail>,
    name: &str,
    namespaces: Vec<asc_frontend::typed::NamespaceView>,
    kind: &swf::avm2::types::TraitKind,
    is_static: bool,
    is_final: bool,
    param_types: Vec<String>,
    value_type: Option<String>,
    is_method_trait: bool,
) {
    use asc_frontend::typed::MemberDetail;
    use swf::avm2::types::TraitKind;
    // A const trait whose ABC default value is the null constant
    // (`ConstantEvaluator.java:935-967` defined-class/function gate).
    let init_null = matches!(
        kind,
        TraitKind::Const {
            value: Some(swf::avm2::types::DefaultValue::Null),
            ..
        }
    );
    let (has_get, has_set, has_method, is_const, is_data) = match kind {
        TraitKind::Slot { .. } => (true, true, false, false, true),
        TraitKind::Const { .. } => (true, false, false, true, true),
        TraitKind::Getter { .. } => (true, false, false, false, false),
        TraitKind::Setter { .. } => (false, true, false, false, false),
        TraitKind::Method { .. } | TraitKind::Function { .. } => (false, false, true, false, false),
        TraitKind::Class { .. } => return,
    };
    // Merge key includes the data/accessor group: a slot and an
    // accessor pair sharing a name (different namespaces) must not
    // collapse into one detail (kind checks key on `is_data`).
    if let Some(existing) = details
        .iter_mut()
        .find(|d| d.name == name && d.is_static == is_static && d.is_data == is_data)
    {
        for ns in namespaces {
            if !existing.namespaces.contains(&ns) {
                existing.namespaces.push(ns);
            }
        }
        existing.has_get |= has_get;
        existing.has_set |= has_set;
        existing.has_method |= has_method;
        existing.is_const |= is_const;
        existing.init_null |= init_null;
        existing.is_final |= is_final;
        if (is_method_trait || existing.param_types.is_empty()) && !param_types.is_empty() {
            existing.param_types.clone_from(&param_types);
        }
        if existing.value_type.is_none() {
            existing.value_type.clone_from(&value_type);
        }
    } else {
        details.push(MemberDetail {
            name: name.to_string(),
            namespaces,
            has_get,
            has_set,
            has_method,
            is_static,
            is_const,
            is_final,
            is_data,
            param_types,
            value_type,
            init_null,
        });
    }
}
