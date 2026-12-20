//! // SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.WithAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`).

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};

/// With-statement item (Java `WithAVM2Item`).
#[derive(Debug)]
pub struct WithAvm2Item {
    avm2: Avm2ItemBase,
    /// Scope (Java `scope`).
    pub scope: Box<dyn GraphTargetItem>,
    /// Body items (Java `items`).
    pub items: Vec<Box<dyn GraphTargetItem>>,
    /// Subvariables (Java `subvariables`; held as
    /// generic items until the parser/script
    /// `AssignableAVM2Item` port).
    pub subvariables: Vec<Box<dyn GraphTargetItem>>,
}

impl Clone for WithAvm2Item {
    fn clone(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            scope: self.scope.clone_box(),
            items: self.items.iter().map(|item| item.clone_box()).collect(),
            subvariables: self
                .subvariables
                .iter()
                .map(|item| item.clone_box())
                .collect(),
        }
    }
}

impl WithAvm2Item {
    /// Constructs the item with body items (Java first
    /// constructor).
    #[must_use]
    pub fn new_with_items(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        scope: Box<dyn GraphTargetItem>,
        items: Vec<Box<dyn GraphTargetItem>>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(
                instruction,
                line_start_ins,
                crate::graph::graph_target_item::NOPRECEDENCE,
            ),
            scope,
            items,
            subvariables: Vec::new(),
        }
    }

    /// Constructs the item without body items (Java
    /// second constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        scope: Box<dyn GraphTargetItem>,
    ) -> Self {
        Self::new_with_items(instruction, line_start_ins, scope, Vec::new())
    }

    /// Java `hashCode()` (`73`-based over scope and
    /// items; the list hash is Java's 31-fold).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let list_hash = self.items.iter().fold(1i32, |acc, item| {
            acc.wrapping_mul(31)
                .wrapping_add(super::avm2_item::objects_hash_code(Some(item.as_ref())))
        });
        let mut hash = 73 * 5 + super::avm2_item::objects_hash_code(Some(self.scope.as_ref()));
        hash = 73 * hash + list_hash;
        hash
    }
}

impl GraphTargetItem for WithAvm2Item {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(&'a self) -> Option<&'a (dyn GraphTargetItem + 'a)> {
        Some(self)
    }

    fn base(&self) -> &TargetBase {
        &self.avm2.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.scope.as_ref());
        for item in &self.items {
            visitor.visit(item.as_ref());
        }
    }

    fn visit_children_no_block(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.scope.as_ref());
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let mut out = genco_lang_as3::Tokens::new();
        // Java: formatting.spaceBeforeParenthesesWithParentheses
        // gates a space before "(" — shipped default
        // false (CodeFormatting), no plain-core hook.
        out.append("with(");
        out.append(self.scope.tokens(local_data).into_as3());
        out.append(")");
        out.append("{");
        out.indent();
        out.push();
        ItemTokens::As3(out)
    }

    fn needs_new_line(&self) -> bool {
        false
    }

    fn handles_new_line(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        TypeItem::unbounded_boxed()
    }

    fn needs_semicolon(&self) -> bool {
        false
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }

    fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
        other
            .as_any()
            .downcast_ref::<WithAvm2Item>()
            .is_some_and(|other_item| {
                crate::graph::graph_target_item::objects_value_equals(
                    self.scope.as_ref(),
                    other_item.scope.as_ref(),
                ) && self.items.len() == other_item.items.len()
                    && self
                        .items
                        .iter()
                        .zip(other_item.items.iter())
                        .all(|(a, b)| {
                            crate::graph::graph_target_item::objects_value_equals(
                                a.as_ref(),
                                b.as_ref(),
                            )
                        })
            })
    }
}

impl Avm2Item for WithAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for WithAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
