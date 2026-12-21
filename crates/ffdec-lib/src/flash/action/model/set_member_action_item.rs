// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.SetMemberActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: wrap hooks on the writer are
//! dropped; identifier validation uses the documented
//! stand-in in `action_item`; Java `value instanceof
//! Long` maps to `PushValue::Int` (the port's integer
//! variant).

use std::any::Any;
use std::rc::Rc;

use crate::flash::action::swf4::push::PushValue;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_ASSIGNMENT, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase, is_valid_name, strip_quotes_tokens};
use super::as2_class_member_scope::As2ClassMemberScope;
use super::direct_value_action_item::DirectValueActionItem;
use super::get_member_action_item::GetMemberActionItem;
use super::set_type_action_item::SetTypeActionItem;

/// Set member (Java `SetMemberActionItem`).
#[derive(Debug)]
pub struct SetMemberActionItem {
    action_item: ActionItemBase,
    /// Object expression (Java `object`).
    pub object: Box<dyn GraphTargetItem>,
    /// Member name item (Java `objectName`).
    pub object_name: Box<dyn GraphTargetItem>,
    /// Compound-assignment right side (Java
    /// `compoundValue`).
    pub compound_value: Option<Box<dyn GraphTargetItem>>,
    /// Compound operator text (Java
    /// `compoundOperator`).
    pub compound_operator: Option<String>,
    /// Setter-call form (`__set__` in `toSource`) (Java
    /// `isSetter`).
    pub is_setter: bool,
    temp_register: i32,
}

impl Clone for SetMemberActionItem {
    fn clone(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            object: self.object.clone_box(),
            object_name: self.object_name.clone_box(),
            compound_value: self.compound_value.as_ref().map(|value| value.clone_box()),
            compound_operator: self.compound_operator.clone(),
            is_setter: self.is_setter,
            temp_register: self.temp_register,
        }
    }
}

impl SetMemberActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        object: Box<dyn GraphTargetItem>,
        object_name: Box<dyn GraphTargetItem>,
        value: Box<dyn GraphTargetItem>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_value(
                instruction,
                line_start_ins,
                PRECEDENCE_ASSIGNMENT,
                Some(crate::graph::item_arena::alloc_current(value)),
            ),
            object,
            object_name,
            compound_value: None,
            compound_operator: None,
            is_setter: false,
            temp_register: -1,
        }
    }

    /// The assigned value (Java `value` field; always
    /// set by the constructor).
    #[must_use]
    #[expect(
        clippy::expect_used,
        reason = "constructor always sets the wrapped value, as Java's super(value)"
    )]
    pub fn value(&self) -> crate::graph::item_arena::ItemRc {
        crate::graph::unit_arena::must_rc(
            self.action_item
                .base
                .value
                .expect("value set by constructor"),
        )
    }
}

impl GraphTargetItem for SetMemberActionItem {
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
        visitor.visit(self.object.as_ref());
        visitor.visit(self.object_name.as_ref());
        if let Some(value) = self
            .action_item
            .base
            .value
            .and_then(crate::graph::item_arena::item_rc)
        {
            visitor.visit(&**value);
        }
        if let Some(compound) = &self.compound_value {
            visitor.visit(compound.as_ref());
        }
    }

    fn get_first_part(&self) -> Option<GraphPartRef> {
        // Java: value.getFirstPart().
        self.value().get_first_part()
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
        ret.extend(self.object.get_needed_sources());
        ret.extend(self.object_name.get_needed_sources());
        ret.extend(self.value().get_needed_sources());
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let head: String = if As2ClassMemberScope::can_shorten(
            self.object.as_ref(),
            self.object_name.as_ref(),
            local_data,
        ) {
            strip_quotes_tokens(self.object_name.as_ref(), local_data).render_as2()
        } else {
            let long_object = self
                .object
                .as_any()
                .downcast_ref::<DirectValueActionItem>()
                .is_some_and(|item| matches!(item.value, PushValue::Int(_)));
            let object_toks = self.object.tokens(local_data).render_as2();
            let object_toks: String = if long_object {
                format!("({object_toks})")
            } else {
                object_toks
            };
            let bracket = match self
                .object_name
                .as_any()
                .downcast_ref::<DirectValueActionItem>()
            {
                None => true,
                Some(item) => {
                    !item.is_string() || !is_valid_name(&item.to_string_no_quotes(local_data), &[])
                }
            };
            if bracket {
                let name_toks = self.object_name.tokens(local_data).render_as2();
                format!("{object_toks}[{name_toks}]")
            } else {
                let name_toks =
                    strip_quotes_tokens(self.object_name.as_ref(), local_data).render_as2();
                format!("{object_toks}.{name_toks}")
            }
        };
        let tail: String = if let Some(operator) = &self.compound_operator {
            let value_toks: String = self
                .compound_value
                .as_ref()
                .map_or_default(|compound| compound.tokens(local_data).render_as2());
            format!(" {operator}= {value_toks}")
        } else {
            format!(" = {}", self.value().tokens(local_data).render_as2())
        };
        ItemTokens::literal_as2(&format!("{head}{tail}"))
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        TypeItem::unbounded_boxed()
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }

    fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
        match other.as_any().downcast_ref::<SetMemberActionItem>() {
            Some(other_item) => {
                self.object.item_equals(other_item.object.as_ref())
                    && self
                        .object_name
                        .item_equals(other_item.object_name.as_ref())
                    && self.value().item_equals(&**other_item.value())
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &dyn GraphTargetItem) -> bool {
        match other.as_any().downcast_ref::<SetMemberActionItem>() {
            Some(other_item) => {
                objects_value_equals(self.object.as_ref(), other_item.object.as_ref())
                    && objects_value_equals(
                        self.object_name.as_ref(),
                        other_item.object_name.as_ref(),
                    )
                    && objects_value_equals(&**self.value(), &**other_item.value())
            }
            None => false,
        }
    }
}

impl ActionItem for SetMemberActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SetTypeActionItem for SetMemberActionItem {
    fn get_object(&self) -> Box<dyn GraphTargetItem> {
        Box::new(GetMemberActionItem::new(
            self.get_src(),
            self.get_line_start_item(),
            self.object.clone_box(),
            self.object_name.clone_box(),
        ))
    }

    fn get_value(&self) -> Box<dyn GraphTargetItem> {
        self.value().clone_box()
    }

    fn set_temp_register(&mut self, reg_index: i32) {
        self.temp_register = reg_index;
    }

    fn get_temp_register(&self) -> i32 {
        self.temp_register
    }

    fn set_value(&mut self, value: Box<dyn GraphTargetItem>) {
        self.action_item.base.value = Some(crate::graph::item_arena::alloc_current(value));
    }

    fn get_compound_value(&self) -> Option<&dyn GraphTargetItem> {
        self.compound_value.as_deref()
    }

    fn set_compound_value(&mut self, value: Option<Box<dyn GraphTargetItem>>) {
        self.compound_value = value;
    }

    fn set_compound_operator(&mut self, operator: Option<String>) {
        self.compound_operator = operator;
    }

    fn get_compound_operator(&self) -> Option<&str> {
        self.compound_operator.as_deref()
    }
}

impl SimpleValue for SetMemberActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
