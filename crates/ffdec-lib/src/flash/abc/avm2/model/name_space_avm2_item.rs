//! // SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.NameSpaceAVM2Item`
//! (`toSource` has no Java counterpart here; `IdentifiersDeobfuscation.printIdentifier` is the existing identity stand-in, and `spaceBeforeCallParenthesis` has no plain-core writer hook, as in sibling items.)

use super::string_avm2_item::escape_action_script_string;
use crate::flash::abc::avm2::avm2_constant_pool::KIND_NAMESPACE;
use crate::graph::item_tokens::{ItemTokens, as3_new_expr};
use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};
use crate::flash::identifiers_deobfuscation::print::print_identifier;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::graph_target_item::NOPRECEDENCE;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::alloc_current;

/// Namespace item (Java `NameSpaceAVM2Item`).
#[derive(Debug)]
pub struct NameSpaceAvm2Item {
    avm2: Avm2ItemBase,
    /// Namespace pool index (Java `namespaceIndex`).
    pub namespace_index: i32,
}

impl NameSpaceAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            namespace_index: self.namespace_index,
        }
    }
}

impl NameSpaceAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            namespace_index: self.namespace_index,
        }
    }
}

impl NameSpaceAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        namespace_index: i32,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, NOPRECEDENCE),
            namespace_index,
        }
    }

    /// Java `hashCode()` (`31`-based over the index).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        31 * 3 + self.namespace_index
    }
}

impl GraphTargetItem for NameSpaceAvm2Item {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(&self, self_id: ItemId) -> Option<ItemId> {
        Some(self_id)
    }

    fn base(&self) -> &TargetBase {
        &self.avm2.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        if self.namespace_index == 0 {
            return ItemTokens::as3_expr(ItemTokens::as3_parsed("*"));
        }
        let Some(constants) = local_data.constants_avm2.as_deref() else {
            // Java dereferences the pool unconditionally
            // (NPE); the port renders an empty namespace.
            return ItemTokens::as3_expr(as3_new_expr("Namespace", "\"\""));
        };
        let raw_name = constants.namespace_raw_name(self.namespace_index);
        let mut chain =
            constants.find_custom_ns_of_namespace(self.namespace_index, local_data.script_index);
        if chain.as_ref().is_none_or(DottedChain::is_empty)
            && constants.namespace_kind(self.namespace_index) == KIND_NAMESPACE
        {
            chain = local_data.generated_namespace(&raw_name).cloned();
        }
        if let Some(chain) = &chain {
            let last = chain.get_last().to_string();
            if !last.is_empty() {
                // Java NameSpaceAVM2Item.appendTo (:68):
                // printIdentifier(swf, used, true, nsname);
                // SWF None + cloned used set (FindDef doc).
                let mut used = local_data.used_deobfuscations.clone();
                let identifier = print_identifier(None, &mut used, true, &last, &[]);
                if !identifier.is_empty() {
                    return ItemTokens::as3_expr(ItemTokens::as3_parsed(&identifier));
                }
            }
        }
        // Java: "new Namespace" + spaceBeforeCallParenthesis(1)
        // + "(" (NameSpaceAVM2Item.java:75; hook is a no-op
        // at shipped formatting defaults, 6e-101).
        let text = format!("\"{}\"", escape_action_script_string(&raw_name));
        ItemTokens::as3_expr(as3_new_expr("Namespace", &text))
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self, _self_id: ItemId) -> ItemId {
        alloc_current(Box::new(TypeItem::from_name(Some("Namespace"))))
    }

    fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<NameSpaceAvm2Item>()
            .is_some_and(|other_item| other_item.namespace_index == self.namespace_index)
    }

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl Avm2Item for NameSpaceAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for NameSpaceAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
