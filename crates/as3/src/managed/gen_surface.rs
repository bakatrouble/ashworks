//! Managed generated-surface builders (dispatcher delegation,
//! original renames, wrapper/IManaged-section insertion onto the
//! mini tree). Split from `wrap.rs` (registration/mode scans).

use super::ManagedAccessor;
use crate::ast::{ClassDef, Member, MethodDef, VarDef, Visibility};

fn body_of(decl: &str) -> String {
    match (decl.find('{'), decl.rfind('}')) {
        (Some(a), Some(b)) if b > a => decl[a + 1..b].trim().to_string(),
        _ => String::new(),
    }
}

pub(crate) fn ensure_managed_dispatcher(class: &mut ClassDef) {
    if !class
        .members
        .iter()
        .any(|m| matches!(m, Member::Var(v) if v.name == "_eventDispatcher"))
    {
        class.members.push(Member::Var(VarDef {
            name: "_eventDispatcher".into(),
            ty: "flash.events.EventDispatcher".into(),
            is_static: false,
            vis: Visibility::Private,
            is_const: false,
            metadata: vec![],
            initializer: None,
            decl: crate::codegen::managed_dispatcher_var(),
        }));
    }
    for name in [
        "addEventListener",
        "dispatchEvent",
        "hasEventListener",
        "removeEventListener",
        "willTrigger",
    ] {
        if !class
            .members
            .iter()
            .any(|m| matches!(m, Member::Method(d) if d.name == name))
        {
            let body = match name {
                "addEventListener" => {
                    "_eventDispatcher.addEventListener(type, listener, useCapture, priority, useWeakReference);"
                }
                "dispatchEvent" => "return _eventDispatcher.dispatchEvent(event);",
                "hasEventListener" => "return _eventDispatcher.hasEventListener(type);",
                "removeEventListener" => {
                    "_eventDispatcher.removeEventListener(type, listener, useCapture);"
                }
                _ => "return _eventDispatcher.willTrigger(type);",
            };
            let full = crate::codegen::managed_dispatcher_methods()
                .into_iter()
                .find(|d| d.contains(&format!("function {name}(")))
                .unwrap_or_else(|| crate::codegen::simple_void_function(name, body));
            class.members.push(Member::Method(MethodDef {
                name: name.into(),
                body_summary: body.into(),
                is_static: false,
                generated: true,
                decl: full,
            }));
        }
    }
}

/// Rename the originals in place (Java `hideVariable`/`hideFunction`
/// for Managed hides *both* pair sides): var → mangled backing
/// slot; getter and setter → mangled backing accessors. `[Managed]`
/// is stripped from the definition node only (vars always; pairs
/// the first-registered side) — other markers (e.g. `[Bindable]`)
/// stay on the backing surface.
pub(crate) fn rename_managed_originals(class: &mut ClassDef, acc: &ManagedAccessor) {
    for member in &mut class.members {
        match member {
            Member::Var(v) if v.name == acc.name && !acc.is_getter_setter => {
                v.name.clone_from(&acc.backing_name);
                v.vis = v.vis.ensure_non_public();
                v.metadata.retain(|m| m.id != "Managed");
            }
            Member::Getter(g) if g.name == acc.name && acc.is_getter_setter => {
                g.name.clone_from(&acc.backing_name);
                g.vis = g.vis.ensure_non_public();
                if acc.definition_is_getter {
                    g.metadata.retain(|m| m.id != "Managed");
                }
            }
            Member::Setter(s) if s.name == acc.name && acc.is_getter_setter => {
                s.name.clone_from(&acc.backing_name);
                s.vis = s.vis.ensure_non_public();
                if !acc.definition_is_getter {
                    s.metadata.retain(|m| m.id != "Managed");
                }
            }
            _ => {}
        }
    }
}

/// Wrap one non-uid accessor: rename originals, then append the
/// generated get/set (`ManagedProperty.vm` wrapper shapes).
pub(crate) fn wrap_managed(class: &mut ClassDef, acc: &ManagedAccessor) {
    rename_managed_originals(class, acc);
    let getter = crate::codegen::managed_getter(
        &acc.name,
        &acc.ty,
        &acc.backing_name,
        acc.mode,
        acc.is_transient,
    );
    let body = body_of(&getter);
    class.members.push(Member::Method(MethodDef {
        name: format!("get {}", acc.name),
        body_summary: body,
        is_static: false,
        generated: true,
        decl: getter,
    }));
    let setter = crate::codegen::managed_setter(&acc.name, &acc.ty, &acc.backing_name);
    let body = body_of(&setter);
    class.members.push(Member::Method(MethodDef {
        name: format!("set {}", acc.name),
        body_summary: body,
        is_static: false,
        generated: true,
        decl: setter,
    }));
}

/// IManaged implementation section (`ManagedProperty.vm`): backing
/// var only when no uid accessor exists (its getter then also
/// carries the template `[Transient]`), the uid pair, and the two
/// `mx_internal` vars.
pub(crate) fn add_imanaged_section(class: &mut ClassDef, uid_acc: Option<&ManagedAccessor>) {
    let (backing, need_var) = match uid_acc {
        Some(a) => (a.backing_name.clone(), false),
        None => (crate::binding::BindableInfo::backing("uid"), true),
    };
    if need_var {
        class.members.push(Member::Var(VarDef {
            name: backing.clone(),
            ty: "String".into(),
            is_static: false,
            vis: Visibility::Private,
            is_const: false,
            metadata: vec![],
            initializer: None,
            decl: crate::codegen::managed_backing_var(&backing),
        }));
    }
    let get_decl = crate::codegen::managed_uid_getter(&backing, "public", need_var);
    let get_body = body_of(&get_decl);
    class.members.push(Member::Method(MethodDef {
        name: "get uid".into(),
        body_summary: get_body,
        is_static: false,
        generated: true,
        decl: get_decl,
    }));
    let set_decl = crate::codegen::managed_uid_setter(&backing, "public");
    let set_body = body_of(&set_decl);
    class.members.push(Member::Method(MethodDef {
        name: "set uid".into(),
        body_summary: set_body,
        is_static: false,
        generated: true,
        decl: set_decl,
    }));
    let internal_vars = crate::codegen::managed_internal_vars();
    for (name, ty) in [("referencedIds", "Object"), ("destination", "String")] {
        let decl = internal_vars
            .iter()
            .find(|d| d.contains(&format!("var {name}:")))
            .cloned()
            .unwrap_or_default();
        class.members.push(Member::Var(VarDef {
            name: name.into(),
            ty: ty.into(),
            is_static: false,
            vis: Visibility::Internal,
            is_const: false,
            metadata: vec![],
            initializer: None,
            decl,
        }));
    }
}
