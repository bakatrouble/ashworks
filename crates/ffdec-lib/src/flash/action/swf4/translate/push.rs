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

use std::rc::Rc;

use crate::flash::action::action::Action;
use crate::flash::action::action_graph_target_dialect::ActionGraphTargetDialect;
use crate::flash::action::action_local_data::ActionLocalData;
use crate::flash::action::model::direct_value_action_item::DirectValueActionItem;
use crate::flash::action::model::{
    TemporaryRegister, TemporaryRegisterMark, UnresolvedConstantActionItem,
};
use crate::flash::action::swf4::push::{ActionPush, PushValue, RegisterNumber};
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_arena::ItemId;
use crate::graph::model::false_item::FalseItem;
use crate::graph::model::true_item::TrueItem;
use crate::graph::translate_stack::TranslateStack;

/// Java `ActionPush.translate`.
pub fn translate_push(
    action: &ActionPush,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    output: &mut Vec<ItemId>,
) {
    let src: Option<Rc<dyn GraphSourceItem>> = Some(action.clone_rc());
    let line = local_data.line_start_instruction();
    for (index, value) in action.values.iter().enumerate() {
        let pos = i32::try_from(index).unwrap_or(i32::MAX);
        let mut to_push: Box<dyn GraphTargetItem> = match value {
            PushValue::Constant(index) => {
                let pool_index = usize::try_from(index.index).ok();
                match &action.constant_pool {
                    Some(pool) if pool_index.is_some_and(|i| i < pool.len()) => {
                        let text = pool[pool_index.unwrap_or(0)].clone();
                        Box::new(DirectValueActionItem::new(
                            src.clone(),
                            line.clone(),
                            pos,
                            PushValue::Str(text),
                            action.constant_pool.clone().unwrap_or_default(),
                        ))
                    }
                    _ => Box::new(UnresolvedConstantActionItem::new(
                        src.clone(),
                        line.clone(),
                        pos,
                        index.index,
                    )),
                }
            }
            PushValue::Bool(flag) => {
                if *flag {
                    Box::new(TrueItem::new(
                        Some(ActionGraphTargetDialect::instance()),
                        src.clone(),
                        line.clone(),
                    ))
                } else {
                    Box::new(FalseItem::new(
                        Some(ActionGraphTargetDialect::instance()),
                        src.clone(),
                        line.clone(),
                    ))
                }
            }
            PushValue::Register(register) => translate_register_push(
                register,
                src.clone(),
                line.clone(),
                pos,
                action,
                local_data,
                stack,
                output,
            ),
            other => Box::new(DirectValueActionItem::new(
                src.clone(),
                line.clone(),
                pos,
                other.clone(),
                action.constant_pool.clone().unwrap_or_default(),
            )),
        };
        to_push.set_pos(pos);
        stack.push(to_push);
    }
}

#[expect(clippy::too_many_arguments, reason = "mirrors the Java branch inputs")]
fn translate_register_push(
    register: &RegisterNumber,
    src: Option<Rc<dyn GraphSourceItem>>,
    line: Option<Rc<dyn GraphSourceItem>>,
    pos: i32,
    action: &ActionPush,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    output: &mut Vec<ItemId>,
) -> Box<dyn GraphTargetItem> {
    let key = format!("__register{}", register.number);
    let (computed, reg_name) = match local_data.as_any_mut().downcast_mut::<ActionLocalData>() {
        Some(ld) => {
            let computed = ld.variables.borrow().get(&key).map(|item| item.clone_box());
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
    direct.computed_reg_value = computed
        .as_ref()
        .map(|item| item.clone_box())
        .map(crate::graph::item_arena::alloc_current);
    let Some(temporary) = computed
        .as_ref()
        .and_then(|item| item.as_any().downcast_ref::<TemporaryRegister>())
    else {
        return Box::new(direct);
    };
    let reg_id = temporary.get_reg_id();
    let inner = temporary.value().clone_box();
    // Java marks the stored TemporaryRegister used.
    if let Some(ld) = local_data.as_any_mut().downcast_mut::<ActionLocalData>()
        && let Some(stored) = ld.variables.borrow_mut().get_mut(&key)
        && let Some(stored_temp) = stored.as_any_mut().downcast_mut::<TemporaryRegister>()
    {
        stored_temp.used = true;
    }
    stack.finish_block(output);
    if let Some(mark_pos) = output.iter().position(|id| {
        crate::graph::item_arena::current_arena().is_some_and(|arena| {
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
    Box::new(TemporaryRegister::new(
        register.number,
        crate::graph::item_arena::alloc_current(inner),
    ))
}
