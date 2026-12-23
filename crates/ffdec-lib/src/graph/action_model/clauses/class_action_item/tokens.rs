// SPDX-License-Identifier: LGPL-3.0-or-later
//! `class_tokens` rendering and the `GraphTargetItem`
//! impl for `ClassActionItem` (split for the layout
//! limit).

use std::collections::{HashMap, HashSet};

use ash_ast::as2::ast::{
    ClassMember as As2ClassMember, ClassMemberAttribute as As2ClassMemberAttribute,
    Declaration as As2Declaration, ExprKind as As2ExprKind, Statement as As2Statement,
    StatementKind as As2StatementKind,
};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

use crate::graph::graph_target_item::TargetBase;
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::{ItemArena, ItemId, current_arena};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{LocalDataParts, RenderState, SharedContext};
use crate::graph::type_item::TypeItem;
use crate::graph::unit_arena::must_rc;

use super::super::super::action_item::{
    append_no_quotes_tokens, print_identifier, to_string_no_quotes,
};
use super::super::super::as2_class_member_scope::As2ClassMemberScope;
use super::super::super::function_action_item::FunctionActionItem;
use super::super::class_item_detection::make_print_obfuscated;
use super::super::without_global;
use super::ClassActionItem;

impl ClassActionItem {
    pub fn class_tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        let name_text = match current_arena() {
            Some(arena) => {
                append_no_quotes_tokens(arena.borrow().get(self.class_name), shared, state)
                    .render_as2()
            }
            None => String::new(),
        };
        let extends_text: String =
            self.extends_op
                .map_or_else(String::new, |extends_id| match current_arena() {
                    Some(arena) => {
                        append_no_quotes_tokens(arena.borrow().get(extends_id), shared, state)
                            .render_as2()
                    }
                    None => String::new(),
                });
        let implements_texts: Vec<String> = if self.implements_op.is_empty() {
            Vec::new()
        } else {
            self.implements_op
                .iter()
                .map(|id| {
                    let Some(arena) = current_arena() else {
                        return String::new();
                    };
                    let copy = arena.borrow_mut().copy_subtree(*id);
                    make_print_obfuscated(copy);
                    let stripped = without_global(copy);
                    must_rc(stripped).tokens(shared, state).render_as2()
                })
                .collect()
        };
        let (members, member_texts, structural) = self.class_members(shared, state);
        if !structural {
            let extends_part = if extends_text.is_empty() {
                String::new()
            } else {
                [" extends ", extends_text.as_str()].concat()
            };
            let implements_part = if implements_texts.is_empty() {
                String::new()
            } else {
                [" implements ", implements_texts.join(", ").as_str()].concat()
            };
            return ItemTokens::as2_stmt(As2Statement::placeholder(format!(
                "class {name_text}{extends_part}{implements_part} {{\n{}\n}}",
                member_texts.join("\n")
            )));
        }
        ItemTokens::as2_stmt(As2Spanned::new(
            As2Span::default(),
            As2StatementKind::Class {
                name: As2Spanned::new(As2Span::default(), name_text),
                extends: if extends_text.is_empty() {
                    None
                } else {
                    Some(As2Spanned::new(As2Span::default(), extends_text))
                },
                implements: implements_texts
                    .into_iter()
                    .map(|text| As2Spanned::new(As2Span::default(), text))
                    .collect(),
                members,
            },
        ))
    }
}

type ClassMembers = (
    Vec<(
        As2Spanned<As2ClassMember>,
        HashMap<As2ClassMemberAttribute, As2Span>,
    )>,
    Vec<String>,
    bool,
);

impl ClassActionItem {
    fn class_members(&self, shared: &SharedContext, state: &RenderState) -> ClassMembers {
        let mut members = Vec::new();
        let mut member_texts: Vec<String> = Vec::new();
        let mut structural = true;
        for pass in 1..=2 {
            for (index, (key, value)) in self.traits.iter().enumerate() {
                let is_function = value.is_some_and(|id| {
                    current_arena().is_some_and(|arena| {
                        arena
                            .borrow()
                            .get(id)
                            .as_item::<FunctionActionItem>()
                            .is_some()
                    })
                });
                // Pass 1: variables; pass 2: methods.
                if (pass == 1 && is_function) || (pass == 2 && !is_function) {
                    continue;
                }
                let is_static = self.traits_static.get(index).copied().unwrap_or(false);
                let (member, text, ok) =
                    Self::trait_member(*key, *value, is_function, is_static, shared, state);
                member_texts.push(text);
                if !ok {
                    structural = false;
                }
                if let Some(member) = member {
                    let mut attrs: HashMap<As2ClassMemberAttribute, As2Span> = HashMap::new();
                    if is_static {
                        attrs.insert(As2ClassMemberAttribute::Static, As2Span::default());
                    }
                    members.push((member, attrs));
                }
            }
        }
        for var_name in &self.uninitialized_vars {
            let decl = As2Declaration {
                name: As2Spanned::new(As2Span::default(), var_name.clone()),
                value: None,
                type_name: None,
            };
            member_texts.push(decl_stmt_render(&decl));
            members.push((
                As2Spanned::new(As2Span::default(), As2ClassMember::Variable(decl)),
                HashMap::new(),
            ));
        }
        (members, member_texts, structural)
    }

    fn trait_member(
        key: ItemId,
        value: Option<ItemId>,
        is_function: bool,
        is_static: bool,
        shared: &SharedContext,
        state: &RenderState,
    ) -> (Option<As2Spanned<As2ClassMember>>, String, bool) {
        let with_static = |text: String| {
            if is_static {
                ["static ", text.as_str()].concat()
            } else {
                text
            }
        };
        if let Some(value_id) = value {
            let Some(tokens) =
                current_arena().map(|arena| arena.borrow().get(value_id).tokens(shared, state))
            else {
                return (None, String::new(), false);
            };
            let text = with_static(tokens.render_as2());
            let expr = tokens.expr_as2();
            if is_function && let As2ExprKind::Function(f) = expr.value {
                (
                    Some(As2Spanned::new(
                        As2Span::default(),
                        As2ClassMember::Function(f),
                    )),
                    text,
                    true,
                )
            } else {
                (None, text, false)
            }
        } else {
            let printed = current_arena().map_or_else(String::new, |arena| {
                print_identifier(&to_string_no_quotes(arena.borrow().get(key), shared, state))
            });
            let decl = As2Declaration {
                name: As2Spanned::new(As2Span::default(), printed),
                value: None,
                type_name: None,
            };
            let text = with_static(decl_stmt_render(&decl));
            (
                Some(As2Spanned::new(
                    As2Span::default(),
                    As2ClassMember::Variable(decl),
                )),
                text,
                true,
            )
        }
    }
}

fn decl_stmt_render(decl: &As2Declaration) -> String {
    ItemTokens::as2_stmt(As2Spanned::new(
        As2Span::default(),
        As2StatementKind::Declare(vec![As2Spanned::new(As2Span::default(), decl.clone())]),
    ))
    .render_as2()
}

use crate::graph::graph_target_item::GraphTargetItem;

impl GraphTargetItem for ClassActionItem {
    fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        if let Some(arena) = current_arena() {
            let _arena = arena.borrow();
            visitor.visit(self.class_name);
            if let Some(extends_op) = &self.extends_op {
                visitor.visit(*extends_op);
            }
        }
        if let Some(arena) = current_arena() {
            let _arena = arena.borrow();
            for id in &self.implements_op {
                visitor.visit(*id);
            }
        }
        if let Some(arena) = current_arena() {
            let _arena = arena.borrow();
            for (key, value) in &self.traits {
                visitor.visit(*key);
                if let Some(value_id) = value {
                    visitor.visit(*value_id);
                }
            }
        }
    }

    fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        let mut static_members: HashSet<String> = HashSet::new();
        for (index, (key, value)) in self.traits.iter().enumerate() {
            if self.traits_static.get(index).copied().unwrap_or(false) {
                let Some(arena) = current_arena() else {
                    continue;
                };
                let arena = arena.borrow();
                let name = to_string_no_quotes(arena.get(*key), shared, state);
                static_members.insert(name.clone());
                if let Some(function) =
                    value.and_then(|id| arena.get(id).as_item::<FunctionActionItem>())
                    && ((function.is_getter && name.starts_with("__get__"))
                        || (function.is_setter && name.starts_with("__set__")))
                {
                    static_members.insert(name[7..].to_string());
                }
            }
        }
        let mut owned = LocalDataParts {
            shared: shared.clone(),
            state: state.clone(),
        };
        owned.shared.as2_class_member_scope =
            current_arena().map(|_arena| As2ClassMemberScope::new(self.class_name, static_members));
        self.class_tokens(&owned.shared, &owned.state)
    }

    fn needs_semicolon(&self) -> bool {
        false
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(&self, _self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}
