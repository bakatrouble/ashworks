//! Managed rewrite application (mini plan → real tree).

use super::tree::{self, MemberKey};
use super::{
    MANAGED_IMPORTS, RewriteError, ensure_package_imports, find_class_mut, parse_member_decls,
};
use ash_asc_parser::ast as A;

/// Managed wraps onto the real tree (template path): class-level
/// `[Managed]` metadata stays on the class trait; backing vars
/// rename stripping only `[Managed]`; pair getter *and* setter
/// rename to the backing (both generated replacements invoke
/// them); original metadata patches onto the generated accessors
/// before the definition node's `[Managed]` is stripped. The
/// IManaged interface lands on the class only when the template
/// section generates it; the already-IManaged override-uid simple
/// pair is inserted here (the mini pass cannot see `override`).
pub(super) fn apply_managed(
    program: &mut A::Program,
    managed: Option<&crate::managed::ManagedExtension>,
) -> Result<(), RewriteError> {
    let Some(managed) = managed else {
        return Ok(());
    };
    for (class_name, info) in &managed.plan {
        ensure_package_imports(program, class_name, &MANAGED_IMPORTS);
        let target = find_class_mut(program, class_name).ok_or_else(|| {
            RewriteError(format!("class {class_name} not found for Managed rewrite"))
        })?;
        if info.needs_imanaged
            && !target
                .interfaces
                .iter()
                .any(|i| i.qualified() == "mx.data.IManaged")
        {
            let span = target.span;
            target
                .interfaces
                .push(A::TypeRef::simple("mx.data.IManaged", span));
        }
        let uid_acc = info.accessors.iter().find(|a| a.name == "uid");
        let uid_override = uid_acc.is_some_and(|a| a.is_getter_setter)
            && (func_has_override(target, true, "uid") || func_has_override(target, false, "uid"));
        let uid_attrs = target
            .members
            .iter()
            .find_map(|m| match &m.kind {
                A::StmtKind::Function(f) if f.is_getter && f.name.as_deref() == Some("uid") => {
                    Some(f.attrs.to_string())
                }
                _ => None,
            })
            .unwrap_or_else(|| "override public".to_string());
        // patchMetaData first (snapshots of original metadata).
        for acc in &info.accessors {
            let generated_uid = acc.name == "uid" && !info.needs_imanaged;
            if generated_uid {
                continue; // override pair (or nothing) handled below
            }
            if acc.is_getter_setter {
                copy_metadata(
                    target,
                    &tree::MemberKey::Getter(acc.name.clone()),
                    &tree::MemberKey::Getter(acc.name.clone()),
                );
                copy_metadata(
                    target,
                    &tree::MemberKey::Setter(acc.name.clone()),
                    &tree::MemberKey::Setter(acc.name.clone()),
                );
            } else {
                copy_metadata(
                    target,
                    &tree::MemberKey::Var(acc.name.clone()),
                    &tree::MemberKey::Getter(acc.name.clone()),
                );
            }
        }
        for acc in &info.accessors {
            if acc.is_getter_setter {
                tree::rename_getter(target, &acc.name, &acc.backing_name)?;
                tree::rename_setter(target, &acc.name, &acc.backing_name)?;
                if acc.definition_is_getter {
                    strip_metadata_id(
                        target,
                        &tree::MemberKey::Getter(acc.backing_name.clone()),
                        &acc.backing_name,
                        "Managed",
                    );
                } else {
                    strip_metadata_id(
                        target,
                        &tree::MemberKey::Setter(acc.backing_name.clone()),
                        &acc.backing_name,
                        "Managed",
                    );
                }
            } else {
                rename_binding_managed(target, &acc.name, &acc.backing_name)?;
            }
        }
        if !info.needs_imanaged && uid_override {
            let Some(uid) = uid_acc else { continue };
            insert_uid_override_pair(target, uid, &uid_attrs)?;
        }
    }
    Ok(())
}

/// Already-IManaged uid pair: insert the simple override pair over
/// the renamed originals and patch their metadata across.
fn insert_uid_override_pair(
    target: &mut A::ClassDef,
    uid: &crate::managed::ManagedAccessor,
    uid_attrs: &str,
) -> Result<(), RewriteError> {
    let decls = vec![
        crate::codegen::managed_uid_override_getter(&uid.backing_name, uid_attrs),
        crate::codegen::managed_uid_override_setter(&uid.backing_name, uid_attrs),
    ];
    for stmt in parse_member_decls(&decls)? {
        target.members.push(stmt);
    }
    copy_metadata(
        target,
        &tree::MemberKey::Getter(uid.backing_name.clone()),
        &tree::MemberKey::Getter("uid".to_string()),
    );
    copy_metadata(
        target,
        &tree::MemberKey::Setter(uid.backing_name.clone()),
        &tree::MemberKey::Setter("uid".to_string()),
    );
    Ok(())
}

/// Managed backing-var rename: like [`rename_binding`] but only
/// `[Managed]` is stripped (Java `removeOriginalMetaData` for
/// Managed removes just that marker — a user `[Bindable]` on the
/// var survives on the backing slot) and visibility follows
/// [`hide_attrs`].
pub(crate) fn rename_binding_managed(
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
        for binding in &var.bindings {
            if binding.name == *from {
                found = true;
            } else if binding.name == *to {
                renamed = true;
            }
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
    for member in &mut class.members {
        let A::StmtKind::Var(var) = &mut member.kind else {
            continue;
        };
        if !var.bindings.iter().any(|b| b.name == from) {
            continue;
        }
        for binding in &mut var.bindings {
            if binding.name == from {
                binding.name = ash_ids::Symbol::intern(to);
            }
        }
        tree::hide_attrs(&mut var.attrs);
        var.metadata.retain(|m| m.id != "Managed");
        return Ok(());
    }
    Ok(())
}

/// Whether the first getter/setter named `name` carries `override`
/// (Managed uid-override detection on the real tree).
#[must_use]
pub(crate) fn func_has_override(class: &A::ClassDef, is_getter: bool, name: &str) -> bool {
    class.members.iter().any(|m| match &m.kind {
        A::StmtKind::Function(f) => {
            (if is_getter { f.is_getter } else { f.is_setter })
                && f.name.as_deref() == Some(name)
                && f.attrs.has_modifier(A::Modifiers::OVERRIDE)
        }
        _ => false,
    })
}

/// Metadata snapshot of the first member matching `key`.
fn member_metadata(class: &A::ClassDef, key: &MemberKey) -> Vec<A::MetaData> {
    for member in &class.members {
        match (key, &member.kind) {
            (MemberKey::Var(n), A::StmtKind::Var(var))
                if var.bindings.iter().any(|b| b.name == *n) =>
            {
                return var.metadata.clone();
            }
            (MemberKey::Getter(n), A::StmtKind::Function(f))
                if f.is_getter && f.name.as_deref() == Some(n.as_str()) =>
            {
                return f.metadata.clone();
            }
            (MemberKey::Setter(n), A::StmtKind::Function(f))
                if f.is_setter && f.name.as_deref() == Some(n.as_str()) =>
            {
                return f.metadata.clone();
            }
            _ => {}
        }
    }
    Vec::new()
}

/// Java `patchMetaData`: copy the source member's metadata onto the
/// generated member (the last member matching `to` — generated
/// declarations append after originals), skipping empty
/// `[Bindable]` (the template's synthesized form already carries
/// the event) and entries the target already has.
pub(crate) fn copy_metadata(class: &mut A::ClassDef, from: &MemberKey, to: &MemberKey) {
    let snapshot: Vec<A::MetaData> = member_metadata(class, from)
        .into_iter()
        .filter(|m| !(m.id == "Bindable" && m.items.is_empty()))
        .collect();
    if snapshot.is_empty() {
        return;
    }
    let target_idx = class
        .members
        .iter()
        .rposition(|m| tree::member_key_of(m, &class.name).as_ref() == Some(to));
    let Some(idx) = target_idx else {
        return;
    };
    let append = |metas: &mut Vec<A::MetaData>| {
        for meta in snapshot {
            if !metas
                .iter()
                .any(|m| m.id == meta.id && m.items == meta.items)
            {
                metas.push(meta);
            }
        }
    };
    match &mut class.members[idx].kind {
        A::StmtKind::Var(var) => append(&mut var.metadata),
        A::StmtKind::Function(func) => append(&mut func.metadata),
        _ => {}
    }
}

/// Strip one metadata id from the first member of `kind` named
/// `name` (generalizes [`strip_bindable`] for `[Managed]`).
pub(crate) fn strip_metadata_id(class: &mut A::ClassDef, kind: &MemberKey, name: &str, id: &str) {
    for member in &mut class.members {
        match (kind, &mut member.kind) {
            (MemberKey::Var(_), A::StmtKind::Var(var))
                if var.bindings.iter().any(|b| b.name == name) =>
            {
                var.metadata.retain(|m| m.id != id);
                return;
            }
            (MemberKey::Getter(_), A::StmtKind::Function(func))
                if func.is_getter && func.name.as_deref() == Some(name) =>
            {
                func.metadata.retain(|m| m.id != id);
                return;
            }
            (MemberKey::Setter(_), A::StmtKind::Function(func))
                if func.is_setter && func.name.as_deref() == Some(name) =>
            {
                func.metadata.retain(|m| m.id != id);
                return;
            }
            _ => {}
        }
    }
}
