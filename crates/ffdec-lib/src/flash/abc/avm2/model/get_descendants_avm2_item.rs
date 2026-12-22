// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.GetDescendantsAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`;
//! compiler-constructed items carry `name_str` /
//! `opened_namespaces` instead of a multiname item —
//! Java `appendTo` on those would NPE, the port falls
//! back to `name_str`).

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::flash::abc::avm2::parser::script::namespace_item::NamespaceItem;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase, objects_hash_code};

/// Get-descendants item (Java `GetDescendantsAVM2Item`).
#[derive(Debug)]
pub struct GetDescendantsAvm2Item {
    avm2: Avm2ItemBase,
    /// Object (Java `object`).
    pub object: crate::graph::item_arena::ItemId,
    /// Multiname (Java `multiname`).
    pub multiname: Option<crate::graph::item_arena::ItemId>,
    /// Opened namespaces (Java `openedNamespaces`;
    /// compiler-constructed items).
    pub opened_namespaces: Vec<NamespaceItem>,
    /// Name string (Java `nameStr`;
    /// compiler-constructed items).
    pub name_str: Option<String>,
}

impl GetDescendantsAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: arena.copy_subtree(self.object),
            multiname: self.multiname.map(|id| arena.copy_subtree(id)),
            opened_namespaces: self.opened_namespaces.clone(),
            name_str: self.name_str.clone(),
        }
    }
}

impl GetDescendantsAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: self.object,
            multiname: self.multiname,
            opened_namespaces: self.opened_namespaces.clone(),
            name_str: self.name_str.clone(),
        }
    }
}

impl GetDescendantsAvm2Item {
    /// Constructs the item (Java decompiler constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        object: crate::graph::item_arena::ItemId,
        multiname: Option<crate::graph::item_arena::ItemId>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            object,
            multiname,
            opened_namespaces: Vec::new(),
            name_str: None,
        }
    }

    /// Constructs the item for compilation (Java
    /// compiler constructor).
    #[must_use]
    pub fn new_for_compiler(
        object: crate::graph::item_arena::ItemId,
        name_str: Option<String>,
        opened_namespaces: Vec<NamespaceItem>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(None, None, PRECEDENCE_PRIMARY),
            object,
            multiname: None,
            opened_namespaces,
            name_str,
        }
    }

    /// Java `hashCode()` (`67`-based over object and
    /// multiname; child hashes via `objects_hash_code`,
    /// see `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 7;
        hash =
            67 * hash + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(self.object)));
        hash = 67 * hash
            + objects_hash_code(
                self.multiname
                    .and_then(crate::graph::item_arena::item_rc)
                    .as_ref()
                    .map(|rc| &***rc),
            );
        hash
    }
}

impl GraphTargetItem for GetDescendantsAvm2Item {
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

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.object);
        if let Some(multiname) = self.multiname {
            visitor.visit(multiname);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let object_toks = crate::graph::item_arena::with_item(self.object, |item| {
            item.tokens(local_data).render_as3()
        })
        .unwrap_or_default();
        let object_toks: String =
            if crate::graph::item_arena::with_item(self.object, |item| item.get_precedence())
                .unwrap_or_default()
                > PRECEDENCE_PRIMARY
            {
                format!("({object_toks})")
            } else {
                object_toks
            };
        let suffix: String = (match &self.multiname {
            Some(multiname) => Some(
                crate::graph::item_arena::with_item(*multiname, |item| item.tokens(local_data))
                    .unwrap_or_default()
                    .render_as3(),
            ),
            None => self
                .name_str
                .as_ref()
                .map(|name_str| ItemTokens::literal_as3(name_str).render_as3()),
        })
        .unwrap_or_default();
        ItemTokens::literal_as3(&format!("{object_toks}..{suffix}"))
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed())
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
            .downcast_ref::<GetDescendantsAvm2Item>()
            .is_some_and(|other_item| {
                objects_value_equals(self.object, other_item.object)
                    && match (&self.multiname, &other_item.multiname) {
                        (None, None) => true,
                        (Some(a), Some(b)) => objects_value_equals(*a, *b),
                        _ => false,
                    }
            })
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

impl Avm2Item for GetDescendantsAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for GetDescendantsAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
