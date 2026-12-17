// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.As2ClassMemberScope`
//! (`forFunction` deferred until the `FunctionActionItem`
//! port lands; the parser/script `VariableActionItem`
//! root branch of `path` is deferred on the same slice).
//!
//! Documented deviations: `path()` resolves the
//! `VariableActionItem` root branch by returning `None`
//! (that item type is not ported yet).

use std::collections::HashSet;

use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::local_data::LocalData;

use super::action_item::is_valid_name;
use super::direct_value_action_item::DirectValueActionItem;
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
    pub fn new(class_name: &dyn GraphTargetItem, members: HashSet<String>) -> Self {
        Self {
            class_path: path(class_name),
            members,
            shadowed: HashSet::new(),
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
        object: &dyn GraphTargetItem,
        member: &dyn GraphTargetItem,
        local_data: &LocalData,
    ) -> bool {
        let Some(scope) = &local_data.as2_class_member_scope else {
            return false;
        };
        let Some(direct) = member.as_any().downcast_ref::<DirectValueActionItem>() else {
            return false;
        };
        if !direct.is_string() {
            return false;
        }
        let Some(name) = direct.get_as_string() else {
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

/// Dotted path of an item chain (Java private static
/// `path`); `None` where Java returns `null`.
#[must_use]
pub fn path(item: &dyn GraphTargetItem) -> Option<Vec<String>> {
    let mut result: Vec<String> = Vec::new();
    let mut current: &dyn GraphTargetItem = item;
    while let Some(member) = current.as_any().downcast_ref::<GetMemberActionItem>() {
        let name_item = member
            .member_name
            .as_any()
            .downcast_ref::<DirectValueActionItem>()?;
        if !name_item.is_string() {
            return None;
        }
        result.insert(0, name_item.get_as_string()?);
        current = member.object.as_ref();
    }
    // Java `VariableActionItem` root branch deferred
    // (parser/script item unported).
    let root = {
        let variable = current.as_any().downcast_ref::<GetVariableActionItem>()?;
        let name_item = variable
            .name
            .as_any()
            .downcast_ref::<DirectValueActionItem>()?;
        if !name_item.is_string() {
            return None;
        }
        name_item.get_as_string()?
    };
    if root != "_global" {
        result.insert(0, root);
    }
    Some(result)
}
