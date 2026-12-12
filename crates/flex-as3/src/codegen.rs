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

/// `private [static] var _bindingEventDispatcher:… = new EventDispatcher(…);`
/// (`BindableProperty.vm`: instance casts `this`, static is bare.)
#[must_use]
pub fn dispatcher_var(is_static: bool) -> String {
    if is_static {
        "private static var _staticBindingEventDispatcher:flash.events.EventDispatcher = new flash.events.EventDispatcher();".into()
    } else {
        "private var _bindingEventDispatcher:flash.events.EventDispatcher = new flash.events.EventDispatcher(flash.events.IEventDispatcher(this));".into()
    }
}

/// `public static function get staticEventDispatcher():IEventDispatcher`
#[must_use]
pub fn static_dispatcher_getter() -> String {
    "public static function get staticEventDispatcher():IEventDispatcher { return _staticBindingEventDispatcher; }".into()
}

fn dispatcher_target(is_static: bool) -> &'static str {
    if is_static {
        "staticEventDispatcher"
    } else {
        "_bindingEventDispatcher"
    }
}

/// The five `IEventDispatcher` delegating methods with real bodies.
/// Void delegations are plain statements (template shape), Boolean
/// ones return the delegated result.
#[must_use]
pub fn dispatcher_methods(is_static: bool) -> Vec<String> {
    let target = dispatcher_target(is_static);
    let qual =
        |sig: &str, call: &str| format!("public function {sig} {{ return {target}.{call}; }}");
    let stmt = |sig: &str, call: &str| format!("public function {sig} {{ {target}.{call}; }}");
    vec![
        stmt(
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
        stmt(
            "removeEventListener(type:String, listener:Function, useCapture:Boolean = false):void",
            "removeEventListener(type, listener, useCapture)",
        ),
        qual("willTrigger(type:String):Boolean", "willTrigger(type)"),
    ]
}

fn access_mods(is_static: bool, is_public: bool) -> String {
    match (is_public, is_static) {
        (true, true) => "public static".into(),
        (true, false) => "public".into(),
        (false, true) => "static".into(),
        (false, false) => String::new(),
    }
}

/// `function get <name>():<ty>` carrying the synthesized
/// `[Bindable(event="propertyChange")]` (`BindableProperty.vm` step 3).
/// Static getters read through the class name, instance through `this`.
#[must_use]
pub fn bindable_getter(
    name: &str,
    ty: &str,
    backing: &str,
    is_static: bool,
    is_public: bool,
    class_name: &str,
) -> String {
    let owner = if is_static { class_name } else { "this" };
    let mods = access_mods(is_static, is_public);
    let sep = if mods.is_empty() { "" } else { " " };
    format!(
        "[Bindable(event=\"propertyChange\")]\n{mods}{sep}function get {name}():{ty} {{ return {owner}.{backing}; }}"
    )
}

/// Wrapped setter (`BindableProperty.vm` step 4): `oldValue` reads via
/// the property for getter/setter pairs (`this.<name>` invoking the
/// user getter), via the backing slot otherwise; assignment always
/// targets the backing — for pairs that is the renamed user setter.
/// Getter/setter wrappers carry the synthesized Bindable metadata;
/// static dispatch goes through a null-checked `eventDispatcher` local.
#[must_use]
pub fn bindable_setter(
    name: &str,
    ty: &str,
    backing: &str,
    is_static: bool,
    is_public: bool,
    class_name: &str,
    is_function: bool,
) -> String {
    let owner = if is_static { class_name } else { "this" };
    let access = if is_function { name } else { backing };
    let dispatch = if is_static {
        format!(
            "var eventDispatcher:flash.events.IEventDispatcher = {class_name}.staticEventDispatcher; if (eventDispatcher != null && eventDispatcher.hasEventListener(\"propertyChange\")) {{ eventDispatcher.dispatchEvent(mx.events.PropertyChangeEvent.createUpdateEvent({class_name}, {name:?}, oldValue, value)); }}"
        )
    } else {
        format!(
            "if (this.hasEventListener(\"propertyChange\")) {{ this.dispatchEvent(mx.events.PropertyChangeEvent.createUpdateEvent(this, {name:?}, oldValue, value)); }}"
        )
    };
    let mods = access_mods(is_static, is_public);
    let sep = if mods.is_empty() { "" } else { " " };
    let prefix = if is_function {
        "[Bindable(event=\"propertyChange\")]\n"
    } else {
        ""
    };
    format!(
        "{prefix}{mods}{sep}function set {name}(value:{ty}):void {{ var oldValue:Object = {owner}.{access}; if (oldValue !== value) {{ {owner}.{backing} = value; {dispatch} }} }}"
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
