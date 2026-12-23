// SPDX-License-Identifier: LGPL-3.0-or-later
//! Property/content collection of
//! `mod::generate_mxml_trait` (split for the layout
//! limit).

use ash_abc_core::structured::Trait;

use crate::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::abc::types::traits::trait_convert::script_pack::ScriptPack;
use ffdec_graph::ir::query::call_parts;
use ffdec_graph::ir::query::const_ecma_value;
use ffdec_graph::ir::query_stmt::stmt_assign_parts;

use super::mxml_methods::{handle_mxml_arr_method, handle_mxml_method};
use super::mxml_tag::{get_tag_name_named, matching_method_traits_by_name};
use super::{Namespaces, convert_for_mxml, ecma_to_string, render_element};

/// Shared context of [`mxml_trait_content`].
pub(super) struct MxmlTraitCtx<'a> {
    pub(super) abc_index: &'a AbcIndexing,
    pub(super) namespaces: &'a mut Namespaces,
    pub(super) pack: &'a ScriptPack,
    pub(super) swf_version: i32,
    pub(super) deobfuscation_mode: i32,
}

/// Property/content collection of
/// `mod::generate_mxml_trait`.
pub(super) fn mxml_trait_content(
    ctx: &mut MxmlTraitCtx<'_>,
    class_index: i32,
    super_index: i32,
    init_method: u32,
    trait_: &Trait,
) -> (Vec<(String, String)>, String) {
    let mut tag_prop: Vec<(String, String)> = Vec::new();
    let mut tag_content = String::new();
    let items = convert_for_mxml(
        ctx.abc_index,
        ctx.pack,
        init_method,
        class_index,
        trait_,
        ctx.swf_version,
        ctx.deobfuscation_mode,
    );
    for item in &items.stmts {
        let Some((target, value, init_property)) = stmt_assign_parts(item) else {
            continue;
        };
        if !init_property {
            continue;
        }
        let ffdec_graph::ir::ExprKind::Member {
            base: Some(base),
            eval_name: Some(prop_name),
            ..
        } = &target.kind
        else {
            continue;
        };
        if !matches!(base.kind, ffdec_graph::ir::ExprKind::This { .. }) {
            continue;
        }
        let prop_name = prop_name.to_string();
        let Some(val) = value.as_ref() else {
            continue;
        };
        if let Some((_receiver, Some(call_name), _args)) = call_parts(val) {
            let subtag = get_tag_name_named(ctx.pack, super_index, &prop_name, ctx.namespaces);
            let mut inner = String::new();
            for matched in matching_method_traits_by_name(ctx.pack, class_index, &call_name) {
                inner.push_str(&handle_mxml_method(
                    ctx.swf_version,
                    ctx.abc_index,
                    ctx.namespaces,
                    ctx.pack,
                    class_index,
                    matched,
                    ctx.deobfuscation_mode,
                ));
            }
            tag_content.push_str(&render_element(&subtag, &[], Some(&inner)));
        } else if let ffdec_graph::ir::ExprKind::New { callee, args } = &val.kind {
            if let ffdec_graph::ir::ExprKind::Member { display, .. } = &callee.kind {
                let qualified = display.replace("::", ".");
                if qualified == "mx.core.DeferredInstanceFromFunction"
                    && let Some(arg) = args.first()
                    && let ffdec_graph::ir::ExprKind::Member {
                        base: Some(arg_base),
                        eval_name: Some(gp_name),
                        ..
                    } = &arg.kind
                    && matches!(arg_base.kind, ffdec_graph::ir::ExprKind::This { .. })
                {
                    for matched in matching_method_traits_by_name(ctx.pack, class_index, gp_name) {
                        tag_content.push_str(&handle_mxml_arr_method(
                            ctx.swf_version,
                            ctx.abc_index,
                            ctx.namespaces,
                            ctx.pack,
                            class_index,
                            matched,
                            ctx.deobfuscation_mode,
                        ));
                    }
                }
            }
        } else {
            tag_prop.push((prop_name.clone(), ecma_to_string(const_ecma_value(val))));
        }
    }
    (tag_prop, tag_content)
}
