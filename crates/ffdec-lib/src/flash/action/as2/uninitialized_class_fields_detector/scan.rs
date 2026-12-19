// SPDX-License-Identifier: LGPL-3.0-or-later
//! Package registration and assignment scans of
//! `UninitializedClassFieldsDetector` (Java phase 1
//! registration + `this.x` scan, phase 2 static scan).
//! Step-7 flip onto IR statements/expressions.

use std::rc::Rc;

use crate::flash::action::as2::method::Method;
use crate::flash::action::as2::trait_::Trait;
use crate::flash::action::as2::variable::Variable;
use crate::ir::{As2ClassMemberKind, ExprKind, ExprRef, Lit, Stmt};

use super::{ClassInheritanceMap, ClassTraitsMap, TraitAccumulator, contains_trait};

/// String carried by a name expression (Java
/// `direct_string` over DirectValue name items).
fn direct_string_expr(expr: &ExprRef) -> Option<String> {
    match &expr.kind {
        ExprKind::Lit(Lit::Str(text)) | ExprKind::NameExpr { text, .. } => Some(text.to_string()),
        ExprKind::GetVariable { name, .. } => direct_string_expr(name),
        _ => None,
    }
}

/// Dotted member path of an expression (Java
/// `getMembersPath`): member chains over a variable /
/// register root.
fn expr_path(expr: &ExprRef) -> Option<Vec<String>> {
    match &expr.kind {
        ExprKind::Member {
            base: Some(base),
            display,
            ..
        } => {
            let mut path = expr_path(base)?;
            path.push(display.to_string());
            Some(path)
        }
        ExprKind::GetVariable { name, .. } => direct_string_expr(name).map(|n| vec![n]),
        ExprKind::NameExpr { text, .. } | ExprKind::Lit(Lit::Str(text)) => {
            Some(vec![text.to_string()])
        }
        _ => None,
    }
}

/// Full assignment path of an expression (Java
/// `getFullPath`).
fn full_path_expr(expr: &ExprRef) -> Option<Vec<String>> {
    match &expr.kind {
        ExprKind::Member { .. } => expr_path(expr),
        ExprKind::Assign { target, .. } => expr_path(target),
        ExprKind::Call { callee, .. } => expr_path(callee),
        ExprKind::CallMethod {
            receiver, method, ..
        } => {
            let mut path = expr_path(receiver)?;
            path.push(method.to_string());
            Some(path)
        }
        ExprKind::GetVariable { name, .. } => direct_string_expr(name).map(|n| vec![n]),
        _ => None,
    }
}

/// Joined dotted path (Java `join_path`).
fn join_expr_path(expr: &ExprRef) -> String {
    expr_path(expr).map_or_default(|path| path.join("."))
}

/// Registers interfaces/classes found at the top level
/// of a `__Packages.*` script tree (Java phase 1 first
/// loop).
pub(super) fn register_packages_tree(
    tree: &[Stmt],
    class_traits: &mut ClassTraitsMap,
    class_inheritance: &mut ClassInheritanceMap,
) {
    for item in tree {
        let Stmt::Expr(expr) = item else {
            continue;
        };
        if let ExprKind::As2Interface { name, supers } = &expr.kind {
            let class_name = join_expr_path(name);
            let parents = class_inheritance.entry(class_name.clone()).or_default();
            parents.clear();
            for imp in supers {
                parents.push(join_expr_path(imp));
            }
        }
        if let ExprKind::As2Class {
            name: class_name_expr,
            extends,
            implements,
            members,
            ..
        } = &expr.kind
        {
            let class_name = join_expr_path(class_name_expr);
            let parents = class_inheritance.entry(class_name.clone()).or_default();
            parents.clear();
            let traits = class_traits.entry(class_name.clone()).or_default();
            for member in members {
                let is_static = member.static_;
                match &member.kind {
                    As2ClassMemberKind::Function(function_expr) => {
                        let (fname, getter, setter) = match &function_expr.kind {
                            ExprKind::As2Function {
                                name,
                                getter,
                                setter,
                                ..
                            } => (
                                name.as_ref()
                                    .map_or_default(std::string::ToString::to_string),
                                *getter,
                                *setter,
                            ),
                            _ => (String::new(), false, false),
                        };
                        if getter || setter {
                            // The converter already stripped
                            // the __get__/__set__ prefix; the
                            // legacy registration inserted
                            // both the short variable and the
                            // prefixed method.
                            traits.insert(
                                fname.clone(),
                                Rc::new(Variable::new(is_static, &fname, &fname, &class_name))
                                    as Rc<dyn Trait>,
                            );
                            let prefixed = if getter {
                                format!("__get__{fname}")
                            } else {
                                format!("__set__{fname}")
                            };
                            traits.insert(
                                prefixed.clone(),
                                Rc::new(Method::new(is_static, &prefixed, "Unknown", &class_name))
                                    as Rc<dyn Trait>,
                            );
                        } else {
                            traits.insert(
                                fname.clone(),
                                Rc::new(Method::new(is_static, &fname, "Unknown", &class_name))
                                    as Rc<dyn Trait>,
                            );
                        }
                    }
                    As2ClassMemberKind::Var(name) => {
                        let name = name.to_string();
                        traits.insert(
                            name.clone(),
                            Rc::new(Variable::new(is_static, &name, &name, &class_name))
                                as Rc<dyn Trait>,
                        );
                    }
                }
            }
            if let Some(extends) = extends {
                parents.push(join_expr_path(extends));
            } else {
                parents.push("Object".to_string());
            }
            for imp in implements {
                parents.push(join_expr_path(imp));
            }
        }
    }
}

/// Walks every expression in a statement tree
/// (Java `visitRecursively` order approximation:
/// statement exprs depth-first, then sublists).
fn walk_exprs(stmts: &[Stmt], visit: &mut dyn FnMut(&ExprRef)) {
    fn walk_expr(expr: &ExprRef, visit: &mut dyn FnMut(&ExprRef)) {
        visit(expr);
        for child in crate::ir::query::children(expr) {
            walk_expr(&child, visit);
        }
    }
    fn walk_stmt(stmt: &Stmt, visit: &mut dyn FnMut(&ExprRef)) {
        for expr in stmt.direct_exprs() {
            walk_expr(&expr, visit);
        }
        for sub in stmt.subs() {
            for child in sub {
                walk_stmt(child, visit);
            }
        }
    }
    for stmt in stmts {
        walk_stmt(stmt, visit);
    }
}

/// Scans class trait bodies for `this.x` assignments
/// (Java phase 1 second loop).
pub(super) fn scan_this_assignments(
    tree: &[Stmt],
    class_traits: &ClassTraitsMap,
    class_inheritance: &ClassInheritanceMap,
    result_instance: &mut TraitAccumulator,
) {
    for item in tree {
        let Stmt::Expr(expr) = item else {
            continue;
        };
        let ExprKind::As2Class {
            name: class_name_expr,
            members,
            ..
        } = &expr.kind
        else {
            continue;
        };
        let class_name = join_expr_path(class_name_expr);
        for member in members {
            let As2ClassMemberKind::Function(function_expr) = &member.kind else {
                continue;
            };
            let ExprKind::As2Function { body, .. } = &function_expr.kind else {
                continue;
            };
            let mut visit = |candidate: &ExprRef| {
                if let Some(path) = full_path_expr(candidate) {
                    let (parent, last) = path.split_at(path.len() - 1);
                    let name = &last[0];
                    if parent == ["this"]
                        && !contains_trait(class_traits, class_inheritance, &class_name, name)
                        && !result_instance
                            .get(&class_name)
                            .is_some_and(|traits| traits.iter().any(|(n, _)| n == name))
                    {
                        result_instance
                            .entry(class_name.clone())
                            .or_default()
                            .push((
                                name.clone(),
                                Rc::new(Variable::new(false, name, "", &class_name))
                                    as Rc<dyn Trait>,
                            ));
                    }
                }
            };
            walk_exprs(body, &mut visit);
        }
    }
}

/// Scans a script tree for static `ClassName.x` usages
/// (Java phase 2 per-script visitor).
pub(super) fn scan_static_assignments(
    tree: &[Stmt],
    class_traits: &ClassTraitsMap,
    class_inheritance: &ClassInheritanceMap,
    result_instance: &TraitAccumulator,
    result_static: &mut TraitAccumulator,
) {
    fn is_candidate(expr: &ExprRef) -> bool {
        match &expr.kind {
            ExprKind::Assign { target, .. } => matches!(target.kind, ExprKind::Member { .. }),
            ExprKind::Call { .. } | ExprKind::CallMethod { .. } | ExprKind::Member { .. } => true,
            _ => false,
        }
    }
    let mut visit = |expr: &ExprRef| {
        if is_candidate(expr)
            && let Some(path) = full_path_expr(expr)
            && path.len() >= 2
        {
            let (parent, last) = path.split_at(path.len() - 1);
            let class_name = parent.join(".");
            let name = &last[0];
            if class_inheritance.contains_key(&class_name)
                && !contains_trait(class_traits, class_inheritance, &class_name, name)
                && !result_instance
                    .get(&class_name)
                    .is_some_and(|traits| traits.iter().any(|(n, _)| n == name))
                && !result_static
                    .get(&class_name)
                    .is_some_and(|traits| traits.iter().any(|(n, _)| n == name))
            {
                result_static.entry(class_name.clone()).or_default().push((
                    name.clone(),
                    Rc::new(Variable::new(true, name, "", &class_name)) as Rc<dyn Trait>,
                ));
            }
        }
    };
    walk_exprs(tree, &mut visit);
}
