// SPDX-License-Identifier: LGPL-3.0-or-later
//! Accessor/token impls of `NewFunctionAvm2Item`
//! (split of `mod` for the layout limit).

use ash_ast::as3::ast::{Expr as As3Expr, ExprKind as As3ExprKind};

use crate::flash::abc::avm2::avm2_code::method_asm::param_str_text;
use crate::flash::abc::avm2::avm2_code::method_asm::return_type_raw;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::method_body::method_body_source_full;
use crate::flash::abc::types::method_body::source::MethodBodySourceFullInputs;
use crate::flash::abc::types::traits::trait_convert::script_pack::find_body_rc;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::graph_target_item::TargetBase;
use crate::graph::item_arena::{ItemArena, ItemId, ItemRc, alloc_current};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::type_item::TypeItem;

use super::{NestedItemsArgs, NewFunctionAvm2Item};

impl NewFunctionAvm2Item {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.avm2.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        if state.seen_methods.contains(&self.method_index) {
            let text = format!(
                "undefined /* recursive function reference (id={}) */",
                self.method_index
            );
            return ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Placeholder(text)));
        }
        // Java NewFunctionAVM2Item.appendTo (:114-144):
        // header via MethodInfo.getParamStr /
        // getReturnTypeStr, body via convert + toString.
        let body_rc = find_body_rc(&self.abc, self.method_index.cast_unsigned());
        let method = self
            .abc
            .methods
            .get(usize::try_from(self.method_index).unwrap_or(usize::MAX));
        let function_name = &self.function_name;
        let name_toks: String = if function_name.is_empty() {
            String::new()
        } else {
            format!(" {function_name}")
        };
        let pool = Avm2ConstantPool::new(self.abc.clone());
        let params_toks: String = if let (Some(method), Some(body)) = (method, body_rc.as_deref()) {
            param_str_text(
                &pool,
                &self.abc,
                method,
                Some(body),
                &state.fully_qualified_names,
            )
        } else {
            String::new()
        };
        let return_toks: String = method.map_or_else(String::new, |method| {
            return_type_raw(&pool, method, &state.fully_qualified_names)
        });
        let mut body_text = String::new();
        if let Some(body) = &body_rc {
            let empty_index;
            let indexing = if let Some(index) = &shared.abc_index {
                index.as_ref()
            } else {
                empty_index = AbcIndexing::new();
                &empty_index
            };
            let mut seen = state.seen_methods.clone();
            let mut call_stack = state.call_stack.clone();
            call_stack.push(body.clone());
            let path = format!("{}/inner", self.path);
            let items = self.nested_items(
                body,
                indexing,
                shared,
                state,
                NestedItemsArgs {
                    seen: &mut seen,
                    call_stack: &call_stack,
                    path: &path,
                },
            );
            // Java toString classIndex is localData.classIndex
            // (:138), not the item field used by convert above.
            body_text = method_body_source_full(
                &seen,
                &state.used_deobfuscations,
                shared.heuristic_local_names,
                shared.deobfuscation_mode,
                &MethodBodySourceFullInputs {
                    abc: &self.abc,
                    body,
                    converted: &items,
                    swf_version: shared.swf_version,
                    script_index: self.script_index,
                    class_index: shared.class_index,
                    call_stack,
                    fully_qualified_names: &state.fully_qualified_names,
                },
            );
        }
        match super::params::function_def(function_name, &params_toks, &return_toks, &body_text) {
            Some(def) => {
                ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Function(Box::new(def))))
            }
            None => ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Placeholder(format!(
                "function{name_toks}({params_toks}):{return_toks} {{\n{body_text}\n}}"
            )))),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        // Java: assuming isEmpty is called only for
        // commands — do not allow functions with empty
        // names as commands.
        self.function_name.is_empty()
    }

    pub(crate) fn has_return_value() -> bool {
        true
    }

    pub(crate) fn return_type(_self_id: ItemId) -> ItemId {
        alloc_current(Box::new(TypeItem::from_chain(DottedChain::function())))
    }

    pub(crate) fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_item::<NewFunctionAvm2Item>()
            .is_some_and(|other_item| {
                self.method_index == other_item.method_index
                    && self.function_name == other_item.function_name
            })
    }

    pub(crate) fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    pub(crate) fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}
