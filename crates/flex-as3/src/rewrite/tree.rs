//! Real-tree mutation helpers (member keys, renames, drops, initializers).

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
    match stmt {
        A::Stmt::Var(var) => var.bindings.first().map(|b| MemberKey::Var(b.name.clone())),
        A::Stmt::Function(func) => {
            let name = func.name.clone()?;
            if func.is_getter {
                Some(MemberKey::Getter(name))
            } else if func.is_setter {
                Some(MemberKey::Setter(name))
            } else if name == *class_name {
                Some(MemberKey::Ctor)
            } else {
                Some(MemberKey::Method(name))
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

/// Rename a var binding (Bindable/Managed backing vars). The renamed
/// binding is forced `private` and keeps `static`, mirroring the mini
/// rewrite (`is_public = false`). Idempotent: when `from` is gone but
/// `to` exists the rename already happened.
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
        let A::Stmt::Var(var) = member else {
            continue;
        };
        let mut member_found = false;
        for binding in &mut var.bindings {
            if binding.name == *from {
                binding.name = to.to_string();
                member_found = true;
                found = true;
            } else if binding.name == *to {
                renamed = true;
            }
        }
        if member_found {
            var.attrs
                .retain(|a| a != "public" && a != "protected" && a != "internal");
            if !var.attrs.iter().any(|a| a == "private") {
                var.attrs.push("private".to_string());
            }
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

/// Rename the user setter to its backing name (Java `hideFunction`:
/// mangled name, non-public), keeping its body — the generated
/// setter's assignment invokes it. Only the first setter with
/// `from` renames: the generated replacement (inserted first)
/// shares the name and must survive untouched.
pub(crate) fn rename_setter(
    class: &mut A::ClassDef,
    from: &str,
    to: &str,
) -> Result<(), RewriteError> {
    if from == to {
        return Ok(());
    }
    let mut renamed = false;
    for member in &mut class.members {
        let A::Stmt::Function(func) = member else {
            continue;
        };
        if !(func.is_setter && func.name.as_deref() == Some(to)) {
            continue;
        }
        // `to` already present as the only setter: already renamed.
        renamed = true;
        break;
    }
    if renamed {
        return Ok(());
    }
    for member in &mut class.members {
        let A::Stmt::Function(func) = member else {
            continue;
        };
        if func.is_setter && func.name.as_deref() == Some(from) {
            func.name = Some(to.to_string());
            func.attrs.retain(|a| {
                a != "public" && a != "protected" && a != "internal" && a != "override"
            });
            if !func.attrs.iter().any(|a| a == "private") {
                func.attrs.push("private".to_string());
            }
            return Ok(());
        }
    }
    Err(RewriteError(format!(
        "setter {from} not found for rename to {to}"
    )))
}

/// Strip `[Bindable]` metadata from one member kind (`Var`/getter/
/// setter named `name`). Mirrors `removeOriginalMetaData` plus the
/// emitter-side fate of user-written Bindable annotations: only the
/// synthesized `event="propertyChange"` on generated accessors
/// reaches ABC.
pub(crate) fn strip_bindable(class: &mut A::ClassDef, kind: &MemberKey, name: &str) {
    for member in &mut class.members {
        match (kind, member) {
            (MemberKey::Var(_), A::Stmt::Var(var))
                if var.bindings.iter().any(|b| b.name == name) =>
            {
                var.metadata.retain(|m| m.id != "Bindable");
            }
            (MemberKey::Getter(_), A::Stmt::Function(func))
                if func.is_getter && func.name.as_deref() == Some(name) =>
            {
                func.metadata.retain(|m| m.id != "Bindable");
            }
            (MemberKey::Setter(_), A::Stmt::Function(func))
                if func.is_setter && func.name.as_deref() == Some(name) =>
            {
                func.metadata.retain(|m| m.id != "Bindable");
            }
            _ => {}
        }
    }
}

/// Drop a user setter (getter/setter pairs are re-emitted wrapped).
pub(crate) fn drop_setter(class: &mut A::ClassDef, name: &str) {
    class.members.retain(|m| match m {
        A::Stmt::Function(func) => !(func.is_setter && func.name.as_deref() == Some(name)),
        _ => true,
    });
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
            A::PackageItem::Stmt(stmt) => match stmt.as_ref() {
                A::Stmt::Class(class) => class.members.first(),
                _ => None,
            },
            A::PackageItem::Import(_) => None,
        })
        .and_then(|member| match member {
            A::Stmt::Var(var) => var.bindings.first().and_then(|b| b.init.clone()),
            _ => None,
        })
        .ok_or_else(|| RewriteError(format!("cannot extract initializer {init_src}")))?;
    for member in &mut class.members {
        let A::Stmt::Var(var) = member else {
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
