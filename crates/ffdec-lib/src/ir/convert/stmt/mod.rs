// SPDX-License-Identifier: LGPL-3.0-or-later
//! Converter: statement families (if-inversion applied once).

use std::rc::Rc;

use crate::graph::unit_arena::must_rc;

use crate::flash::abc::avm2::model::clauses::declaration_avm2_item::DeclarationAvm2Item;
use crate::flash::abc::avm2::model::clauses::for_each_in_avm2_item::ForEachInAvm2Item;
use crate::flash::abc::avm2::model::clauses::for_in_avm2_item::ForInAvm2Item;
use crate::flash::abc::avm2::model::return_value_avm2_item::ReturnValueAvm2Item;
use crate::flash::abc::avm2::model::return_void_avm2_item::ReturnVoidAvm2Item;
use crate::flash::abc::avm2::model::set_slot_avm2_item::SetSlotAvm2Item;
use crate::flash::abc::avm2::model::throw_avm2_item::ThrowAvm2Item;
use crate::flash::abc::avm2::model::with_avm2_item::WithAvm2Item;
use crate::flash::abc::avm2::model::with_end_avm2_item::WithEndAvm2Item;
use crate::flash::action::model::action_item::{is_valid_name, print_identifier};
use crate::flash::action::model::clauses::for_in_action_item::ForInActionItem;
use crate::flash::action::model::clauses::if_frame_loaded_action_item::IfFrameLoadedActionItem;
use crate::flash::action::model::clauses::tell_target_action_item::TellTargetActionItem;
use crate::flash::action::model::clauses::try_action_item::TryActionItem;
use crate::flash::action::model::clauses::with_action_item::WithActionItem;
use crate::flash::action::model::define_local_action_item::DefineLocalActionItem;
use crate::flash::action::model::direct_value_action_item::DirectValueActionItem;
use crate::flash::action::model::exit_items::{ReturnActionItem, ThrowActionItem};
use crate::flash::action::model::get_variable_action_item::GetVariableActionItem;
use crate::flash::action::model::post_increment_action_item::{
    PostDecrementActionItem, PostIncrementActionItem,
};
use crate::flash::action::model::set_member_action_item::SetMemberActionItem;
use crate::flash::action::model::set_property_action_item::SetPropertyActionItem;
use crate::flash::action::model::set_type_action_item::SetTypeActionItem;
use crate::flash::action::model::set_variable_action_item::SetVariableActionItem;
use crate::flash::action::model::store_register_action_item::StoreRegisterActionItem;
use crate::flash::action::model::temporary_register_mark::TemporaryRegisterMark;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::block_item::BlockItem;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::comment_item::CommentItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::doc_comment_item::DocCommentItem;
use crate::graph::model::dowhile_item::DoWhileItem;
use crate::graph::model::empty_command::EmptyCommand;
use crate::graph::model::for_item::ForItem;
use crate::graph::model::goto_item::GotoItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::label_item::LabelItem;
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::script_end_item::ScriptEndItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;
use crate::graph::model::universal_loop_item::UniversalLoopItem;
use crate::graph::model::while_item::WhileItem;

use super::{ConvertCtx, convert_expr, has_children};
use crate::ir::expr::ExprKind;
use crate::ir::{Catch, Dialect, ExprRef, Stmt};

mod clauses;
mod helpers;
use helpers::{
    collect_captured_temps, convert_try, list_ids, opt_exprs_ids, set_type_object,
    strip_quotes_expr, text_stmt,
};
pub(crate) use helpers::{convert_list, convert_trimmed};

#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "statement dispatch chain"
)]
fn convert_stmt(ctx: &mut ConvertCtx<'_>, item: &dyn GraphTargetItem) -> Vec<Stmt> {
    if let Some(stmts) = helpers::carrier_stmts(item) {
        return stmts;
    }
    let any = item.as_any();
    if let Some(while_item) = any.downcast_ref::<WhileItem>() {
        return vec![Stmt::While {
            cond: opt_exprs_ids(ctx, while_item.expression.as_deref()),
            body: list_ids(ctx, while_item.commands.as_deref()),
            label: while_item
                .label_used()
                .then_some(while_item.loop_base().loop_id()),
            line: while_item.get_line(),
            loop_id: while_item.loop_base().loop_id(),
        }];
    }
    if let Some(v) = any.downcast_ref::<WithAvm2Item>() {
        return vec![Stmt::With {
            target: convert_expr(ctx, v.scope.as_ref()),
            body: convert_list(
                ctx,
                &v.items
                    .iter()
                    .map(std::convert::AsRef::as_ref)
                    .collect::<Vec<_>>(),
            ),
        }];
    }
    if let Some(v) = any.downcast_ref::<UniversalLoopItem>() {
        let while_item = v.while_item();
        return vec![Stmt::UniversalLoop {
            cond: opt_exprs_ids(ctx, while_item.expression.as_deref()),
            body: list_ids(ctx, while_item.commands.as_deref()),
            label: while_item
                .label_used()
                .then_some(while_item.loop_base().loop_id()),
            loop_id: while_item.loop_base().loop_id(),
            line: while_item.get_line(),
        }];
    }
    if let Some(v) = any.downcast_ref::<WithActionItem>() {
        let target = convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.scope));
        let mut scoped = ctx.ld().clone();
        scoped.as2_class_member_scope = None;
        let previous = ctx.set_scoped_ld(scoped);
        let body = match crate::graph::item_arena::current_arena() {
            Some(arena) => {
                let arena = arena.borrow();
                let refs: Vec<&dyn GraphTargetItem> =
                    v.items.iter().map(|id| arena.get(*id)).collect();
                convert_list(ctx, &refs)
            }
            None => Vec::new(),
        };
        ctx.restore_ld(previous);
        return vec![Stmt::With { target, body }];
    }
    if let Some(v) = any.downcast_ref::<ForInActionItem>() {
        let define = crate::graph::unit_arena::must_rc(v.variable_name)
            .as_any()
            .downcast_ref::<StoreRegisterActionItem>()
            .is_some_and(|item| item.define);
        let variable = set_type_object(&**crate::graph::unit_arena::must_rc(v.variable_name)).map(
            |mut object| {
                if let Some(var) = object.as_any_mut().downcast_mut::<GetVariableActionItem>() {
                    var.print_obfuscated_name = true;
                }
                strip_quotes_expr(ctx, object.as_ref())
            },
        );
        let obj = convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.enum_variable));
        let body = match crate::graph::item_arena::current_arena() {
            Some(arena) => {
                let arena = arena.borrow();
                let refs: Vec<&dyn GraphTargetItem> =
                    v.commands.iter().map(|id| arena.get(*id)).collect();
                convert_list(ctx, &refs)
            }
            None => Vec::new(),
        };
        return vec![Stmt::As2ForIn {
            define,
            variable,
            obj,
            body,
            label: v.label_used().then_some(v.loop_id()),
        }];
    }
    if let Some(v) = any.downcast_ref::<IfFrameLoadedActionItem>() {
        return vec![Stmt::As2IfFrameLoaded {
            frame: convert_expr(ctx, &**v.get_frame()),
            body: match crate::graph::item_arena::current_arena() {
                Some(arena) => {
                    let arena = arena.borrow();
                    let refs: Vec<&dyn GraphTargetItem> =
                        v.get_actions().iter().map(|id| arena.get(*id)).collect();
                    convert_trimmed(ctx, &refs)
                }
                None => Vec::new(),
            },
            store_size: helpers::frame_loaded_store_size(item),
        }];
    }
    if let Some(v) = any.downcast_ref::<TellTargetActionItem>() {
        let (target, body) = match crate::graph::item_arena::current_arena() {
            Some(arena) => {
                let arena = arena.borrow();
                let target = convert_expr(ctx, arena.get(v.target));
                let refs: Vec<&dyn GraphTargetItem> =
                    v.commands.iter().map(|id| arena.get(*id)).collect();
                (target, convert_list(ctx, &refs))
            }
            None => (convert_expr(ctx, item), Vec::new()),
        };
        return vec![Stmt::As2TellTarget { target, body }];
    }
    if let Some(v) = any.downcast_ref::<TryActionItem>() {
        return convert_try(ctx, v);
    }
    if any.downcast_ref::<TemporaryRegisterMark>().is_some() {
        return vec![Stmt::Empty];
    }
    if let Some(v) = any.downcast_ref::<ReturnActionItem>() {
        return vec![Stmt::Return(v.value().map(|x| convert_expr(ctx, &**x)))];
    }
    if let Some(v) = any.downcast_ref::<ThrowActionItem>() {
        return vec![Stmt::Throw(convert_expr(ctx, &**v.value()))];
    }
    if let Some(v) = any.downcast_ref::<IfItem>() {
        return vec![super::stmt_if::convert_if(ctx, v)];
    }
    if let Some(v) = any.downcast_ref::<DoWhileItem>() {
        return vec![Stmt::DoWhile {
            body: list_ids(ctx, v.commands.as_deref()),
            cond: opt_exprs_ids(ctx, v.expression.as_deref()),
            label: v.label_used().then_some(v.loop_base().loop_id()),
            line: v.get_line(),
            loop_id: v.loop_base().loop_id(),
        }];
    }
    if let Some(v) = any.downcast_ref::<ForItem>() {
        let cond = match crate::graph::item_arena::current_arena() {
            Some(arena) => convert_expr(ctx, arena.borrow().get(v.expression)),
            None => convert_expr(ctx, item),
        };
        return vec![Stmt::For {
            init: opt_exprs_ids(ctx, v.first_commands.as_deref()),
            cond,
            step: opt_exprs_ids(ctx, v.final_commands.as_deref()),
            body: list_ids(ctx, v.commands.as_deref()),
            label: v.label_used().then_some(v.loop_base().loop_id()),
            line: v.get_line(),
            loop_id: v.loop_base().loop_id(),
        }];
    }
    if let Some(v) = any.downcast_ref::<ForInAvm2Item>() {
        return vec![Stmt::ForIn {
            each: false,
            expr: convert_expr(ctx, v.expression.as_ref()),
            body: list_ids(ctx, v.commands.as_deref()),
            label: v.label_used().then_some(v.loop_base().loop_id()),
            loop_id: v.loop_base().loop_id(),
        }];
    }
    if let Some(v) = any.downcast_ref::<ForEachInAvm2Item>() {
        return vec![Stmt::ForIn {
            each: true,
            expr: convert_expr(ctx, v.expression.as_ref()),
            body: list_ids(ctx, v.commands.as_deref()),
            label: v.label_used().then_some(v.loop_base().loop_id()),
            loop_id: v.loop_base().loop_id(),
        }];
    }
    if let Some(out) = clauses::convert_switch_try(ctx, any) {
        return out;
    }
    if let Some(v) = any.downcast_ref::<BreakItem>() {
        let required = v.label_required();
        return vec![Stmt::Break {
            label: required.then_some(v.loop_id),
            script_end_return: required && v.is_script_end && ctx.dialect == Dialect::As2,
            loop_id: v.loop_id,
        }];
    }
    if let Some(v) = any.downcast_ref::<ContinueItem>() {
        return vec![Stmt::Continue {
            label: v.label_required().then_some(v.loop_id),
            loop_id: v.loop_id,
        }];
    }
    if let Some(v) = any.downcast_ref::<LabelItem>() {
        return vec![Stmt::Label(Rc::from(v.label_name.as_str()))];
    }
    if let Some(v) = any.downcast_ref::<GotoItem>() {
        return vec![Stmt::Goto {
            label: v.label_name.clone().map(|s| Rc::from(s.as_str())),
            body: v.target_commands.as_ref().map(
                |c| match crate::graph::item_arena::current_arena() {
                    Some(arena) => {
                        let arena = arena.borrow();
                        let refs: Vec<&dyn GraphTargetItem> =
                            c.iter().map(|id| arena.get(*id)).collect();
                        convert_list(ctx, &refs)
                    }
                    None => Vec::new(),
                },
            ),
        }];
    }
    if let Some(v) = any.downcast_ref::<BlockItem>() {
        return vec![Stmt::Block(convert_list(
            ctx,
            &v.commands
                .iter()
                .map(std::convert::AsRef::as_ref)
                .collect::<Vec<_>>(),
        ))];
    }
    if let Some(v) = any.downcast_ref::<ReturnValueAvm2Item>() {
        let value = v.get_value().map(|x| convert_expr(ctx, &**must_rc(x)));
        return vec![Stmt::Return(value)];
    }
    if any.downcast_ref::<ReturnVoidAvm2Item>().is_some() {
        return vec![Stmt::Return(None)];
    }
    if let Some(v) = any.downcast_ref::<ThrowAvm2Item>() {
        let value = v.get_value().map_or_else(
            || crate::ir::Expr::new(ExprKind::Empty),
            |x| convert_expr(ctx, &**must_rc(x)),
        );
        return vec![Stmt::Throw(value)];
    }
    if let Some(v) = any.downcast_ref::<PushItem>() {
        let value = v.value().map(|x| convert_expr(ctx, &**must_rc(x)));
        return vec![Stmt::Push {
            value,
            as_comment: v.as_comment,
        }];
    }
    if let Some(v) = any.downcast_ref::<PopItem>() {
        let value = v.resolved_value.map(|x| convert_expr(ctx, &**must_rc(x)));
        return vec![Stmt::Pop(value, v.order)];
    }
    if any.downcast_ref::<EmptyCommand>().is_some() {
        return vec![Stmt::Empty];
    }
    if any.downcast_ref::<CommentItem>().is_some() {
        let rendered = ctx.render_text(item);
        return vec![Stmt::Text(Rc::from(rendered.as_str()), false)];
    }
    if any.downcast_ref::<DocCommentItem>().is_some() {
        let rendered = ctx.render_text(item);
        return vec![Stmt::Text(
            Rc::from(rendered.as_str()),
            item.needs_semicolon(),
        )];
    }
    if any.downcast_ref::<ScriptEndItem>().is_some() {
        let rendered = ctx.render_text(item);
        return vec![Stmt::ScriptEnd(Rc::from(rendered.as_str()))];
    }
    if let Some(decl) = any.downcast_ref::<DeclarationAvm2Item>() {
        let rendered = ctx.render_text(item);
        ctx.report.name_captured += 1;
        let (reads, defs) = collect_captured_temps(decl.assignment.as_ref());
        return vec![Stmt::CapturedDecl {
            text: Rc::from(rendered.as_str()),
            semi: item.needs_semicolon(),
            reads: Rc::from(reads),
            defs: Rc::from(defs),
        }];
    }
    if let Some(v) = any.downcast_ref::<SetTemporaryItem>() {
        if let Some(value) = v.value().and_then(crate::graph::item_arena::item_rc) {
            if v.declaration {
                let unwrapped =
                    crate::graph::model::has_temp_index::unwrap_temp_chain(&**value, v.temp_index);
                let header = crate::ir::temp_walk::temp_decl_header(ctx.dialect, v.temp_index);
                return vec![Stmt::TempDecl {
                    index: v.temp_index,
                    header,
                    value: convert_expr(ctx, &**unwrapped),
                }];
            }
            return vec![Stmt::TempAssign {
                index: v.temp_index,
                value: Some(convert_expr(ctx, &**value)),
            }];
        }
        return vec![text_stmt(ctx, item, "SetTemporaryItem")];
    }
    if any.downcast_ref::<SetSlotAvm2Item>().is_some() {
        let converted = convert_expr(ctx, item);
        if let ExprKind::Assign {
            target,
            value,
            compound,
            ty,
            declared_ty: None,
            init_property: _,
        } = &converted.kind
        {
            return vec![Stmt::Assign {
                target: target.clone(),
                value: value.clone(),
                compound: compound.clone(),
                ty: ty.clone(),
                declared: false,
            }];
        }
        return vec![Stmt::Expr(converted)];
    }
    // Everything else (set-local/property expr forms,
    // construct-super, inc-local, AS2 statements) rides
    // the expression converter; unmodelled statements fall
    // back to counted captured text.
    let converted = convert_expr(ctx, item);
    if matches!(converted.kind, ExprKind::Opaque { .. }) {
        // Re-render as statement text with the old
        // semicolon flag (the opaque expr already captured
        // the text; reuse it).
        if let ExprKind::Opaque { rendered, .. } = &converted.kind {
            return vec![Stmt::Text(rendered.clone(), item.needs_semicolon())];
        }
    }
    vec![Stmt::Expr(converted)]
}
