// SPDX-License-Identifier: LGPL-3.0-or-later
//! Class/interface conversion (split of `expr_as2_clauses`
//! for the <400-line layout limit).

use super::{
    As2ClassMember, As2ClassMemberKind, As2ClassMemberScope, ClassActionItem, ConvertCtx, Expr,
    ExprKind, ExprRef, FunctionActionItem, HashSet, InterfaceActionItem, Rc, convert_expr,
    make_print_obfuscated, no_quotes_expr, no_quotes_name, print_identifier, without_global,
};
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::current_arena;
use crate::graph::model::local_data::LocalDataParts;
use crate::graph::type_item::TypeItem;

pub(super) fn convert_class(ctx: &mut ConvertCtx<'_>, v: &ClassActionItem, line: i32) -> ExprRef {
    let Some(arena) = current_arena() else {
        let fallback = TypeItem::unbounded_boxed();
        return Expr::at(
            ExprKind::As2Class {
                name: no_quotes_expr(ctx, fallback, line),
                extends: None,
                implements: Vec::new(),
                members: Vec::new(),
                uninitialized: Vec::new(),
            },
            line,
        );
    };
    let static_members: HashSet<String> = {
        let arena = arena.borrow();
        let mut static_members: HashSet<String> = HashSet::new();
        for (index, (key, value)) in v.traits.iter().enumerate() {
            if v.traits_static.get(index).copied().unwrap_or(false) {
                let name = no_quotes_name(ctx, *key);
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
        static_members
    };
    let mut scoped = LocalDataParts {
        shared: ctx.shared().clone(),
        state: ctx.state().clone(),
    };
    scoped.shared.as2_class_member_scope =
        Some(As2ClassMemberScope::new(v.class_name, static_members));
    let previous = ctx.set_scoped_ld(scoped);
    let name = no_quotes_expr(ctx, v.class_name, line);
    let extends = v.extends_op.map(|e| no_quotes_expr(ctx, e, line));
    let mut implements = Vec::with_capacity(v.implements_op.len());
    for id in &v.implements_op {
        let copy = alloc_current(arena.borrow_mut().take_or_clone(*id));
        make_print_obfuscated(copy);
        let stripped = without_global(copy);
        implements.push(convert_expr(ctx, stripped));
    }
    let mut members = Vec::with_capacity(v.traits.len());
    for pass in 1..=2 {
        for (index, (key, value)) in v.traits.iter().enumerate() {
            let is_function = value.is_some_and(|id| {
                arena
                    .borrow()
                    .get(id)
                    .as_item::<FunctionActionItem>()
                    .is_some()
            });
            if (pass == 1 && is_function) || (pass == 2 && !is_function) {
                continue;
            }
            let static_ = v.traits_static.get(index).copied().unwrap_or(false);
            let kind = if let Some(function_id) = value {
                As2ClassMemberKind::Function(convert_expr(ctx, *function_id))
            } else {
                let text = print_identifier(&no_quotes_name(ctx, *key));
                As2ClassMemberKind::Var(Rc::from(text.as_str()))
            };
            members.push(As2ClassMember { static_, kind });
        }
    }
    let uninitialized: Vec<Rc<str>> = v
        .uninitialized_vars
        .iter()
        .map(|s| Rc::from(s.as_str()))
        .collect();
    ctx.restore_ld(previous);
    Expr::at(
        ExprKind::As2Class {
            name,
            extends,
            implements,
            members,
            uninitialized,
        },
        line,
    )
}

pub(super) fn convert_interface(
    ctx: &mut ConvertCtx<'_>,
    v: &InterfaceActionItem,
    line: i32,
) -> ExprRef {
    let name = no_quotes_expr(ctx, v.name, line);
    let supers = match current_arena() {
        Some(arena) => v
            .super_interfaces
            .iter()
            .map(|id| {
                let copy = arena.borrow_mut().copy_subtree(*id);
                no_quotes_expr(ctx, without_global(copy), line)
            })
            .collect(),
        None => Vec::new(),
    };
    Expr::at(ExprKind::As2Interface { name, supers }, line)
}
