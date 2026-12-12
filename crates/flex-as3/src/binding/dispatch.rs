//! Bindable tree-rewrite helpers (dispatcher install + accessor wrap).

use super::Accessor;
use crate::ast::{ClassDef, Member, Metadata, MethodDef};

pub(crate) fn bindable_meta(metas: &[Metadata]) -> Option<&Metadata> {
    metas.iter().find(|m| m.id == "Bindable")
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
            "return {target}.addEventListener(type, listener, useCapture, priority, useWeakReference);"
        ),
        "dispatchEvent" => format!("return {target}.dispatchEvent(event);"),
        "hasEventListener" => format!("return {target}.hasEventListener(type);"),
        "removeEventListener" => {
            format!("return {target}.removeEventListener(type, listener, useCapture);")
        }
        "willTrigger" => format!("return {target}.willTrigger(type);"),
        _ => format!("return {target}.{name}();"),
    }
}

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
            is_public: false,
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
    ensure_instance_dispatcher(class);
}

pub(crate) fn wrap_accessor(class: &mut ClassDef, acc: &Accessor) {
    // 1. rename backing var, or drop user setter (re-emitted wrapped).
    // The backing field is an implementation detail: the `[Bindable]`
    // marker stays on the accessor surface, not the backing var (this
    // also keeps re-parses from double-wrapping).
    class.members = class
        .members
        .iter()
        .filter_map(|m| match m {
            Member::Var(v) if v.name == acc.name && !acc.is_getter_setter => {
                let mut v = v.clone();
                v.name.clone_from(&acc.backing_name);
                v.is_public = false;
                v.metadata.retain(|meta| meta.id != "Bindable");
                Some(Member::Var(v))
            }
            Member::Setter(s) if s.name == acc.name && acc.is_getter_setter => None,
            Member::Getter(g) if g.name == acc.name && acc.is_getter_setter => {
                Some(Member::Getter(g.clone())) // user getter kept as-is
            }
            _ => Some(m.clone()),
        })
        .collect();

    let backing = acc.backing_name.as_str();
    let dispatch = if acc.is_static {
        format!(
            "staticEventDispatcher.dispatchEvent(mx.events.PropertyChangeEvent.createUpdateEvent(null, {:?}, oldValue, value));",
            acc.name
        )
    } else {
        format!(
            "if (oldValue !== value) {{ this.{backing} = value; if (this.hasEventListener(\"propertyChange\")) {{ this.dispatchEvent(mx.events.PropertyChangeEvent.createUpdateEvent(this, {:?}, oldValue, value)); }} }}",
            acc.name
        )
    };
    if !acc.is_getter_setter {
        let getter =
            crate::codegen::bindable_getter(&acc.name, &acc.ty, &acc.backing_name, acc.is_static);
        let body = format!("return this.{};", acc.backing_name);
        class.members.push(Member::Method(MethodDef {
            name: format!("get {}", acc.name),
            body_summary: body,
            is_static: acc.is_static,
            generated: true,
            decl: getter,
        }));
    }
    let setter =
        crate::codegen::bindable_setter(&acc.name, &acc.ty, &acc.backing_name, acc.is_static);
    let body = format!(
        "var oldValue:Object = this.{}; {dispatch}",
        acc.backing_name
    );
    class.members.push(Member::Method(MethodDef {
        name: format!("set {}", acc.name),
        body_summary: body,
        is_static: acc.is_static,
        generated: true,
        decl: setter,
    }));
}
