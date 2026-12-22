// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.SwitchItem`.
//! The disabled last-default-skip block in Java is commented out
//! there and not ported. Formatting-space check deferred with
//! `CodeFormatting`.

use std::any::Any;
use std::cell::Cell;
use std::rc::Rc;

use crate::graph::block::{Block, collect_breaks, collect_continues};
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::{ItemId, current_arena};
use crate::graph::loop_::LoopRef;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::loop_item::{LoopItem, LoopItemBase};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Switch statement (Java `SwitchItem`).
#[derive(Debug)]
pub struct SwitchItem {
    loop_base: LoopItemBase,
    /// Switched object (Java `switchedObject`).
    pub switched_object: ItemId,
    /// Case values (Java `caseValues`).
    pub case_values: Vec<ItemId>,
    /// Case commands (Java `caseCommands`).
    pub case_commands: Vec<Vec<ItemId>>,
    /// Values mapping (Java `valuesMapping`).
    pub values_mapping: Vec<i32>,
    /// Additional default position (Java
    /// `additionalDefaultPosition`).
    pub additional_default_position: i32,
    /// Additional default values, not printed (Java
    /// `additionalDefaultValues`).
    pub additional_default_values: Vec<ItemId>,
    label_used: Cell<bool>,
}

impl SwitchItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            loop_base: self.loop_base.clone(),
            switched_object: arena.copy_subtree(self.switched_object),
            case_values: self
                .case_values
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
            case_commands: self
                .case_commands
                .iter()
                .map(|v| v.iter().map(|id| arena.copy_subtree(*id)).collect())
                .collect(),
            values_mapping: self.values_mapping.clone(),
            additional_default_position: self.additional_default_position,
            additional_default_values: self
                .additional_default_values
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
            label_used: self.label_used.clone(),
        }
    }
}

impl SwitchItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            loop_base: self.loop_base.clone(),
            switched_object: self.switched_object,
            case_values: self.case_values.clone(),
            case_commands: self.case_commands.clone(),
            values_mapping: self.values_mapping.clone(),
            additional_default_position: self.additional_default_position,
            additional_default_values: self.additional_default_values.clone(),
            label_used: self.label_used.clone(),
        }
    }
}

impl SwitchItem {
    /// Constructs a switch item (Java constructor).
    #[expect(
        clippy::too_many_arguments,
        reason = "mirrors the 8-argument Java SwitchItem constructor"
    )]
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        loop_: LoopRef,
        switched_object: ItemId,
        case_values: Vec<ItemId>,
        case_commands: Vec<Vec<ItemId>>,
        values_mapping: Vec<i32>,
    ) -> Self {
        Self {
            loop_base: LoopItemBase::new(dialect, instruction, line_start_ins, loop_),
            switched_object,
            case_values,
            case_commands,
            values_mapping,
            additional_default_position: -1,
            additional_default_values: Vec::new(),
            label_used: Cell::new(false),
        }
    }

    /// Shared loop state.
    pub fn loop_base(&self) -> &LoopItemBase {
        &self.loop_base
    }

    /// Whether the loop label was used (Java `labelUsed` flag).
    #[must_use]
    pub fn label_used(&self) -> bool {
        self.label_used.get()
    }

    /// Removes the value at `index` (Java `removeValue`, ported as
    /// written; indexes panic out of bounds as in Java).
    #[expect(
        clippy::expect_used,
        reason = "case indexes in valuesMapping are non-negative by construction; Java throws on invalid state"
    )]
    pub fn remove_value(&mut self, index: usize) {
        let m = self.values_mapping[index];
        self.case_values.remove(index);
        self.values_mapping.remove(index);
        for value in &self.values_mapping {
            if *value == m {
                return;
            }
        }
        let m_usize = usize::try_from(m).expect("values mapping case index");
        self.case_commands.remove(m_usize);
        for value in &mut self.values_mapping {
            if *value > m {
                *value -= 1;
            }
        }
    }
}

impl SimpleValue for SwitchItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl LoopItem for SwitchItem {
    fn loop_ref(&self) -> &LoopRef {
        &self.loop_base.loop_
    }

    fn has_base_body(&self) -> bool {
        false
    }

    fn get_base_body_commands(&self) -> Option<Vec<ItemId>> {
        None
    }
}

impl Block for SwitchItem {
    fn get_subs(&self) -> Vec<Vec<ItemId>> {
        self.case_commands.clone()
    }

    fn get_subs_mut(&mut self) -> Vec<&mut Vec<ItemId>> {
        self.case_commands.iter_mut().collect()
    }

    fn get_subs_ref(&self) -> Vec<&Vec<ItemId>> {
        self.case_commands.iter().collect()
    }

    fn get_continues(&self) -> Vec<ContinueItem> {
        let mut ret = Vec::new();
        for commands in &self.case_commands {
            ret.extend(collect_continues(commands));
        }
        ret
    }

    fn get_breaks(&self) -> Vec<BreakItem> {
        let mut ret = Vec::new();
        for commands in &self.case_commands {
            ret.extend(collect_breaks(commands));
        }
        ret
    }
}

impl SwitchItem {}

impl GraphTargetItem for SwitchItem {
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> Option<crate::graph::item_arena::ItemId> {
        Some(self_id)
    }

    fn base(&self) -> &TargetBase {
        self.loop_base.base()
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        self.loop_base.base_mut()
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        if let Some(_arena) = current_arena() {
            visitor.visit(self.switched_object);
        }
        if let Some(arena) = current_arena() {
            let _arena = arena.borrow();
            for id in &self.case_values {
                visitor.visit(*id);
            }
        }
        for commands in &self.case_commands {
            if let Some(arena) = current_arena() {
                let _arena = arena.borrow();
                for id in commands {
                    visitor.visit(*id);
                }
            }
        }
    }

    fn visit_children_no_block(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        if let Some(_arena) = current_arena() {
            visitor.visit(self.switched_object);
        }
        if let Some(arena) = current_arena() {
            let _arena = arena.borrow();
            for id in &self.case_values {
                visitor.visit(*id);
            }
        }
    }

    fn needs_semicolon(&self) -> bool {
        false
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed())
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn arena_deep_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}
