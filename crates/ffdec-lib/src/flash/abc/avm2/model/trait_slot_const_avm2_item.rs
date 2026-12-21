//! // SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.TraitSlotConstAVM2Item`
//! (`toSource` has no Java counterpart here; Java `returnType()` returns null — the port substitutes the unbounded type. The trait-declaration printing in `appendTo` landed in 6e-98 over `trait_convert::slot_const_to_string`; the writer trait/method marker calls around it (endMethod/startTrait/...) have no plain-core hooks (port-wide drops). Equality covers the scalar fields and assigned value; the in-tree `Trait` has no equality to compare.)

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};

/// Trait slot/const marker item (Java `TraitSlotConstAVM2Item`).
#[derive(Debug)]
pub struct TraitSlotConstAvm2Item {
    avm2: Avm2ItemBase,
    /// Trait (Java `trait`; FFDec `TraitSlotConst`
    /// mapped to the in-tree `ash_abc_core::structured::Trait`).
    pub trait_: ash_abc_core::structured::Trait,
    /// Assigned value (Java `assignedValue`).
    pub assigned_value: Option<Box<dyn GraphTargetItem>>,
    /// Static flag (Java `isStatic`).
    pub is_static: bool,
    /// Script index (Java `scriptIndex`).
    pub script_index: i32,
    /// Class index (Java `classIndex`).
    pub class_index: i32,
    /// Initializer (Java `initializer`).
    pub initializer: i32,
    /// Method index (Java `methodIndex`).
    pub method_index: i32,
    /// Trait index (Java `traitIndex`).
    pub trait_index: i32,
}

impl Clone for TraitSlotConstAvm2Item {
    fn clone(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            trait_: self.trait_.clone(),
            assigned_value: self.assigned_value.as_ref().map(|item| item.clone_box()),
            is_static: self.is_static,
            script_index: self.script_index,
            class_index: self.class_index,
            initializer: self.initializer,
            method_index: self.method_index,
            trait_index: self.trait_index,
        }
    }
}

impl TraitSlotConstAvm2Item {
    /// Constructs the item (Java constructor, parameter
    /// order preserved).
    #[must_use]
    #[expect(
        clippy::too_many_arguments,
        reason = "Java constructor arity is 10 (instruction, line start, trait, value, static, script/class/init/method/trait indices)"
    )]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        trait_: ash_abc_core::structured::Trait,
        assigned_value: Option<Box<dyn GraphTargetItem>>,
        is_static: bool,
        script_index: i32,
        class_index: i32,
        initializer: i32,
        method_index: i32,
        trait_index: i32,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(
                instruction,
                line_start_ins,
                crate::graph::graph_target_item::PRECEDENCE_PRIMARY,
            ),
            trait_,
            assigned_value,
            is_static,
            script_index,
            class_index,
            initializer,
            method_index,
            trait_index,
        }
    }

    /// Constructs from untyped sources (Java
    /// constructor takes `GraphSourceItem`; used when
    /// replacing an existing item whose sources are
    /// untyped — the typed instruction view stays
    /// empty, documented deviation).
    #[must_use]
    #[expect(
        clippy::too_many_arguments,
        reason = "Java constructor arity is 10, as in `new`"
    )]
    pub fn new_with_src(
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        trait_: ash_abc_core::structured::Trait,
        assigned_value: Option<Box<dyn GraphTargetItem>>,
        is_static: bool,
        script_index: i32,
        class_index: i32,
        initializer: i32,
        method_index: i32,
        trait_index: i32,
    ) -> Self {
        let mut avm2 = Avm2ItemBase::new(
            None,
            None,
            crate::graph::graph_target_item::PRECEDENCE_PRIMARY,
        );
        avm2.base.src = instruction;
        avm2.base.line_start_item = line_start_ins;
        Self {
            avm2,
            trait_,
            assigned_value,
            is_static,
            script_index,
            class_index,
            initializer,
            method_index,
            trait_index,
        }
    }

    /// Trait (Java `getTrait`).
    #[must_use]
    pub fn get_trait(&self) -> &ash_abc_core::structured::Trait {
        &self.trait_
    }
}

impl GraphTargetItem for TraitSlotConstAvm2Item {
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
        if let Some(assigned_value) = &self.assigned_value {
            visitor.visit(assigned_value.as_ref());
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let _ = local_data;
        // Retired append path: this item is never constructed
        // by production code (declarations lower through
        // `Stmt::TraitSlotConst`); see FLEX-389 survey.
        ItemTokens::literal_as3("")
    }

    fn needs_semicolon(&self) -> bool {
        false
    }

    fn handles_new_line(&self) -> bool {
        true
    }

    fn has_single_new_line_around(&self) -> bool {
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
        other
            .as_any()
            .downcast_ref::<TraitSlotConstAvm2Item>()
            .is_some_and(|other_item| {
                other_item.is_static == self.is_static
                    && other_item.script_index == self.script_index
                    && other_item.class_index == self.class_index
                    && other_item.initializer == self.initializer
                    && other_item.method_index == self.method_index
                    && other_item.trait_index == self.trait_index
                    && match (&self.assigned_value, &other_item.assigned_value) {
                        (None, None) => true,
                        (Some(a), Some(b)) => {
                            crate::graph::graph_target_item::objects_value_equals(
                                a.as_ref(),
                                b.as_ref(),
                            )
                        }
                        _ => false,
                    }
            })
    }
}

impl Avm2Item for TraitSlotConstAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for TraitSlotConstAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
