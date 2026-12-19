//! Real-tree mutation helpers (member keys, renames, drops, initializers).
//!
//! Synthetic (`NodeFactory`-generated in the reference) members carry
//! position 0: their declaration/binding spans get line 0 here so the
//! ABC emitter's `setPosition` ignores them (`pos > 0` gate) and
//! `DebugLocal` extras take the carried line instead of wrapper-parse
//! lines.

use super::RewriteError;
use crate::ast::MethodDef;
use asc_frontend::ast as A;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum MemberKey {
    Var(String),
    Getter(String),
    Setter(String),
    Method(String),
    Ctor,
}

pub(crate) fn member_key_for_method(m: &MethodDef) -> (MemberKey, String) {
    if m.name == "ctor" {
        return (MemberKey::Ctor, m.decl.clone());
    }
    if let Some(name) = m.name.strip_prefix("get ") {
        return (MemberKey::Getter(name.to_string()), m.decl.clone());
    }
    if let Some(name) = m.name.strip_prefix("set ") {
        return (MemberKey::Setter(name.to_string()), m.decl.clone());
    }
    (MemberKey::Method(m.name.clone()), m.decl.clone())
}

pub(crate) fn member_key_of(stmt: &A::Stmt, class_name: &str) -> Option<MemberKey> {
    match &stmt.kind {
        A::StmtKind::Var(var) => var
            .bindings
            .first()
            .map(|b| MemberKey::Var(b.name.to_string())),
        A::StmtKind::Function(func) => {
            let name = func.name?;
            if func.is_getter {
                Some(MemberKey::Getter(name.to_string()))
            } else if func.is_setter {
                Some(MemberKey::Setter(name.to_string()))
            } else if name == *class_name {
                Some(MemberKey::Ctor)
            } else {
                Some(MemberKey::Method(name.to_string()))
            }
        }
        _ => None,
    }
}

pub(crate) fn has_member(class: &A::ClassDef, key: &MemberKey) -> bool {
    class
        .members
        .iter()
        .any(|m| member_key_of(m, &class.name).as_ref() == Some(key))
}

/// Rename a var binding (Bindable/Managed backing vars). Visibility
/// follows Java `makeAttrListPrivate` via [`hide_attrs`] (public →
/// private; protected/internal survive) and `static` is kept.
/// Idempotent: when `from` is gone but `to` exists the rename already
/// happened.
pub(crate) fn rename_binding(
    class: &mut A::ClassDef,
    from: &str,
    to: &str,
) -> Result<(), RewriteError> {
    if from == to {
        return Ok(());
    }
    let mut found = false;
    let mut renamed = false;
    for member in &mut class.members {
        let A::StmtKind::Var(var) = &mut member.kind else {
            continue;
        };
        let mut member_found = false;
        for binding in &mut var.bindings {
            if binding.name == *from {
                binding.name = flex_ids::Symbol::intern(to);
                member_found = true;
                found = true;
            } else if binding.name == *to {
                renamed = true;
            }
        }
        if member_found {
            hide_attrs(&mut var.attrs);
            // The pass-consumed markers stay off the backing field
            // (the mini wraps retain neither `Bindable` nor `Managed`
            // there); the accessor surface carries the synthesized
            // form instead.
            var.metadata
                .retain(|m| m.id != "Bindable" && m.id != "Managed");
        }
    }
    if !found {
        if renamed {
            return Ok(());
        }
        return Err(RewriteError(format!(
            "binding {from} not found for rename to {to}"
        )));
    }
    Ok(())
}

/// Move a wrapped var's remaining metadata onto its generated
/// getter (Java `GenerativeSecondPassEvaluator.patchMetaData` on
/// the generated getter only, after `removeOriginalMetaData` took
/// the pass marker off the backing var): e.g. `[Inspectable]` lands
/// on the getter beside the synthesized `[Bindable]`, not on the
/// backing slot. Idempotent: the drained var keeps nothing.
pub(crate) fn move_var_metadata_to_getter(
    class: &mut A::ClassDef,
    backing_name: &str,
    getter_name: &str,
) -> Result<(), RewriteError> {
    let mut moved: Vec<A::MetaData> = Vec::new();
    for member in &mut class.members {
        let A::StmtKind::Var(var) = &mut member.kind else {
            continue;
        };
        if var.bindings.iter().any(|b| b.name == backing_name) {
            moved = std::mem::take(&mut var.metadata);
            break;
        }
    }
    if moved.is_empty() {
        return Ok(());
    }
    for member in &mut class.members {
        let A::StmtKind::Function(func) = &mut member.kind else {
            continue;
        };
        if func.is_getter && func.name.as_deref() == Some(getter_name) {
            func.metadata.extend(moved);
            return Ok(());
        }
    }
    Err(RewriteError(format!(
        "getter {getter_name} not found for metadata move"
    )))
}

/// Java `makeAttrListPrivate`: `override` is removed (together
/// with the visibility word sharing its attribute list node —
/// renamed override accessors keep the default namespace in ABC),
/// otherwise `public` becomes `private` in place; protected and
/// internal survive untouched.
pub(super) fn hide_attrs(attrs: &mut Vec<String>) {
    if attrs.iter().any(|a| a == "override") {
        attrs.retain(|a| {
            a != "override"
                && a != "public"
                && a != "protected"
                && a != "internal"
                && a != "private"
        });
    } else {
        for attr in attrs.iter_mut() {
            if attr == "public" {
                *attr = "private".to_string();
            }
        }
    }
}

/// Rename a user getter/setter to its backing name (Java
/// `hideFunction`: mangled name via [`hide_attrs`]), keeping its
/// body — generated accessors invoke it through the backing name.
/// Only the first matching function renames: the generated
/// replacement (inserted first, sharing the name) must survive.
pub(crate) fn rename_getter(
    class: &mut A::ClassDef,
    from: &str,
    to: &str,
) -> Result<(), RewriteError> {
    rename_function(class, true, from, to)
}

pub(crate) fn rename_setter(
    class: &mut A::ClassDef,
    from: &str,
    to: &str,
) -> Result<(), RewriteError> {
    rename_function(class, false, from, to)
}

fn rename_function(
    class: &mut A::ClassDef,
    is_getter: bool,
    from: &str,
    to: &str,
) -> Result<(), RewriteError> {
    if from == to {
        return Ok(());
    }
    let matches_kind = |func: &A::FunctionDef| {
        if is_getter {
            func.is_getter
        } else {
            func.is_setter
        }
    };
    // Already renamed when a same-kind function carries `to` and no
    // earlier same-kind function still carries `from` ahead of it.
    let mut seen_from = false;
    for member in &class.members {
        let A::StmtKind::Function(func) = &member.kind else {
            continue;
        };
        if !matches_kind(func) {
            continue;
        }
        if func.name.as_deref() == Some(from) {
            seen_from = true;
        } else if func.name.as_deref() == Some(to) && !seen_from {
            return Ok(());
        }
    }
    for member in &mut class.members {
        let A::StmtKind::Function(func) = &mut member.kind else {
            continue;
        };
        if matches_kind(func) && func.name.as_deref() == Some(from) {
            func.name = Some(flex_ids::Symbol::intern(to));
            hide_attrs(&mut func.attrs);
            return Ok(());
        }
    }
    let kind = if is_getter { "getter" } else { "setter" };
    Err(RewriteError(format!(
        "{kind} {from} not found for rename to {to}"
    )))
}

/// Strip `[Bindable]` metadata from one member kind (`Var`/getter/
/// setter named `name`). Mirrors `removeOriginalMetaData` plus the
/// emitter-side fate of user-written Bindable annotations: only the
/// synthesized `event="propertyChange"` on generated accessors
/// reaches ABC.
pub(crate) fn strip_bindable(class: &mut A::ClassDef, kind: &MemberKey, name: &str) {
    for member in &mut class.members {
        match (kind, &mut member.kind) {
            (MemberKey::Var(_), A::StmtKind::Var(var))
                if var.bindings.iter().any(|b| b.name == name) =>
            {
                var.metadata.retain(|m| m.id != "Bindable");
            }
            (MemberKey::Getter(_), A::StmtKind::Function(func))
                if func.is_getter && func.name.as_deref() == Some(name) =>
            {
                func.metadata.retain(|m| m.id != "Bindable");
            }
            (MemberKey::Setter(_), A::StmtKind::Function(func))
                if func.is_setter && func.name.as_deref() == Some(name) =>
            {
                func.metadata.retain(|m| m.id != "Bindable");
            }
            _ => {}
        }
    }
}

/// Set a var binding initializer from mini text (`App_icon`,
/// `"Lib_theme"`), parsed so only valid expressions land in the tree.
pub(crate) fn set_initializer(
    class: &mut A::ClassDef,
    name: &str,
    init_src: &str,
) -> Result<(), RewriteError> {
    let wrapper = format!("package __Rewrite {{ class __C {{ var __t:* = {init_src}; }} }}");
    let parsed = asc_frontend::parser::parse(&wrapper)
        .map_err(|e| RewriteError(format!("bad initializer {init_src}: {e}")))?;
    let init = parsed
        .packages
        .first()
        .and_then(|pkg| pkg.items.first())
        .and_then(|item| match item {
            A::PackageItem::Stmt(stmt) => match &stmt.as_ref().kind {
                A::StmtKind::Class(class) => class.members.first(),
                _ => None,
            },
            A::PackageItem::Import(_) => None,
        })
        .and_then(|member| match &member.kind {
            A::StmtKind::Var(var) => var.bindings.first().and_then(|b| b.init.clone()),
            _ => None,
        })
        .ok_or_else(|| RewriteError(format!("cannot extract initializer {init_src}")))?;
    for member in &mut class.members {
        let A::StmtKind::Var(var) = &mut member.kind else {
            continue;
        };
        for binding in &mut var.bindings {
            if binding.name == *name {
                binding.init = Some(init.clone());
                return Ok(());
            }
        }
    }
    Err(RewriteError(format!(
        "binding {name} not found for initializer"
    )))
}

/// Zero the line of synthetic member declaration/binding spans
/// (reference `NodeFactory` nodes sit at position 0). Bodies and
/// nested expressions zero recursively (`zero_lines`): the ABC
/// emitter consults statement and per-expression spans, so a
/// declaration-root-only zeroing still flushes a lone `DebugFile`
/// for e.g. the synthesized `skinParts` getter.
pub(crate) fn zero_synthetic_lines(members: &mut [A::Stmt]) {
    for m in members {
        super::zero_lines::zero_stmt(m);
    }
}
