//! Managed tree-rewrite helpers (mode lookup + dispatcher install + wrap).

use super::{ManagedAccessor, ManagedInfo, ManagedMode};
use crate::ast::{ClassDef, Member, Metadata, MethodDef, VarDef};
use crate::passes::Diag;
use std::collections::HashMap;

pub(crate) fn mode_of(metas: &[Metadata]) -> Result<Option<ManagedMode>, String> {
    let Some(m) = metas.iter().find(|m| m.id == "Managed") else {
        return Ok(None);
    };
    match m.value("mode") {
        None => Ok(Some(ManagedMode::Hier)),
        Some(s) => ManagedMode::from_str(s)
            .map(Some)
            .ok_or_else(|| s.to_string()),
    }
}

pub(crate) fn has_accessor_pair(class: &ClassDef, name: &str) -> bool {
    let mut found = [false, false];
    for member in &class.members {
        match member {
            Member::Getter(g) if g.name == name => found[0] = true,
            Member::Setter(s) if s.name == name => found[1] = true,
            _ => {}
        }
    }
    found == [true, true]
}

pub(crate) fn ensure_managed_dispatcher(class: &mut ClassDef) {
    if !class
        .members
        .iter()
        .any(|m| matches!(m, Member::Var(v) if v.name == "_bindingEventDispatcher"))
    {
        class.members.push(Member::Var(VarDef {
            name: "_bindingEventDispatcher".into(),
            ty: "flash.events.EventDispatcher".into(),
            is_static: false,
            is_public: false,
            is_const: false,
            metadata: vec![],
            initializer: None,
            decl: crate::codegen::dispatcher_var(false),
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
                    "return _bindingEventDispatcher.addEventListener(type, listener, useCapture, priority, useWeakReference);"
                }
                "dispatchEvent" => "return _bindingEventDispatcher.dispatchEvent(event);",
                "hasEventListener" => "return _bindingEventDispatcher.hasEventListener(type);",
                "removeEventListener" => {
                    "return _bindingEventDispatcher.removeEventListener(type, listener, useCapture);"
                }
                _ => "return _bindingEventDispatcher.willTrigger(type);",
            };
            let full = crate::codegen::dispatcher_methods(false)
                .into_iter()
                .find(|d| d.contains(&format!("function {name}(")))
                .unwrap_or_else(|| format!("public function {name}():void {{ {body} }}"));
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

pub(crate) fn wrap_managed(class: &mut ClassDef, acc: &ManagedAccessor) {
    class.members = class
        .members
        .iter()
        .filter_map(|m| match m {
            Member::Var(v) if v.name == acc.name && !acc.is_getter_setter => {
                let mut v = v.clone();
                v.name.clone_from(&acc.backing_name);
                v.is_public = false;
                // The backing field is an implementation detail: member
                // markers stay on the accessor surface (also keeps
                // re-parses from double-wrapping).
                v.metadata
                    .retain(|meta| meta.id != "Managed" && meta.id != "Bindable");
                if acc.is_transient {
                    v.metadata.push(Metadata::plain("Transient"));
                }
                Some(Member::Var(v))
            }
            Member::Setter(s) if s.name == acc.name && acc.is_getter_setter => None,
            Member::Getter(g) if g.name == acc.name && acc.is_getter_setter => {
                Some(Member::Getter(g.clone()))
            }
            _ => Some(m.clone()),
        })
        .collect();

    // Mirrors the `ManagedProperty.vm` branch structure: `uid`
    // special-casing, association vs hierarchical change events,
    // transient (lazy-association) non-serialization.
    let bookkeeping = if acc.name == "uid" {
        format!(
            "mx.utils.UIDUtil.isUID(oldValue); mx.data.utils.Managed.setProperty_uid(this.{backing}, value);",
            backing = acc.backing_name
        )
    } else if acc.is_transient {
        format!(
            "mx.data.utils.Managed.setProperty(this, {:?}, value);",
            acc.name
        )
    } else if acc.mode == ManagedMode::Assoc {
        format!(
            "/* association */ mx.data.utils.Managed.setProperty(this, {:?}, value); this.dispatchEvent(mx.events.PropertyChangeEvent.createUpdateEvent(this, {:?}, oldValue, value));",
            acc.name, acc.name
        )
    } else {
        format!(
            "/* hierarchical */ mx.data.utils.Managed.setProperty(this, {:?}, value); this.dispatchEvent(mx.events.PropertyChangeEvent.createUpdateEvent(this, {:?}, oldValue, value));",
            acc.name, acc.name
        )
    };
    if !acc.is_getter_setter {
        let getter = crate::codegen::managed_getter(&acc.name, &acc.ty, &acc.backing_name);
        class.members.push(Member::Method(MethodDef {
            name: format!("get {}", acc.name),
            body_summary: format!(
                "return mx.data.utils.Managed.getProperty(this.{}, {:?});",
                acc.backing_name, acc.name
            ),
            is_static: false,
            generated: true,
            decl: getter,
        }));
    }
    let setter = crate::codegen::managed_setter(
        &acc.name,
        &acc.ty,
        &acc.backing_name,
        acc.mode,
        acc.is_transient,
    );
    class.members.push(Member::Method(MethodDef {
        name: format!("set {}", acc.name),
        body_summary: format!(
            "var oldValue:Object = this.{}; if (oldValue !== value) {{ this.{} = value; {} }}",
            acc.backing_name, acc.backing_name, bookkeeping
        ),
        is_static: false,
        generated: true,
        decl: setter,
    }));
}

pub(crate) fn register_class(
    map: &mut HashMap<String, ManagedInfo>,
    diags: &mut Vec<Diag>,
    class: &ClassDef,
    lazy: Option<&HashMap<String, Vec<String>>>,
) {
    let Some(meta) = class.metadata.iter().find(|m| m.id == "Managed") else {
        return;
    };
    let destination = meta.value("destination").map(str::to_string);
    if let Some(dest) = &destination
        && lazy.is_none()
    {
        diags.push(Diag::warn(format!(
            "{}: lazy associations of destination `{dest}` need --services",
            class.name
        )));
    }
    map.insert(
        class.name.clone(),
        ManagedInfo {
            class_name: class.name.clone(),
            accessors: vec![],
            destination,
        },
    );
}

/// Member shapes that can carry `[Managed]`: vars and accessor pairs.
/// Returns `None` for methods and for lone setters (registered via the
/// getter arm, like Bindable).
type MemberParts<'a> = (&'a [Metadata], &'a str, bool, bool, bool, bool, &'a str);

fn member_parts<'a>(class: &'a ClassDef, member: &'a Member) -> Option<MemberParts<'a>> {
    match member {
        Member::Var(v) => Some((
            &v.metadata,
            v.name.as_str(),
            v.is_public,
            v.is_static,
            v.is_const,
            false,
            v.ty.as_str(),
        )),
        Member::Getter(g) => Some((
            &g.metadata,
            g.name.as_str(),
            g.is_public,
            g.is_static,
            false,
            true,
            g.ty.as_str(),
        )),
        Member::Setter(s) => {
            // Registered via the getter arm, like Bindable.
            if class
                .members
                .iter()
                .any(|m| matches!(m, Member::Getter(g) if g.name == s.name))
            {
                return None;
            }
            Some((
                &s.metadata,
                s.name.as_str(),
                s.is_public,
                s.is_static,
                false,
                true,
                s.ty.as_str(),
            ))
        }
        Member::Method(_) => None,
    }
}

/// One member: stray `[Managed]` tags error outside managed classes,
/// otherwise the member joins the class plan after the manageability,
/// uid-type and mode checks.
pub(crate) fn scan_member(
    map: &mut HashMap<String, ManagedInfo>,
    diags: &mut Vec<Diag>,
    class: &ClassDef,
    lazy: Option<&HashMap<String, Vec<String>>>,
    member: &Member,
) {
    let Some((metas, name, public, is_static, is_const, is_getter_setter, ty)) =
        member_parts(class, member)
    else {
        return;
    };
    let has_managed = metas.iter().any(|m| m.id == "Managed");
    let Some(info) = map.get_mut(&class.name) else {
        if has_managed {
            diags.push(Diag::error(format!(
                "{}::{name}: [Managed] outside a [Managed] class",
                class.name
            )));
        }
        return;
    };
    if metas.iter().any(|m| m.id == "Bindable") {
        diags.push(Diag::warn(format!(
            "{}::{name}: [Bindable] inside [Managed] class ignored",
            class.name
        )));
    }
    // Only public instance members are manageable
    // (`canManage`: public, not static, not const).
    // Getter without setter (or lone setter): only pairs wrap.
    if !public || is_static || is_const {
        return;
    }
    if is_getter_setter && !has_accessor_pair(class, name) {
        return;
    }
    if name == "uid" && ty != "String" {
        diags.push(Diag::error(format!(
            "{}::uid: [Managed] uid must be String",
            class.name
        )));
        return;
    }
    let mode = match mode_of(metas) {
        Ok(m) => m.unwrap_or(ManagedMode::Hier),
        Err(bad) => {
            diags.push(Diag::error(format!(
                "{}::{name}: invalid [Managed] mode `{bad}`",
                class.name
            )));
            return;
        }
    };
    push_accessor(
        info,
        diags,
        &class.name,
        lazy,
        name,
        ty,
        is_getter_setter,
        mode,
    );
}

/// Record one accessor unless a conflicting mode was already recorded.
#[allow(
    clippy::too_many_arguments,
    reason = "member-scan plumbing threads the class plan, diags and member shape together"
)]
fn push_accessor(
    info: &mut ManagedInfo,
    diags: &mut Vec<Diag>,
    class_name: &str,
    lazy: Option<&HashMap<String, Vec<String>>>,
    name: &str,
    ty: &str,
    is_getter_setter: bool,
    mode: ManagedMode,
) {
    if let Some(existing) = info.accessors.iter().find(|a| a.name == name) {
        if existing.mode != mode {
            diags.push(Diag::error(format!(
                "{class_name}::{name}: conflicting [Managed] modes"
            )));
        }
        return;
    }
    // Setter-only entries merge into the getter entry; the pair
    // check above means we only see one arm per name here.
    if info.accessors.iter().any(|a| a.name == name) {
        return;
    }
    let transient = match (&info.destination, lazy) {
        (Some(dest), Some(table)) => table.get(dest).is_some_and(|v| v.iter().any(|p| p == name)),
        _ => false,
    };
    info.accessors.push(ManagedAccessor {
        name: name.to_string(),
        ty: ty.to_string(),
        is_getter_setter,
        mode,
        is_transient: transient,
        backing_name: format!("_{name}"),
    });
}
