// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.ThisAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`;
//! `getResult` for basic objects returns `None` until the
//! ecma `ObjectType` port lands — Java returns an empty
//! `ObjectType` whose `toString` is `[object <class>]`).

use std::any::Any;
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};
use crate::flash::abc::avm2::instructions::Avm2Instruction;

/// `this` item (Java `ThisAVM2Item`).
#[derive(Debug)]
pub struct ThisAvm2Item {
    avm2: Avm2ItemBase,
    /// Class name (Java `className`).
    pub class_name: Option<DottedChain>,
    /// Basic object flag (Java `basicObject`).
    pub basic_object: bool,
    /// Show class name (Java `showClassName`).
    pub show_class_name: bool,
}

impl ThisAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            class_name: self.class_name.clone(),
            basic_object: self.basic_object,
            show_class_name: self.show_class_name,
        }
    }
}

impl ThisAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            class_name: self.class_name.clone(),
            basic_object: self.basic_object,
            show_class_name: self.show_class_name,
        }
    }
}

impl ThisAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        class_name: Option<DottedChain>,
        basic_object: bool,
        show_class_name: bool,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            class_name,
            basic_object,
            show_class_name,
        }
    }

    /// Whether this is a basic object (Java `isBasicObject`).
    #[must_use]
    pub fn is_basic_object(&self) -> bool {
        self.basic_object
    }
}

impl GraphTargetItem for ThisAvm2Item {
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
        if self.show_class_name
            && let Some(class_name) = &self.class_name
        {
            if local_data
                .fully_qualified_names
                .iter()
                .any(|qualified| qualified == class_name)
            {
                // Java: className.toPrintableString(used,
                // swf, true) + ".this" (ThisAVM2Item.java:117);
                // SWF is None + cloned used set (FindDef doc).
                let mut used = local_data.used_deobfuscations.clone();
                let printed = class_name.to_printable_string(&mut used, None, true);
                return ItemTokens::literal_as3(&format!("{printed}.this"));
            }
            // Java: printIdentifier(swf, used, true, last)
            // (ThisAVM2Item.java:119).
            let mut used = local_data.used_deobfuscations.clone();
            let printed = crate::flash::identifiers_deobfuscation::print::print_identifier(
                None,
                &mut used,
                true,
                class_name.get_last(),
                &[],
            );
            return ItemTokens::literal_as3(&format!("{printed}.this"));
        }
        ItemTokens::literal_as3("this")
    }

    fn get_result(&self) -> Option<EcmaValue> {
        // Java ThisAVM2Item.getResult (:89-100): basic
        // objects yield an ObjectType displaying
        // "[object <className.getLast()>]". Java NPEs on a
        // null class name; the port falls back to "Object".
        if self.basic_object {
            let last = self
                .class_name
                .as_ref()
                .map_or("Object", |chain| chain.get_last());
            // cached per class name (see
            // ObjectType::cached_this_object).
            return Some(EcmaValue::Object(
                crate::flash::ecma::object_type::ObjectType::cached_this_object(last),
            ));
        }
        None
    }

    fn get_result_as_boolean(&self) -> bool {
        // Java ThisAVM2Item.getResultAsBoolean (:103-105).
        true
    }

    fn is_converted_compile_time(&self) -> bool {
        self.is_basic_object()
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        match &self.class_name {
            Some(class_name) => crate::graph::item_arena::alloc_current(Box::new(
                TypeItem::from_chain(class_name.clone()),
            )),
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
        other.as_any().downcast_ref::<ThisAvm2Item>().is_some()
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

impl Avm2Item for ThisAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for ThisAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
