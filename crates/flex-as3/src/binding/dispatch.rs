//! Bindable tree-rewrite helpers (dispatcher install + accessor wrap).

use super::{Accessor, BindableInfo};
use crate::ast::{ClassDef, GetterDef, Member, Metadata, MethodDef, Program, Visibility};
use crate::passes::{ClassInfo, Diag};
use std::collections::HashMap;

pub(crate) fn bindable_meta(metas: &[Metadata]) -> Option<&Metadata> {
    metas.iter().find(|m| m.id == "Bindable")
}

/// Register one getter/setter pair (either arm drives; deduped by name).
#[allow(
    clippy::too_many_arguments,
    reason = "pair registration needs both member positions plus the class-level flag"
)]
pub(crate) fn collect_pair_at(
    info: &mut BindableInfo,
    class: &ClassDef,
    class_level: bool,
    g: &GetterDef,
    gpos: usize,
    spos: usize,
) {
    if info.accessors.iter().any(|a| a.name == g.name) {
        return;
    }
    let Some(setter) = class.members.iter().find_map(|m| match m {
        Member::Setter(s) if s.name == g.name => Some(s),
        _ => None,
    }) else {
        return;
    };
    let gmeta = bindable_meta(&g.metadata);
    let smeta = bindable_meta(&setter.metadata);
    let user_managed = [gmeta, smeta]
        .iter()
        .any(|m| m.is_some_and(|x| x.event_name().is_some()));
    let selected = class_level || gmeta.is_some() || smeta.is_some();
    if !selected && !user_managed {
        return;
    }
    // Java `definitionNode`: node that first created the accessor
    // info — class-level sweep hits the earlier function, prop-level
    // hits the annotated one (earlier source position if both).
    let definition_is_getter = if class_level || (gmeta.is_some() && smeta.is_some()) {
        gpos < spos
    } else {
        gmeta.is_some()
    };
    if g.is_static && !user_managed {
        info.requires_static_dispatcher = true;
    }
    info.accessors.push(Accessor {
        name: g.name.clone(),
        ty: g.ty.clone(),
        is_static: g.is_static,
        vis: if definition_is_getter {
            g.vis
        } else {
            setter.vis
        },
        prop_level: gmeta.is_some() || smeta.is_some(),
        is_getter_setter: true,
        user_managed,
        backing_name: if user_managed {
            g.name.clone()
        } else {
            BindableInfo::backing(&g.name)
        },
        definition_is_getter,
    });
}

pub(crate) fn ensure_instance_dispatcher(class: &mut ClassDef) {
    if !class
        .members
        .iter()
        .any(|m| matches!(m, Member::Var(v) if v.name == "_bindingEventDispatcher"))
    {
        class.members.push(Member::Var(crate::ast::VarDef {
            name: "_bindingEventDispatcher".into(),
            ty: "flash.events.EventDispatcher".into(),
            is_static: false,
            vis: Visibility::Private,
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
            let body = dispatcher_body(name, false);
            let full = crate::codegen::dispatcher_methods(false)
                .into_iter()
                .find(|d| d.contains(&format!("function {name}(")))
                .unwrap_or_else(|| format!("public function {name}():void {{ {body} }}"));
            class.members.push(Member::Method(MethodDef {
                name: name.into(),
                body_summary: body,
                is_static: false,
                generated: true,
                decl: full,
            }));
        }
    }
}

/// Real delegating body for one dispatcher method.
pub(crate) fn dispatcher_body(name: &str, is_static: bool) -> String {
    let target = if is_static {
        "staticEventDispatcher"
    } else {
        "_bindingEventDispatcher"
    };
    match name {
        "addEventListener" => format!(
            "{target}.addEventListener(type, listener, useCapture, priority, useWeakReference);"
        ),
        "dispatchEvent" => format!("return {target}.dispatchEvent(event);"),
        "hasEventListener" => format!("return {target}.hasEventListener(type);"),
        "removeEventListener" => {
            format!("{target}.removeEventListener(type, listener, useCapture);")
        }
        "willTrigger" => format!("return {target}.willTrigger(type);"),
        _ => format!("return {target}.{name}();"),
    }
}

/// Static dispatcher slot + getter only (instance parts install via
/// [`ensure_instance_dispatcher`], in template order after wrappers).
pub(crate) fn ensure_static_dispatcher(class: &mut ClassDef) {
    if !class
        .members
        .iter()
        .any(|m| matches!(m, Member::Var(v) if v.name == "_staticBindingEventDispatcher"))
    {
        class.members.push(Member::Var(crate::ast::VarDef {
            name: "_staticBindingEventDispatcher".into(),
            ty: "flash.events.EventDispatcher".into(),
            is_static: true,
            vis: Visibility::Private,
            is_const: false,
            metadata: vec![],
            initializer: None,
            decl: crate::codegen::dispatcher_var(true),
        }));
        class.members.push(Member::Method(MethodDef {
            name: "staticEventDispatcher".into(),
            body_summary: "return _staticBindingEventDispatcher;".into(),
            is_static: true,
            generated: true,
            decl: crate::codegen::static_dispatcher_getter(),
        }));
    }
}

fn body_of(decl: &str) -> String {
    match (decl.find('{'), decl.rfind('}')) {
        (Some(a), Some(b)) if b > a => decl[a + 1..b].trim().to_string(),
        _ => String::new(),
    }
}

/// Rename the backing in place (var slot or user setter), then append
/// the generated accessor(s) (`BindableProperty.vm` steps 3–4). The
/// user setter is renamed, not dropped: the generated setter
/// assignment `this._hashname = value` invokes it.
pub(crate) fn wrap_accessor(class: &mut ClassDef, acc: &Accessor) {
    let class_name = class.name.clone();
    class.members = class
        .members
        .iter()
        .map(|m| match m {
            Member::Var(v) if v.name == acc.name && !acc.is_getter_setter => {
                let mut v = v.clone();
                v.name.clone_from(&acc.backing_name);
                v.vis = v.vis.ensure_non_public();
                v.metadata.retain(|meta| meta.id != "Bindable");
                Member::Var(v)
            }
            Member::Setter(s) if s.name == acc.name && acc.is_getter_setter => {
                let mut s = s.clone();
                s.name.clone_from(&acc.backing_name);
                s.vis = s.vis.ensure_non_public();
                Member::Setter(s)
            }
            _ => m.clone(),
        })
        .collect();
    if !acc.is_getter_setter {
        let decl = crate::codegen::bindable_getter(
            &acc.name,
            &acc.ty,
            &acc.backing_name,
            acc.is_static,
            acc.vis,
            &class_name,
        );
        let body = body_of(&decl);
        class.members.push(Member::Method(MethodDef {
            name: format!("get {}", acc.name),
            body_summary: body,
            is_static: acc.is_static,
            generated: true,
            decl,
        }));
    }
    let decl = crate::codegen::bindable_setter(
        &acc.name,
        &acc.ty,
        &acc.backing_name,
        acc.is_static,
        acc.vis,
        &class_name,
        acc.is_getter_setter,
    );
    let body = body_of(&decl);
    class.members.push(Member::Method(MethodDef {
        name: format!("set {}", acc.name),
        body_summary: body,
        is_static: acc.is_static,
        generated: true,
        decl,
    }));
}

/// Second pass (`BindableSecondPassEvaluator`): wrappers first (in
/// accessor-map order), then the IEventDispatcher implementation,
/// then the static dispatcher — the `BindableProperty.vm` order.
/// Classes already implementing `IEventDispatcher` (directly or via
/// a superclass in reflection) get wrappers only; a class defining
/// dispatcher methods without the interface aborts with an error.
#[allow(
    clippy::implicit_hasher,
    reason = "driver-side reflection tables keyed by class name; the standard hasher is fixed"
)]
pub fn second_pass(
    program: &mut Program,
    plan: &mut HashMap<String, BindableInfo>,
    types: &HashMap<String, ClassInfo>,
) -> Vec<Diag> {
    let mut diags = vec![];
    for class in &mut program.classes {
        let Some(info) = plan.get_mut(&class.name) else {
            continue;
        };
        let codegen: Vec<Accessor> = info
            .accessors
            .iter()
            .filter(|a| !a.user_managed)
            .cloned()
            .collect();
        if !info.class_level && codegen.is_empty() {
            continue; // user-managed only: no tree change
        }
        let reflected = types.get(&class.name).cloned().unwrap_or_default();
        let already = reflected.implements("flash.events.IEventDispatcher")
            || class
                .interfaces
                .iter()
                .any(|i| i.contains("IEventDispatcher"));
        info.needs_iedispatcher = !already;
        // Java's shallow gate (direct interfaces + superclass-chain
        // direct interfaces, no interface-extends flattening) still
        // records the edge when reflection here already sees it
        // flattened — flag it for report pres synthesis only; the
        // emitted ABC traits stay unchanged.
        let declared_iedispatcher = class
            .interfaces
            .iter()
            .any(|i| i.contains("IEventDispatcher"));
        info.pres_iedispatcher = already && !declared_iedispatcher;
        if !already {
            if let Some(m) = [
                "addEventListener",
                "dispatchEvent",
                "hasEventListener",
                "removeEventListener",
                "willTrigger",
            ]
            .iter()
            .find(|m| reflected.defines_method(m))
            {
                diags.push(Diag::error(format!(
                    "{}: existing method {m} conflicts with IEventDispatcher implementation",
                    class.name
                )));
                info.needs_iedispatcher = false;
                continue;
            }
            class
                .interfaces
                .push("flash.events.IEventDispatcher".into());
            for i in [
                "flash.events.Event",
                "flash.events.EventDispatcher",
                "flash.events.IEventDispatcher",
                "mx.events.PropertyChangeEvent",
            ] {
                if !class.imports.iter().any(|e| e == i) {
                    class.imports.push(i.into());
                }
            }
        }
        let has_static_dispatcher = class.members.iter().any(|m| match m {
            Member::Var(v) => v.name == "staticEventDispatcher",
            Member::Getter(g) => g.name == "staticEventDispatcher" && g.is_static,
            _ => false,
        });
        info.needs_static_dispatcher = info.requires_static_dispatcher && !has_static_dispatcher;
        let needs_static = info.needs_static_dispatcher;
        let needs_instance = info.needs_iedispatcher;
        for acc in &codegen {
            wrap_accessor(class, acc);
        }
        if needs_instance {
            ensure_instance_dispatcher(class);
        }
        if needs_static {
            ensure_static_dispatcher(class);
        }
    }
    diags
}
