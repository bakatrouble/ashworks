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
use ash_ast::as3::ast::{Expr as As3Expr, ExprKind as As3ExprKind, Selector, SelectorKind};

use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase, objects_hash_code};
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::with_item;

/// Get-descendants item (Java `GetDescendantsAVM2Item`).
#[derive(Debug)]
pub struct GetDescendantsAvm2Item {
    avm2: Avm2ItemBase,
    /// Object (Java `object`).
    pub object: ItemId,
    /// Multiname (Java `multiname`).
    pub multiname: Option<ItemId>,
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
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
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
        object: ItemId,
        multiname: Option<ItemId>,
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
        object: ItemId,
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
        hash = 67 * hash + objects_hash_code(Some(self.object));
        hash = 67 * hash + objects_hash_code(self.multiname);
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

    fn get_through_not_compilable<'a>(&self, self_id: ItemId) -> Option<ItemId> {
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
        let mut base = with_item(self.object, |item| item.tokens(local_data)).map_or_else(
            || As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
            ItemTokens::expr_as3,
        );
        if with_item(self.object, |item| item.get_precedence()).unwrap_or_default()
            > PRECEDENCE_PRIMARY
        {
            base = As3Expr::spanless(As3ExprKind::Paren(vec![base]));
        }
        let suffix = match &self.multiname {
            Some(multiname) => with_item(*multiname, |item| item.tokens(local_data)).map_or_else(
                || As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
                ItemTokens::expr_as3,
            ),
            None => self.name_str.as_ref().map_or_else(
                || As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
                |name_str| ItemTokens::as3_parsed(name_str),
            ),
        };
        let selector = match suffix.kind {
            As3ExprKind::Ident(name) => SelectorKind::Name(name),
            As3ExprKind::Qualified(q) => SelectorKind::Qualified(q),
            other => SelectorKind::Computed(Box::new(As3Expr::spanless(other))),
        };
        ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Member {
            base: Box::new(base),
            selector: Selector::spanless(SelectorKind::Descendants(Box::new(selector))),
        }))
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self, _self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    fn needs_semicolon(&self) -> bool {
        true
    }

    fn item_equals(&self, other: &ItemRc) -> bool {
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

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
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
