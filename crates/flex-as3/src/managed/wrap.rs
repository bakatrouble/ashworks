//! Managed tree-rewrite helpers (mode lookup + dispatcher install + wrap).

use super::{ManagedAccessor, ManagedInfo, ManagedMode};
use crate::ast::{ClassDef, GetterDef, Member, Metadata, SetterDef, VarDef};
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

pub(crate) fn has_managed_meta(metas: &[Metadata]) -> bool {
    metas.iter().any(|m| m.id == "Managed")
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

/// Java `canManage`: public, not static, not const.
fn can_manage_var(v: &VarDef) -> bool {
    v.is_public() && !v.is_static && !v.is_const
}

fn can_manage_getter(g: &GetterDef) -> bool {
    g.is_public() && !g.is_static
}

fn can_manage_setter(s: &SetterDef) -> bool {
    s.is_public() && !s.is_static
}

fn error_outside(diags: &mut Vec<Diag>, class_name: &str, name: &str) {
    diags.push(Diag::error(format!(
        "{class_name}::{name}: [Managed] outside a [Managed] class"
    )));
}

/// Ensure an accessor exists for `name` (registration is by first
/// arm seen, like Java `addAccessorVariable`/`addAccessorFunction`).
#[allow(
    clippy::too_many_arguments,
    reason = "registration carries the member identity plus both pair-arm bits"
)]
fn ensure_accessor(
    info: &mut ManagedInfo,
    lazy: Option<&HashMap<String, Vec<String>>>,
    name: &str,
    ty: &str,
    is_getter_setter: bool,
    definition_is_getter: bool,
) -> usize {
    if let Some(idx) = info.accessors.iter().position(|a| a.name == name) {
        return idx;
    }
    let transient = match (&info.destination, lazy) {
        (Some(dest), Some(table)) => table.get(dest).is_some_and(|v| v.iter().any(|p| p == name)),
        _ => false,
    };
    info.accessors.push(ManagedAccessor {
        name: name.to_string(),
        ty: ty.to_string(),
        is_getter_setter,
        mode: ManagedMode::Hier,
        mode_explicit: false,
        is_transient: transient,
        backing_name: crate::binding::BindableInfo::backing(name),
        definition_is_getter,
    });
    info.accessors.len() - 1
}

/// Registration phase (Java class traversal): manageable vars and
/// getter/setter pairs join the plan; bad `uid` types error.
pub(crate) fn register_member(
    map: &mut HashMap<String, ManagedInfo>,
    diags: &mut Vec<Diag>,
    class: &ClassDef,
    lazy: Option<&HashMap<String, Vec<String>>>,
    member: &Member,
) {
    let Some(info) = map.get_mut(&class.name) else {
        return;
    };
    match member {
        Member::Var(v) => {
            if !can_manage_var(v) {
                return;
            }
            if v.name == "uid" && v.ty != "String" {
                diags.push(Diag::error(format!(
                    "{}::uid: [Managed] uid must be String",
                    class.name
                )));
                return;
            }
            ensure_accessor(info, lazy, &v.name, &v.ty, false, false);
        }
        Member::Getter(g) => {
            if !can_manage_getter(g) || !has_accessor_pair(class, &g.name) {
                return;
            }
            if g.name == "uid" && g.ty != "String" {
                diags.push(Diag::error(format!(
                    "{}::uid: [Managed] uid must be String",
                    class.name
                )));
                return;
            }
            let gpos = class
                .members
                .iter()
                .position(|m| matches!(m, Member::Getter(x) if x.name == g.name))
                .unwrap_or(0);
            let spos = class
                .members
                .iter()
                .position(|m| matches!(m, Member::Setter(s) if s.name == g.name))
                .unwrap_or(usize::MAX);
            ensure_accessor(info, lazy, &g.name, &g.ty, true, gpos < spos);
        }
        Member::Setter(s) => {
            // Registration rides the getter arm; a uid setter's
            // parameter type is still validated here.
            if can_manage_setter(s) && s.name == "uid" && s.ty != "String" {
                diags.push(Diag::error(format!(
                    "{}::uid: [Managed] uid must be String",
                    class.name
                )));
            }
        }
        Member::Method(_) => {}
    }
}

/// Mode phase (Java metadata loop): `[Managed]` on a member that is
/// not a registered managed property errors; otherwise the mode is
/// validated and recorded (conflicts across a pair error).
pub(crate) fn scan_mode_member(
    map: &mut HashMap<String, ManagedInfo>,
    diags: &mut Vec<Diag>,
    class: &ClassDef,
    member: &Member,
) {
    let metas: &[Metadata] = match member {
        Member::Var(v) => &v.metadata,
        Member::Getter(g) => &g.metadata,
        Member::Setter(s) => &s.metadata,
        // Mini methods carry no metadata (lowering drops it), so a
        // stray `[Managed]` on a method is invisible here.
        Member::Method(_) => return,
    };
    if !has_managed_meta(metas) {
        return;
    }
    let (name, manageable, uid_bad): (&str, bool, bool) = match member {
        Member::Var(v) => (
            &v.name,
            can_manage_var(v),
            v.name == "uid" && v.ty != "String",
        ),
        Member::Getter(g) => (
            &g.name,
            can_manage_getter(g),
            g.name == "uid" && g.ty != "String",
        ),
        Member::Setter(s) => (
            &s.name,
            can_manage_setter(s),
            s.name == "uid" && s.ty != "String",
        ),
        Member::Method(_) => return,
    };
    let Some(info) = map.get_mut(&class.name) else {
        error_outside(diags, &class.name, name);
        return;
    };
    if !manageable || uid_bad {
        error_outside(diags, &class.name, name);
        return;
    }
    let mode = match mode_of(metas) {
        Ok(Some(m)) => m,
        Ok(None) => return,
        Err(bad) => {
            diags.push(Diag::error(format!(
                "{}::{name}: invalid [Managed] mode `{bad}`",
                class.name
            )));
            return;
        }
    };
    if let Some(acc) = info.accessors.iter_mut().find(|a| a.name == name) {
        if acc.mode_explicit && acc.mode != mode {
            diags.push(Diag::error(format!(
                "{}::{name}: conflicting [Managed] modes",
                class.name
            )));
        } else {
            acc.mode = mode;
            acc.mode_explicit = true;
        }
    }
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
            needs_imanaged: false,
            needs_event_dispatcher: false,
        },
    );
}
