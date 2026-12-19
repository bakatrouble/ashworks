// SPDX-License-Identifier: LGPL-3.0-or-later
//! MXML method scans (split of `mxml` for the
//! layout gate): Java `handleMxmlMethod`
//! (AS3ScriptExporter.java:138-211) and
//! `handleMxmlArrMethod` (:213-251) over the
//! converted method bodies (IR form).

use std::fmt::Write as _;

use abc::structured::Trait;

use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::traits::trait_convert::script_pack::ScriptPack;
use crate::flash::xfl::initializer_analysis::{stmt_assign_parts, uncoerced};
use crate::ir::query;
use crate::ir::{ExprKind, ExprRef, Stmt};

use super::{
    Namespaces, convert_for_mxml, ecma_to_string, get_tag_name_for_member,
    matching_method_traits_by_name,
};

/// Declared set-local `(reg, value)` of a statement.
fn declared_set_local(stmt: &Stmt) -> Option<(i32, ExprRef)> {
    match stmt {
        Stmt::AssignLocal {
            reg,
            value: Some(value),
            declared: true,
            ..
        } => Some((*reg, value.clone())),
        Stmt::Expr(e) => {
            if let ExprKind::AssignLocal {
                reg,
                value: Some(value),
                declared_ty: Some(_),
                ..
            } = &e.kind
            {
                Some((*reg, value.clone()))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// MXML for one method's constructed object (Java
/// `handleMxmlMethod`, AS3ScriptExporter.java:138-211).
#[allow(
    clippy::too_many_lines,
    reason = "single Java method port (handleMxmlMethod)"
)]
pub(super) fn handle_mxml_method(
    swf_version: i32,
    abc_index: &AbcIndexing,
    namespaces: &mut Namespaces,
    pack: &ScriptPack,
    class_index: i32,
    trait_: &Trait,
    deobfuscation_mode: i32,
) -> String {
    let mut out = String::new();
    let items = convert_for_mxml(
        abc_index,
        pack,
        trait_.method_info(),
        class_index,
        trait_,
        swf_version,
        deobfuscation_mode,
    );
    let Some(first) = items.stmts.first() else {
        return out;
    };
    let Some((asg_reg, value)) = declared_set_local(first) else {
        return out;
    };
    let ExprKind::Coerce { value: inner, .. } = &value.kind else {
        return out;
    };
    let ExprKind::New { callee, .. } = &inner.kind else {
        return out;
    };
    let ExprKind::Member {
        eval_name: Some(_), ..
    } = &callee.kind
    else {
        return out;
    };
    let tag_name = get_tag_name_for_member(callee, namespaces);
    let mut props = String::new();
    let mut tag_content = String::new();
    for item in items.stmts.iter().skip(1) {
        let Some((target, val, init_property)) = stmt_assign_parts(item) else {
            continue;
        };
        if init_property {
            continue;
        }
        let ExprKind::Member {
            base: Some(base),
            eval_name: Some(prop_name),
            ..
        } = &target.kind
        else {
            continue;
        };
        if !matches!(&base.kind, ExprKind::Local { reg, .. } if *reg == asg_reg) {
            continue;
        }
        let prop_name = prop_name.to_string();
        let Some(val) = val.as_ref() else {
            continue;
        };
        if let Some((_receiver, Some(call_name), _args)) = query::call_parts(val) {
            for matched in matching_method_traits_by_name(pack, class_index, &call_name) {
                tag_content.push_str(&handle_mxml_method(
                    swf_version,
                    abc_index,
                    namespaces,
                    pack,
                    class_index,
                    matched,
                    deobfuscation_mode,
                ));
            }
        } else if matches!(val.kind, ExprKind::New { .. }) {
            // Java: //??? (no-op)
        } else {
            let _ = write!(
                props,
                " {prop_name}=\"{}\"",
                ecma_to_string(query::const_ecma_value(val))
            );
        }
    }
    out.push('<');
    out.push_str(&tag_name);
    out.push_str(&props);
    if tag_content.is_empty() {
        out.push_str(" />");
    } else {
        out.push('>');
        out.push_str(&tag_content);
        out.push_str("</");
        out.push_str(&tag_name);
        out.push('>');
    }
    out
}

/// MXML for an array-returning method (Java
pub(super) fn handle_mxml_arr_method(
    swf_version: i32,
    abc_index: &AbcIndexing,
    namespaces: &mut Namespaces,
    pack: &ScriptPack,
    class_index: i32,
    trait_: &Trait,
    deobfuscation_mode: i32,
) -> String {
    let mut out = String::new();
    let items = convert_for_mxml(
        abc_index,
        pack,
        trait_.method_info(),
        class_index,
        trait_,
        swf_version,
        deobfuscation_mode,
    );
    let Some(first) = items.stmts.first() else {
        return out;
    };
    let Some((_reg, value)) = declared_set_local(first) else {
        return out;
    };
    let ExprKind::ArrayLit(values) = &uncoerced(&value).kind else {
        return out;
    };
    for entry in values {
        let Some((receiver, Some(call_name), _args)) = query::call_parts(entry) else {
            continue;
        };
        if !matches!(receiver.kind, ExprKind::This { .. }) {
            continue;
        }
        for matched in matching_method_traits_by_name(pack, class_index, &call_name) {
            out.push_str(&handle_mxml_method(
                swf_version,
                abc_index,
                namespaces,
                pack,
                class_index,
                matched,
                deobfuscation_mode,
            ));
        }
    }
    out
}
