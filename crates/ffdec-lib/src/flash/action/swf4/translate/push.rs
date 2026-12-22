// SPDX-License-Identifier: LGPL-3.0-or-later
//! Java `ActionPush.translate` (long overload) ported
//! onto the short hook: values become direct items,
//! booleans become True/False items, registers resolve
//! through the variables/regNames maps, and known
//! temporary registers unwrap their marks.
//!
//! Documented deviations: the mark removal compares
//! register ids (Java object identity; the port clones
//! items); the used-flag write-back stores a marked
//! clone in the variables map.

use crate::flash::action::action::Action;
use crate::flash::action::action_graph_target_dialect::ActionGraphTargetDialect;
use crate::flash::action::action_local_data::ActionLocalData;
use crate::flash::action::model::direct_value_action_item::DirectValueActionItem;
use crate::flash::action::model::{
    TemporaryRegister, TemporaryRegisterMark, UnresolvedConstantActionItem,
};
use crate::flash::action::swf4::push::{ActionPush, PushValue, RegisterNumber};
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::current_arena;
use crate::graph::item_arena::with_item_mut;
use crate::graph::model::false_item::FalseItem;
use crate::graph::model::true_item::TrueItem;
use crate::graph::translate_stack::TranslateStack;
use crate::graph::unit_arena::must_rc;

/// Java `ActionPush.translate`.
pub fn translate_push(
    action: &ActionPush,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    output: &mut Vec<ItemId>,
) {
    let src: Option<SourceId> = Some(action.clone_rc());
    let line = local_data.line_start_instruction();
    for (index, value) in action.values.iter().enumerate() {
        let pos = i32::try_from(index).unwrap_or(i32::MAX);
        let to_push = match value {
            PushValue::Constant(index) => {
                let pool_index = usize::try_from(index.index).ok();
                match &action.constant_pool {
                    Some(pool) if pool_index.is_some_and(|i| i < pool.len()) => {
                        let text = pool[pool_index.unwrap_or(0)].clone();
                        alloc_current(Box::new(DirectValueActionItem::new(
                            src,
                            line,
                            pos,
                            PushValue::Str(text),
                            action.constant_pool.clone().unwrap_or_default(),
                        )))
                    }
                    _ => alloc_current(Box::new(UnresolvedConstantActionItem::new(
                        src,
                        line,
                        pos,
                        index.index,
                    ))),
                }
            }
            PushValue::Bool(flag) => {
                if *flag {
                    alloc_current(Box::new(TrueItem::new(
                        Some(ActionGraphTargetDialect::instance()),
                        src,
                        line,
                    )))
                } else {
                    alloc_current(Box::new(FalseItem::new(
                        Some(ActionGraphTargetDialect::instance()),
                        src,
                        line,
                    )))
                }
            }
            PushValue::Register(register) => translate_register_push(TranslateRegisterPushArgs {
                register,
                src,
                line,
                pos,
                action,
                local_data,
                stack,
                output,
            }),
            other => alloc_current(Box::new(DirectValueActionItem::new(
                src,
                line,
                pos,
                other.clone(),
                action.constant_pool.clone().unwrap_or_default(),
            ))),
        };
        with_item_mut(to_push, |item| item.set_pos(pos));
        stack.push(to_push);
    }
}

/// Arguments for [`translate_register_push`].
struct TranslateRegisterPushArgs<'a1, 'a2, 'a3, 'a4, 'a5> {
    pub register: &'a1 RegisterNumber,
    pub src: Option<SourceId>,
    pub line: Option<SourceId>,
    pub pos: i32,
    pub action: &'a2 ActionPush,
    pub local_data: &'a3 mut dyn BaseLocalData,
    pub stack: &'a4 mut TranslateStack,
    pub output: &'a5 mut Vec<ItemId>,
}

fn translate_register_push(args: TranslateRegisterPushArgs<'_, '_, '_, '_, '_>) -> ItemId {
    let TranslateRegisterPushArgs {
        register,
        src,
        line,
        pos,
        action,
        local_data,
        stack,
        output,
    } = args;
    let key = format!("__register{}", register.number);
    let (computed, reg_name) = match local_data.as_any_mut().downcast_mut::<ActionLocalData>() {
        Some(ld) => {
            let computed = ld.variables.borrow().get(&key).copied();
            let reg_name = ld.reg_names.borrow().get(&register.number).cloned();
            (computed, reg_name)
        }
        None => (None, None),
    };
    let mut register_value = register.clone();
    if let Some(name) = reg_name {
        register_value.name = Some(name);
    }
    let mut direct = DirectValueActionItem::new(
        src,
        line,
        pos,
        PushValue::Register(register_value),
        action.constant_pool.clone().unwrap_or_default(),
    );
    direct.computed_reg_value = computed;
    let Some(computed_id) = computed else {
        return alloc_current(Box::new(direct));
    };
    let computed_rc = must_rc(computed_id);
    let Some(temporary) = computed_rc.as_any().downcast_ref::<TemporaryRegister>() else {
        return alloc_current(Box::new(direct));
    };
    let reg_id = temporary.get_reg_id();
    let inner = temporary.value_id();
    // Java marks the stored TemporaryRegister used.
    if let Some(ld) = local_data.as_any_mut().downcast_mut::<ActionLocalData>()
        && let Some(stored_id) = ld.variables.borrow().get(&key).copied()
    {
        with_item_mut(stored_id, |item| {
            if let Some(stored_temp) = item.as_any_mut().downcast_mut::<TemporaryRegister>() {
                stored_temp.used = true;
            }
        });
    }
    stack.finish_block(output);
    if let Some(mark_pos) = output.iter().position(|id| {
        current_arena().is_some_and(|arena| {
            arena
                .borrow()
                .get(*id)
                .as_any()
                .downcast_ref::<TemporaryRegisterMark>()
                .is_some_and(|mark| mark.temp_reg.get_reg_id() == reg_id)
        })
    }) {
        output.remove(mark_pos);
    }
    stack.move_to_stack(output);
    alloc_current(Box::new(TemporaryRegister::new(register.number, inner)))
}
