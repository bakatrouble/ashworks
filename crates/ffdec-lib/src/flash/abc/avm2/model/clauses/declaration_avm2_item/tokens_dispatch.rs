// SPDX-License-Identifier: LGPL-3.0-or-later
//! Second/third dispatch groups of
//! `DeclarationAVM2Item::tokens` (split of `mod.rs`
//! for the layout limit).

use ash_ast::as3::ast::{
    Expr as As3Expr, Stmt as As3Stmt, StmtKind as As3StmtKind, TypeRef, VarBinding, VarDef,
};
use ash_ids::Symbol;

use crate::graph::graph_target_item::GraphTargetItem;

use crate::flash::abc::avm2::instructions::set_type_ins::handle_set_coerce;
use crate::flash::abc::avm2::model::avm2_item::local_reg_name;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
use crate::flash::abc::avm2::model::set_slot_avm2_item::SetSlotAvm2Item;
use crate::flash::identifiers_deobfuscation::print::print_identifier;

use crate::graph::item_arena::with_item;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::token_render::as3_type_ref;
use crate::graph::unit_arena::must_rc;

use super::super::declaration_traits::declared_type_of;
use super::DeclarationAvm2Item;

impl DeclarationAvm2Item {
    #[must_use]
    pub fn tokens_for_set_local(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        let assignment_rc = must_rc(self.assignment);
        if let Some(set_local) = assignment_rc.as_item::<SetLocalAvm2Item>() {
            let local_name = local_reg_name(
                &state.local_reg_names,
                set_local.reg_index,
                &state.used_deobfuscations,
            );
            // Java DeclarationAVM2Item (:145-152).
            {
                let mut src_data = self.base().src_data_mut();
                src_data.local_name = Some(local_name.clone());
                src_data.declaration = true;
                src_data.reg_index = set_local.reg_index;
                src_data.declared_type = Some(declared_type_of(self.type_item));
            }
            let set_item = set_local;
            let type_toks: String = self.type_item.as_ref().map_or_default(|type_item| {
                with_item(*type_item, |item| {
                    item.tokens_try_with(*type_item, shared, state, "", false)
                })
                .unwrap_or_default()
                .render_as3()
            });
            let init: Option<As3Expr> = if self.show_value() {
                set_item.get_value().and_then(|value| {
                    // Java: SetTypeIns.handleSetCoerce(val, type).
                    with_item(handle_set_coerce(value, self.type_item), |item| {
                        item.tokens_try_with(
                            handle_set_coerce(value, self.type_item),
                            shared,
                            state,
                            "",
                            false,
                        )
                    })
                    .map(ItemTokens::expr_as3)
                })
            } else {
                None
            };
            return var_stmt_tokens(&local_name, Some(as3_type_ref(&type_toks)), init);
        }
        if let Some(set_slot) = assignment_rc.as_item::<SetSlotAvm2Item>() {
            // Java DeclarationAVM2Item (:163-169).
            {
                let mut src_data = self.base().src_data_mut();
                src_data.local_name = Some(set_slot.get_name_as_str(shared, state));
                src_data.declaration = true;
                src_data.declared_type = Some(declared_type_of(self.type_item));
            }
            let set_item = set_slot;
            let type_toks: String = self.type_item.as_ref().map_or_default(|type_item| {
                with_item(*type_item, |item| {
                    item.tokens_try_with(*type_item, shared, state, "", false)
                })
                .unwrap_or_default()
                .render_as3()
            });
            let init: Option<As3Expr> = if self.show_value() {
                set_item.get_value().and_then(|value| {
                    // Java: SetTypeIns.handleSetCoerce(val, type).
                    with_item(handle_set_coerce(value, self.type_item), |item| {
                        item.tokens_try_with(
                            handle_set_coerce(value, self.type_item),
                            shared,
                            state,
                            "",
                            false,
                        )
                    })
                    .map(ItemTokens::expr_as3)
                })
            } else {
                None
            };
            return var_stmt_tokens(
                &set_slot.name_tokens(shared, state).render_as3(),
                Some(as3_type_ref(&type_toks)),
                init,
            );
        }
        self.tokens_for_set_property(shared, state)
    }

    #[must_use]
    pub fn tokens_for_set_property(
        &self,
        shared: &SharedContext,
        state: &RenderState,
    ) -> ItemTokens {
        let assignment_rc = must_rc(self.assignment);
        if let Some(set_property) = assignment_rc.as_item::<SetPropertyAvm2Item>() {
            let resolved_name = must_rc(set_property.property_name)
                .as_item::<FullMultinameAvm2Item>()
                .and_then(|item| item.resolved_multiname_name.clone());
            // Java DeclarationAVM2Item (:184-190): src-data
            // localName = resolvedMultinameName; printed via
            // printIdentifier (SWF None + cloned used set).
            {
                let mut src_data = self.base().src_data_mut();
                src_data.local_name.clone_from(&resolved_name);
                src_data.declaration = true;
                src_data.declared_type = Some(declared_type_of(self.type_item));
            }
            let mut used = state.used_deobfuscations.clone();
            let printed = print_identifier(
                None,
                &mut used,
                true,
                resolved_name.as_deref().unwrap_or(""),
                &[],
            );
            let set_item = set_property;
            let type_toks: String = self.type_item.as_ref().map_or_default(|type_item| {
                with_item(*type_item, |item| {
                    item.tokens_try_with(*type_item, shared, state, "", false)
                })
                .unwrap_or_default()
                .render_as3()
            });
            let init: Option<As3Expr> = if self.show_value() {
                set_item.get_value().and_then(|value| {
                    // Java: SetTypeIns.handleSetCoerce(val, type).
                    with_item(handle_set_coerce(value, self.type_item), |item| {
                        item.tokens_try_with(
                            handle_set_coerce(value, self.type_item),
                            shared,
                            state,
                            "",
                            false,
                        )
                    })
                    .map(ItemTokens::expr_as3)
                })
            } else {
                None
            };
            return var_stmt_tokens(&printed, Some(as3_type_ref(&type_toks)), init);
        }
        let assignment_toks = with_item(self.assignment, |item| {
            item.tokens_try_with(self.assignment, shared, state, "", false)
                .render_as3()
        })
        .unwrap_or_default();
        let type_toks: String = self.type_item.as_ref().map_or_default(|type_item| {
            with_item(*type_item, |item| {
                item.tokens_try_with(*type_item, shared, state, "", false)
            })
            .unwrap_or_default()
            .render_as3()
        });
        var_stmt_tokens(&assignment_toks, Some(as3_type_ref(&type_toks)), None)
    }
}

/// One-binding `var` statement fragment (Java
/// `var <name>:<type> [= <value>]` appends).
pub(super) fn var_stmt_tokens(
    name: &str,
    ty: Option<TypeRef>,
    init: Option<As3Expr>,
) -> ItemTokens {
    let binding = VarBinding::new(Symbol::intern(name))
        .with_type(ty)
        .with_init(init);
    ItemTokens::as3_stmt(As3Stmt::new(As3StmtKind::Var(VarDef::new(
        false,
        vec![binding],
    ))))
}
