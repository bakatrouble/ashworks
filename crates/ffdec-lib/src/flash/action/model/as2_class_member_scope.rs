// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.As2ClassMemberScope`.

use std::collections::HashSet;

use crate::graph::model::local_data::LocalData;

use crate::flash::action::parser::script::variable_action_item::VariableActionItem;
use crate::graph::graph_target_item::helpers::visit_recursively;
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;

use super::action_item::is_valid_name;
use super::define_local_action_item::DefineLocalActionItem;
use super::direct_value_action_item::DirectValueActionItem;
use super::function_action_item::FunctionActionItem;
use super::get_member_action_item::GetMemberActionItem;
use super::get_variable_action_item::GetVariableActionItem;

/// AS2 class member scope (Java `As2ClassMemberScope`).
#[derive(Debug, Clone)]
pub struct As2ClassMemberScope {
    class_path: Option<Vec<String>>,
    members: HashSet<String>,
    shadowed: HashSet<String>,
}

impl As2ClassMemberScope {
    /// Constructs from a class-name item and the member
    /// set (Java `(GraphTargetItem, Set<String>)`
    /// constructor).
    #[must_use]
    pub fn new(class_name: crate::graph::item_arena::ItemId, members: HashSet<String>) -> Self {
        Self {
            class_path: path(class_name),
            members,
            shadowed: HashSet::new(),
        }
    }

    /// Scope inside a function body (Java `forFunction`):
    /// parameter names, register names and nested
    /// function/define-local names shadow members.
    #[must_use]
    pub fn for_function(&self, function: &FunctionActionItem) -> Self {
        let mut names: HashSet<String> = self.shadowed.clone();
        names.extend(function.param_names.iter().cloned());
        names.extend(function.reg_names.values().cloned());
        let mut visitor = ShadowVisitor { names: &mut names };
        if crate::graph::item_arena::current_arena().is_some() {
            for id in function.actions.clone() {
                let action_rc = crate::graph::unit_arena::must_rc(id);
                if visitor.visit(id) {
                    visit_recursively(&**action_rc, &mut visitor);
                }
            }
        }
        Self {
            class_path: self.class_path.clone(),
            members: self.members.clone(),
            shadowed: names,
        }
    }

    /// Scope with an additional shadowed name (Java
    /// `withShadowedName`).
    #[must_use]
    pub fn with_shadowed_name(&self, name: &str) -> Self {
        let mut shadowed = self.shadowed.clone();
        shadowed.insert(name.to_string());
        Self {
            class_path: self.class_path.clone(),
            members: self.members.clone(),
            shadowed,
        }
    }

    /// Class path (Java `classPath`).
    #[must_use]
    pub fn class_path(&self) -> Option<&[String]> {
        self.class_path.as_deref()
    }

    /// Member names (Java `members`).
    #[must_use]
    pub fn members(&self) -> &HashSet<String> {
        &self.members
    }

    /// Shadowed names (Java `shadowed`).
    #[must_use]
    pub fn shadowed(&self) -> &HashSet<String> {
        &self.shadowed
    }

    /// Whether `object.member` may print shortened
    /// (Java static `canShorten`).
    #[must_use]
    pub fn can_shorten(
        object: crate::graph::item_arena::ItemId,
        member: crate::graph::item_arena::ItemId,
        local_data: &LocalData,
    ) -> bool {
        let Some(scope) = &local_data.as2_class_member_scope else {
            return false;
        };
        let Some(name) = crate::graph::item_arena::with_item(member, |item| {
            item.as_any()
                .downcast_ref::<DirectValueActionItem>()
                .filter(|direct| direct.is_string())
                .and_then(DirectValueActionItem::get_as_string)
        })
        .flatten() else {
            return false;
        };
        is_valid_name(&name, &[])
            && scope.members.contains(&name)
            && !scope.shadowed.contains(&name)
            && scope.class_path.as_ref().is_some_and(|class_path| {
                !class_path.is_empty()
                    && !scope.shadowed.contains(&class_path[0])
                    && scope.class_path == path(object)
            })
    }
}

/// `forFunction` shadow collector (Java anonymous
/// visitor).
struct ShadowVisitor<'a> {
    names: &'a mut HashSet<String>,
}

impl GraphTargetVisitorInterface for ShadowVisitor<'_> {
    fn visit(&mut self, item: crate::graph::item_arena::ItemId) -> bool {
        let item_rc = crate::graph::unit_arena::must_rc(item);
        let item = &**item_rc;
        if let Some(inner) = item.as_any().downcast_ref::<FunctionActionItem>() {
            self.names.insert(inner.function_name.clone());
            return false;
        }
        if let Some(define) = item.as_any().downcast_ref::<DefineLocalActionItem>()
            && let Some(dv) = crate::graph::unit_arena::must_rc(define.name)
                .as_any()
                .downcast_ref::<DirectValueActionItem>()
            && dv.is_string()
            && let Some(s) = dv.get_as_string()
        {
            self.names.insert(s);
        }
        true
    }
}

/// Dotted path of an item chain (Java private static
/// `path`); `None` where Java returns `null`.
#[must_use]
pub fn path(item: crate::graph::item_arena::ItemId) -> Option<Vec<String>> {
    let mut result: Vec<String> = Vec::new();
    let mut current = item;
    while let Some((member_name, object_id)) =
        crate::graph::item_arena::with_item(current, |item| {
            item.as_any()
                .downcast_ref::<GetMemberActionItem>()
                .map(|member| (member.member_name, member.object))
        })
        .flatten()
    {
        let name_opt = crate::graph::item_arena::with_item(member_name, |item| {
            item.as_any()
                .downcast_ref::<DirectValueActionItem>()
                .filter(|direct| direct.is_string())
                .and_then(DirectValueActionItem::get_as_string)
        })
        .flatten()?;
        result.insert(0, name_opt);
        current = object_id;
    }
    let root = crate::graph::item_arena::with_item(current, |item| {
        if let Some(variable) = item.as_any().downcast_ref::<VariableActionItem>() {
            return Some(variable.get_variable_name().to_string());
        }
        let variable = item.as_any().downcast_ref::<GetVariableActionItem>()?;
        crate::graph::item_arena::with_item(variable.name, |name_item| {
            name_item
                .as_any()
                .downcast_ref::<DirectValueActionItem>()
                .filter(|direct| direct.is_string())
                .and_then(DirectValueActionItem::get_as_string)
        })
        .flatten()
    })
    .flatten()?;
    if root != "_global" {
        result.insert(0, root);
    }
    Some(result)
}
