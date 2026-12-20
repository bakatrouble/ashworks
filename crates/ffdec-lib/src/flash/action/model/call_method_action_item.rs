// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.CallMethodActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: `spaceBeforeCallParenthesis`
//! landed (6e-110); name validation uses the documented
//! stand-in; Java `value instanceof Long` maps to
//! `PushValue::Int`.

use std::any::Any;
use std::rc::Rc;

use crate::flash::action::swf4::push::PushValue;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{
    ActionItem, ActionItemBase, append_nl_tokens, append_no_quotes_tokens, is_valid_name,
    items_list_equals, items_list_value_equals, to_string_no_quotes_text,
};
use super::as2_class_member_scope::As2ClassMemberScope;
use super::direct_value_action_item::DirectValueActionItem;

/// Call method (Java `CallMethodActionItem`).
#[derive(Debug)]
pub struct CallMethodActionItem {
    action_item: ActionItemBase,
    /// Method name item (Java `methodName`).
    pub method_name: Box<dyn GraphTargetItem>,
    /// Script object item (Java `scriptObject`).
    pub script_object: Box<dyn GraphTargetItem>,
    /// Arguments (Java `arguments`).
    pub arguments: Vec<Box<dyn GraphTargetItem>>,
    /// Getter-call form (Java `isGetter`).
    pub is_getter: bool,
}

impl Clone for CallMethodActionItem {
    fn clone(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            method_name: self.method_name.clone_box(),
            script_object: self.script_object.clone_box(),
            arguments: self.arguments.iter().map(|arg| arg.clone_box()).collect(),
            is_getter: self.is_getter,
        }
    }
}

impl CallMethodActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        script_object: Box<dyn GraphTargetItem>,
        method_name: Box<dyn GraphTargetItem>,
        arguments: Vec<Box<dyn GraphTargetItem>>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            method_name,
            script_object,
            arguments,
            is_getter: false,
        }
    }
}

impl GraphTargetItem for CallMethodActionItem {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(&'a self) -> Option<&'a (dyn GraphTargetItem + 'a)> {
        Some(self)
    }

    fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit_all(&self.arguments);
        visitor.visit(self.script_object.as_ref());
        visitor.visit(self.method_name.as_ref());
    }

    fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        let mut ret: Vec<GraphSourceItemPos> = Vec::new();
        if let Some(src) = &self.base().src {
            ret.push(GraphSourceItemPos::new(src.clone(), self.get_pos()));
        }
        ret.extend(
            self.base()
                .more_src
                .iter()
                .map(|pos| GraphSourceItemPos::new(pos.item.clone(), pos.pos)),
        );
        ret.extend(self.method_name.get_needed_sources());
        ret.extend(self.script_object.get_needed_sources());
        for arg in &self.arguments {
            ret.extend(arg.get_needed_sources());
        }
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let mut out = genco_lang_as2::Tokens::new();
        if let Some(direct) = self
            .method_name
            .as_any()
            .downcast_ref::<DirectValueActionItem>()
        {
            let blank_method = matches!(direct.value, PushValue::Undefined)
                || matches!(&direct.value, PushValue::Str(text) if text.is_empty());
            if blank_method {
                out.append(self.script_object.tokens(local_data).into_as2());
            } else if As2ClassMemberScope::can_shorten(
                self.script_object.as_ref(),
                self.method_name.as_ref(),
                local_data,
            ) {
                out.append(
                    append_no_quotes_tokens(self.method_name.as_ref(), local_data).into_as2(),
                );
            } else {
                let long_object = self
                    .script_object
                    .as_any()
                    .downcast_ref::<DirectValueActionItem>()
                    .is_some_and(|item| matches!(item.value, PushValue::Int(_)));
                if self.script_object.get_precedence() > self.get_precedence() || long_object {
                    out.append("(");
                    out.append(self.script_object.tokens(local_data).into_as2());
                    out.append(")");
                } else {
                    out.append(self.script_object.tokens(local_data).into_as2());
                }
                let register_method = matches!(direct.value, PushValue::Register(_));
                if !register_method
                    && is_valid_name(
                        &to_string_no_quotes_text(self.method_name.as_ref(), local_data),
                        &[],
                    )
                {
                    out.append(".");
                    out.append(
                        append_no_quotes_tokens(self.method_name.as_ref(), local_data).into_as2(),
                    );
                } else {
                    out.append("[");
                    out.append(self.method_name.tokens(local_data).into_as2());
                    out.append("]");
                }
            }
        } else {
            if self.script_object.get_precedence() > self.get_precedence() {
                out.append("(");
                out.append(self.script_object.tokens(local_data).into_as2());
                out.append(")");
            } else {
                out.append(self.script_object.tokens(local_data).into_as2());
            }
            out.append("[");
            out.append(
                self.method_name
                    .tokens_try_with(local_data, "", false)
                    .into_as2(),
            );
            out.append("]");
        }
        out.append("(");
        for (index, arg) in self.arguments.iter().enumerate() {
            if index > 0 {
                out.append(",");
            }
            out.append(append_nl_tokens(arg.as_ref(), local_data).into_as2());
        }
        out.append(")");
        ItemTokens::As2(out)
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        TypeItem::unbounded_boxed()
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }

    fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
        match other.as_any().downcast_ref::<CallMethodActionItem>() {
            Some(other_item) => {
                self.method_name
                    .item_equals(other_item.method_name.as_ref())
                    && self
                        .script_object
                        .item_equals(other_item.script_object.as_ref())
                    && items_list_equals(&self.arguments, &other_item.arguments)
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &dyn GraphTargetItem) -> bool {
        match other.as_any().downcast_ref::<CallMethodActionItem>() {
            Some(other_item) => {
                objects_value_equals(self.method_name.as_ref(), other_item.method_name.as_ref())
                    && objects_value_equals(
                        self.script_object.as_ref(),
                        other_item.script_object.as_ref(),
                    )
                    && items_list_value_equals(&self.arguments, &other_item.arguments)
            }
            None => false,
        }
    }
}

impl ActionItem for CallMethodActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for CallMethodActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
