// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.LocalRegAVM2Item`
//! (`appendTo` filter delegation + src-data localName
//! side effect ported; `toSource` deferred
//! with `AVM2SourceGenerator`).
//!
//! Aliasing: Java stores `computedValue` by
//! reference (constructor assignment,
//! `LocalRegAVM2Item.java:73-84`) and `getThroughRegister`
//! returns that alias (`LocalRegAVM2Item.java:100-105`);
//! Java `clone()` is the shallow `Object.clone()`
//! (`GraphTargetItem.java:1115-1117`), so a cloned
//! `LocalRegAVM2Item` shares its computed value. The port
//! mirrors this with an `Rc`-shared computed value: clones
//! are O(1) w.r.t. the computed tree instead of deep
//! copies that unfold the shared DAG exponentially.
//! Mutation audit: `computed_value` is assigned only at
//! construction (no setter; the one own-field mutation in
//! the port writes `type_item`, see
//! `to_graph_items_helpers`), and every consumer reads
//! through it (`get_result`/`is_compile_time`/
//! `get_through_register` here, the set-property folds and
//! identity helpers) or materializes an owned copy via
//! `clone_box`, exactly the sites that need ownership.
//! The declared `type_item` keeps its deep clone: Java
//! shares it too, but type items are leaves, so the copy
//! cannot unfold a graph.

use std::any::Any;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;
use crate::ir::ExprRef;

use super::avm2_item::{Avm2Item, Avm2ItemBase, local_reg_name};
use super::clauses::filter_avm2_item::FilterAvm2Item;
use super::this_avm2_item::ThisAvm2Item;
use super::undefined_avm2_item::UndefinedAvm2Item;
use crate::flash::abc::avm2::instructions::Avm2Instruction;

/// Local register item (Java `LocalRegAVM2Item`).
#[derive(Debug)]
pub struct LocalRegAvm2Item {
    avm2: Avm2ItemBase,
    /// Register index (Java `regIndex`).
    pub reg_index: i32,
    /// Computed value (Java `computedValue`), held by
    /// reference as in Java (see the module aliasing note).
    pub computed_value: Option<crate::graph::item_arena::ItemId>,
    /// Recorded IR for the assigned operand, when it came
    /// from a SetLocal-translated value.
    pub computed_ir: Option<ExprRef>,
    /// Declared type (Java `type`).
    pub type_item: Option<crate::graph::item_arena::ItemId>,
}

impl LocalRegAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            reg_index: self.reg_index,
            computed_value: self.computed_value.map(|id| arena.copy_subtree(id)),
            computed_ir: self.computed_ir.clone(),
            type_item: self.type_item.map(|id| arena.copy_subtree(id)),
        }
    }
}

impl LocalRegAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            reg_index: self.reg_index,
            computed_value: self.computed_value,
            computed_ir: self.computed_ir.clone(),
            type_item: self.type_item,
        }
    }
}

impl LocalRegAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        reg_index: i32,
        computed_value: Option<crate::graph::item_arena::ItemId>,
        type_item: Option<crate::graph::item_arena::ItemId>,
    ) -> Self {
        Self::new_rc(
            instruction,
            line_start_ins,
            reg_index,
            computed_value,
            type_item,
        )
    }

    /// Constructs with an already-shared computed value.
    #[must_use]
    pub fn new_rc(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        reg_index: i32,
        computed_value: Option<crate::graph::item_arena::ItemId>,
        type_item: Option<crate::graph::item_arena::ItemId>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            reg_index,
            computed_value,
            computed_ir: None,
            type_item,
        }
    }

    /// Stores the SetLocal-recorded operand expression.
    pub fn set_computed_ir(&mut self, ir: Option<ExprRef>) {
        self.computed_ir = ir;
    }

    /// Java `hashCode()` (67-based over the register index).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        67 * 3 + self.reg_index
    }
}

impl GraphTargetItem for LocalRegAvm2Item {
    fn as_any_mut(&mut self) -> &mut dyn Any {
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
        &self.avm2.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        // Java: FilterAVM2Item computed values delegate to
        // their funnel print; otherwise record the local
        // name into src-data before appending it
        // (LocalRegAVM2Item.java:89-97; src-data landed
        // 6e-103, filter delegation).
        if let Some(computed) = &self.computed_value
            && crate::graph::unit_arena::must_rc(*computed)
                .as_any()
                .downcast_ref::<FilterAvm2Item>()
                .is_some()
        {
            return crate::graph::item_arena::with_item(*computed, |item| {
                item.tokens_try_with(*computed, local_data, "", false)
            })
            .unwrap_or_default();
        }
        let name = local_reg_name(
            &local_data.local_reg_names,
            self.reg_index,
            &local_data.used_deobfuscations,
        );
        self.base().src_data_mut().local_name = Some(name.clone());
        ItemTokens::literal_as3(&name)
    }

    #[expect(clippy::expect_used, reason = "unit arena installed by callers")]
    fn get_through_register(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        match &self.computed_value {
            None => self_id,
            Some(computed) => crate::graph::item_arena::with_item(*computed, |item| {
                item.get_through_register(*computed)
            })
            .expect("unit arena installed"),
        }
    }

    fn get_result(&self) -> Option<EcmaValue> {
        self.computed_value.as_ref().and_then(|computed| {
            crate::graph::item_arena::with_item(*computed, |item| item.get_result())
                .unwrap_or_default()
        })
    }

    fn is_compile_time(&self) -> bool {
        self.computed_value.as_ref().is_some_and(|computed| {
            crate::graph::unit_arena::must_rc(*computed)
                .as_any()
                .downcast_ref::<UndefinedAvm2Item>()
                .is_some()
        })
    }

    fn is_converted_compile_time(&self) -> bool {
        self.computed_value.as_ref().is_some_and(|computed| {
            crate::graph::unit_arena::must_rc(*computed)
                .as_any()
                .downcast_ref::<ThisAvm2Item>()
                .is_some()
                && crate::graph::item_arena::with_item(*computed, |item| {
                    item.is_converted_compile_time()
                })
                .unwrap_or_default()
        })
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        match &self.type_item {
            Some(type_item) => *type_item,
            None => crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed()),
        }
    }

    fn needs_semicolon(&self) -> bool {
        true
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<LocalRegAvm2Item>()
            .is_some_and(|other_item| other_item.reg_index == self.reg_index)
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

impl Avm2Item for LocalRegAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl PartialEq for LocalRegAvm2Item {
    fn eq(&self, other: &Self) -> bool {
        other.reg_index == self.reg_index
    }
}

impl Eq for LocalRegAvm2Item {}

impl Hash for LocalRegAvm2Item {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.java_hash_code().hash(state);
    }
}

impl SimpleValue for LocalRegAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
