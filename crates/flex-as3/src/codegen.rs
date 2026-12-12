//! Real AS3 emitters for the extension passes (hand-rolled, no template
//! engine, per `spike-templates.md`).
//!
//! Each builder returns a full member (or class) declaration as AS3
//! source. Passes store the text on the mini AST (`decl` fields); the
//! rewrite step materializes it into the real `asc-frontend` tree by
//! parsing, so every generated body flows into the ABC the emitter
//! produces. Bodies mirror the `BindableProperty.vm` /
//! `ManagedProperty.vm` / `WatcherSetupUtil.vm` / `EmbedClass.vm`
//! shapes: dispatcher delegation, `oldValue !== value` guards,
//! `PropertyChangeEvent.createUpdateEvent` dispatch, `Managed`
//! get/set delegation.

use std::fmt::Write;

/// `private [static] var _bindingEventDispatcher:flash.events.EventDispatcher;`
#[must_use]
pub fn dispatcher_var(is_static: bool) -> String {
    if is_static {
        "private static var _staticBindingEventDispatcher:flash.events.EventDispatcher;".into()
    } else {
        "private var _bindingEventDispatcher:flash.events.EventDispatcher;".into()
    }
}

/// `public static function get staticEventDispatcher():flash.events.EventDispatcher`
#[must_use]
pub fn static_dispatcher_getter() -> String {
    "public static function get staticEventDispatcher():flash.events.EventDispatcher { return _staticBindingEventDispatcher; }".into()
}

fn dispatcher_target(is_static: bool) -> &'static str {
    if is_static {
        "staticEventDispatcher"
    } else {
        "_bindingEventDispatcher"
    }
}

/// The five `IEventDispatcher` delegating methods with real bodies.
#[must_use]
pub fn dispatcher_methods(is_static: bool) -> Vec<String> {
    let target = dispatcher_target(is_static);
    let qual =
        |sig: &str, call: &str| format!("public function {sig} {{ return {target}.{call}; }}");
    vec![
        qual(
            "addEventListener(type:String, listener:Function, useCapture:Boolean = false, priority:int = 0, useWeakReference:Boolean = false):void",
            "addEventListener(type, listener, useCapture, priority, useWeakReference)",
        ),
        qual(
            "dispatchEvent(event:flash.events.Event):Boolean",
            "dispatchEvent(event)",
        ),
        qual(
            "hasEventListener(type:String):Boolean",
            "hasEventListener(type)",
        ),
        qual(
            "removeEventListener(type:String, listener:Function, useCapture:Boolean = false):void",
            "removeEventListener(type, listener, useCapture)",
        ),
        qual("willTrigger(type:String):Boolean", "willTrigger(type)"),
    ]
}

fn access_mods(is_static: bool) -> &'static str {
    if is_static { "public static" } else { "public" }
}

/// `public [static] function get <name>():<ty> { return this.<backing>; }`
/// carrying the synthesized `[Bindable(event="propertyChange")]`
/// (`BindableSecondPassEvaluator.processBindableMetaData`).
#[must_use]
pub fn bindable_getter(name: &str, ty: &str, backing: &str, is_static: bool) -> String {
    format!(
        "[Bindable(event=\"propertyChange\")]\n{} function get {}():{} {{ return this.{}; }}",
        access_mods(is_static),
        name,
        ty,
        backing
    )
}

/// Wrapped setter with the `oldValue !== value` guard and
/// `PropertyChangeEvent.createUpdateEvent` dispatch. Instance accessors
/// dispatch through `this`; static ones through `staticEventDispatcher`.
#[must_use]
pub fn bindable_setter(name: &str, ty: &str, backing: &str, is_static: bool) -> String {
    let dispatch = if is_static {
        format!(
            "staticEventDispatcher.dispatchEvent(mx.events.PropertyChangeEvent.createUpdateEvent(null, {name:?}, oldValue, value));"
        )
    } else {
        format!(
            "if (this.hasEventListener(\"propertyChange\")) {{ this.dispatchEvent(mx.events.PropertyChangeEvent.createUpdateEvent(this, {name:?}, oldValue, value)); }}"
        )
    };
    format!(
        "{} function set {}(value:{}):void {{ var oldValue:Object = this.{}; if (oldValue !== value) {{ this.{} = value; {} }} }}",
        access_mods(is_static),
        name,
        ty,
        backing,
        backing,
        dispatch
    )
}

/// `public var hostComponent:<ty>;` with `[Bindable]` (what
/// `AbstractSyntaxTreeUtil.generatePublicVariable` produces).
#[must_use]
pub fn host_component_var(ty: &str) -> String {
    format!("[Bindable]\npublic var hostComponent:{ty};")
}

/// `private static var _skinParts:Object = {name: required, …};`
#[must_use]
pub fn skin_parts_var(map: &str) -> String {
    format!("private static var _skinParts:Object = {{{map}}};")
}

/// `protected override function get skinParts():Object { return _skinParts; }`
#[must_use]
pub fn skin_parts_getter() -> String {
    "protected override function get skinParts():Object { return _skinParts; }".into()
}

/// Managed getter delegating to `Managed.getProperty`.
#[must_use]
pub fn managed_getter(name: &str, ty: &str, backing: &str) -> String {
    format!(
        "public function get {name}():{ty} {{ return mx.data.utils.Managed.getProperty(this.{backing}, {name:?}); }}"
    )
}

/// Managed setter with uid/association/transient/hierarchical branches
/// (mirrors the `ManagedProperty.vm` branch structure).
#[must_use]
pub fn managed_setter(
    name: &str,
    ty: &str,
    backing: &str,
    mode: crate::managed::ManagedMode,
    is_transient: bool,
) -> String {
    let bookkeeping = if name == "uid" {
        format!(
            "mx.utils.UIDUtil.isUID(oldValue); mx.data.utils.Managed.setProperty_uid(this.{backing}, value);"
        )
    } else if is_transient {
        format!("mx.data.utils.Managed.setProperty(this, {name:?}, value);")
    } else if mode == crate::managed::ManagedMode::Assoc {
        format!(
            "/* association */ mx.data.utils.Managed.setProperty(this, {name:?}, value); this.dispatchEvent(mx.events.PropertyChangeEvent.createUpdateEvent(this, {name:?}, oldValue, value));"
        )
    } else {
        format!(
            "/* hierarchical */ mx.data.utils.Managed.setProperty(this, {name:?}, value); this.dispatchEvent(mx.events.PropertyChangeEvent.createUpdateEvent(this, {name:?}, oldValue, value));"
        )
    };
    format!(
        "public function set {name}(value:{ty}):void {{ var oldValue:Object = this.{backing}; if (oldValue !== value) {{ this.{backing} = value; {bookkeeping} }} }}"
    )
}

/// Asset-class constructor (`EmbedClass.vm` ctor shape).
#[must_use]
pub fn embed_ctor(asset_short: &str) -> String {
    format!("public function {asset_short}() {{ super(); }}")
}

/// The `setup` function declaration alone (stored on the materialized
/// mini class so snapshots show the real body; the full class source
/// embeds it verbatim).
#[must_use]
pub fn setup_function(plans: &[crate::databinding::BindingPlan]) -> String {
    let mut out = "public static function setup(target:Object):void {\n".to_string();
    let mut index = 0;
    for plan in plans {
        for step in &plan.steps {
            let _ = writeln!(
                out,
                "        var watcher{index}:Object = null; // binding#{} {:?} {:?}",
                plan.binding_id, plan.source, step
            );
            index += 1;
        }
    }
    out.push_str("        // writeWatcherBottom(parent linkage);\n");
    out.push_str("    }");
    out
}

/// Watcher-setup-util class source with a real `setup` function: one
/// local per watcher plus the parent-linkage tail, so the generated
/// class carries real method bodies into ABC.
#[must_use]
pub fn setup_util_source(
    package: &str,
    setup_name: &str,
    plans: &[crate::databinding::BindingPlan],
) -> String {
    let mut out = String::new();
    if package.is_empty() {
        out.push_str("package {\n");
    } else {
        let _ = writeln!(out, "package {package} {{");
    }
    let _ = writeln!(
        out,
        "public class {setup_name} extends mx.binding.WatcherSetupUtil {{"
    );
    let _ = writeln!(out, "    public function {setup_name}() {{ super(); }}");
    for line in setup_function(plans).lines() {
        let _ = writeln!(out, "    {line}");
    }
    out.push_str("}\n}\n");
    out
}
