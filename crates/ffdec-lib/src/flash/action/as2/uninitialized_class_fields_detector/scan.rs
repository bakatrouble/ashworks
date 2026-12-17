// SPDX-License-Identifier: LGPL-3.0-or-later
//! Package registration and assignment scans of
//! `UninitializedClassFieldsDetector` (Java phase 1
//! registration + `this.x` scan, phase 2 static scan).

use std::rc::Rc;

use crate::flash::action::as2::method::Method;
use crate::flash::action::as2::trait_::Trait;
use crate::flash::action::as2::variable::Variable;
use crate::flash::action::model::call_method_action_item::CallMethodActionItem;
use crate::flash::action::model::clauses::class_action_item::ClassActionItem;
use crate::flash::action::model::clauses::interface_action_item::InterfaceActionItem;
use crate::flash::action::model::delete_action_item::DeleteActionItem;
use crate::flash::action::model::direct_value_action_item::DirectValueActionItem;
use crate::flash::action::model::function_action_item::FunctionActionItem;
use crate::flash::action::model::get_member_action_item::GetMemberActionItem;
use crate::flash::action::model::new_method_action_item::NewMethodActionItem;
use crate::flash::action::model::set_member_action_item::SetMemberActionItem;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::graph_target_item::helpers::visit_recursively;
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;

use super::{
    ClassInheritanceMap, ClassTraitsMap, TraitAccumulator, contains_trait, get_full_path, join_path,
};

/// Registers interfaces/classes found at the top level
/// of a `__Packages.*` script tree (Java phase 1 first
/// loop).
pub(super) fn register_packages_tree(
    tree: &[Box<dyn GraphTargetItem>],
    class_traits: &mut ClassTraitsMap,
    class_inheritance: &mut ClassInheritanceMap,
) {
    for item in tree {
        if let Some(interface) = item.as_any().downcast_ref::<InterfaceActionItem>() {
            let class_name = join_path(interface.name.as_ref());
            let parents = class_inheritance.entry(class_name.clone()).or_default();
            parents.clear();
            for imp in &interface.super_interfaces {
                parents.push(join_path(imp.as_ref()));
            }
        }
        if let Some(class) = item.as_any().downcast_ref::<ClassActionItem>() {
            let class_name = join_path(class.class_name.as_ref());
            let parents = class_inheritance.entry(class_name.clone()).or_default();
            parents.clear();
            let traits = class_traits.entry(class_name.clone()).or_default();
            for (index, (key, value)) in class.traits.iter().enumerate() {
                let Some(dv) = key.as_any().downcast_ref::<DirectValueActionItem>() else {
                    continue;
                };
                let Some(name) = dv.get_as_string() else {
                    continue;
                };
                let is_static = class.traits_static.get(index).copied().unwrap_or(false);
                if value
                    .as_ref()
                    .is_some_and(|v| v.as_any().downcast_ref::<FunctionActionItem>().is_some())
                {
                    if let Some(short_name) = name
                        .strip_prefix("__get__")
                        .or_else(|| name.strip_prefix("__set__"))
                    {
                        traits.insert(
                            short_name.to_string(),
                            Rc::new(Variable::new(
                                is_static,
                                short_name,
                                short_name,
                                &class_name,
                            )) as Rc<dyn Trait>,
                        );
                    }
                    traits.insert(
                        name.clone(),
                        Rc::new(Method::new(is_static, &name, "Unknown", &class_name))
                            as Rc<dyn Trait>,
                    );
                } else {
                    traits.insert(
                        name.clone(),
                        Rc::new(Variable::new(is_static, &name, &name, &class_name))
                            as Rc<dyn Trait>,
                    );
                }
            }
            if let Some(extends) = &class.extends_op {
                parents.push(join_path(extends.as_ref()));
            } else {
                parents.push("Object".to_string());
            }
            for imp in &class.implements_op {
                parents.push(join_path(imp.as_ref()));
            }
        }
    }
}

/// Visitor for the `this.x` scan (Java anonymous visitor
/// in the phase 1 second loop).
struct ThisAssignVisitor<'a> {
    class_name: String,
    class_traits: &'a ClassTraitsMap,
    class_inheritance: &'a ClassInheritanceMap,
    result_instance: &'a mut TraitAccumulator,
}

impl GraphTargetVisitorInterface for ThisAssignVisitor<'_> {
    fn visit(&mut self, item: &dyn GraphTargetItem) -> bool {
        if let Some(path) = get_full_path(item) {
            let (parent, last) = path.split_at(path.len() - 1);
            let name = &last[0];
            if parent == ["this"]
                && !contains_trait(
                    self.class_traits,
                    self.class_inheritance,
                    &self.class_name,
                    name,
                )
                && !self
                    .result_instance
                    .get(&self.class_name)
                    .is_some_and(|traits| traits.iter().any(|(n, _)| n == name))
            {
                self.result_instance
                    .entry(self.class_name.clone())
                    .or_default()
                    .push((
                        name.clone(),
                        Rc::new(Variable::new(false, name, "", &self.class_name)) as Rc<dyn Trait>,
                    ));
            }
        }
        true
    }
}

/// Scans class trait bodies for `this.x` assignments
/// (Java phase 1 second loop).
pub(super) fn scan_this_assignments(
    tree: &[Box<dyn GraphTargetItem>],
    class_traits: &ClassTraitsMap,
    class_inheritance: &ClassInheritanceMap,
    result_instance: &mut TraitAccumulator,
) {
    for item in tree {
        let Some(class) = item.as_any().downcast_ref::<ClassActionItem>() else {
            continue;
        };
        let class_name = join_path(class.class_name.as_ref());
        for (_, value) in &class.traits {
            let Some(value) = value else {
                continue;
            };
            let mut visitor = ThisAssignVisitor {
                class_name: class_name.clone(),
                class_traits,
                class_inheritance,
                result_instance,
            };
            if visitor.visit(value.as_ref()) {
                visit_recursively(value.as_ref(), &mut visitor);
            }
        }
    }
}

/// Visitor for the static `ClassName.x` scan (Java
/// anonymous visitor in phase 2).
struct StaticAssignVisitor<'a> {
    class_traits: &'a ClassTraitsMap,
    class_inheritance: &'a ClassInheritanceMap,
    result_instance: &'a TraitAccumulator,
    result_static: &'a mut TraitAccumulator,
}

impl GraphTargetVisitorInterface for StaticAssignVisitor<'_> {
    fn visit(&mut self, item: &dyn GraphTargetItem) -> bool {
        let any = item.as_any();
        let is_candidate = any.downcast_ref::<SetMemberActionItem>().is_some()
            || any.downcast_ref::<CallMethodActionItem>().is_some()
            || any.downcast_ref::<NewMethodActionItem>().is_some()
            || any.downcast_ref::<DeleteActionItem>().is_some()
            || any.downcast_ref::<GetMemberActionItem>().is_some();
        if is_candidate && let Some(path) = get_full_path(item) {
            let (parent, last) = path.split_at(path.len() - 1);
            let class_name = parent.join(".");
            let name = &last[0];
            if self.class_inheritance.contains_key(&class_name)
                && !contains_trait(self.class_traits, self.class_inheritance, &class_name, name)
                && !self
                    .result_instance
                    .get(&class_name)
                    .is_some_and(|traits| traits.iter().any(|(n, _)| n == name))
                && !self
                    .result_static
                    .get(&class_name)
                    .is_some_and(|traits| traits.iter().any(|(n, _)| n == name))
            {
                self.result_static
                    .entry(class_name.clone())
                    .or_default()
                    .push((
                        name.clone(),
                        Rc::new(Variable::new(true, name, "", &class_name)) as Rc<dyn Trait>,
                    ));
            }
        }
        true
    }
}

/// Scans a script tree for static `ClassName.x` usages
/// (Java phase 2 per-script visitor).
pub(super) fn scan_static_assignments(
    tree: &[Box<dyn GraphTargetItem>],
    class_traits: &ClassTraitsMap,
    class_inheritance: &ClassInheritanceMap,
    result_instance: &TraitAccumulator,
    result_static: &mut TraitAccumulator,
) {
    let mut visitor = StaticAssignVisitor {
        class_traits,
        class_inheritance,
        result_instance,
        result_static,
    };
    for item in tree {
        if visitor.visit(item.as_ref()) {
            visit_recursively(item.as_ref(), &mut visitor);
        }
    }
}
