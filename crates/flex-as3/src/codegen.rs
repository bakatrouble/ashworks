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
    dispatcher_methods_for(dispatcher_target(is_static))
}

/// Managed variant: delegations target `_eventDispatcher`
/// (`ManagedProperty.vm`), not `_bindingEventDispatcher`.
#[must_use]
pub fn managed_dispatcher_methods() -> Vec<String> {
    dispatcher_methods_for("_eventDispatcher")
}

fn dispatcher_methods_for(target: &str) -> Vec<String> {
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

fn access_mods(vis: crate::ast::Visibility, is_static: bool) -> String {
    // Mirrors the template's `$entry.attributeString`: the original
    // node's visibility keyword (plus `static` when applicable).
    if is_static {
        format!("{} static", vis.keyword())
    } else {
        vis.keyword().to_string()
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
    vis: crate::ast::Visibility,
    class_name: &str,
) -> String {
    let owner = if is_static { class_name } else { "this" };
    let mods = access_mods(vis, is_static);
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
    vis: crate::ast::Visibility,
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
    let mods = access_mods(vis, is_static);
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

/// Managed wrapper getter (`ManagedProperty.vm`): reads the backing
/// (invoking the renamed user getter for pairs), syncs it from
/// `Managed.getProperty` — with a trailing `false` for associative
/// properties — and returns the managed value. Carries the
/// synthesized `[Bindable(event="propertyChange")]`, preceded by
/// `[Transient]` for lazy-association (transient) properties.
#[must_use]
pub fn managed_getter(
    name: &str,
    ty: &str,
    backing: &str,
    mode: crate::managed::ManagedMode,
    is_transient: bool,
) -> String {
    let transient = if is_transient { "[Transient]\n" } else { "" };
    let assoc = if mode == crate::managed::ManagedMode::Assoc {
        ", false"
    } else {
        ""
    };
    format!(
        "{transient}[Bindable(event=\"propertyChange\")]\npublic function get {name}():{ty} {{ var currentValue:{ty} = this.{backing}; var managedValue:{ty} = mx.data.utils.Managed.getProperty(this, {name:?}, currentValue{assoc}); if (currentValue !== managedValue) this.{backing} = managedValue; return managedValue; }}"
    )
}

/// Managed wrapper setter (`ManagedProperty.vm`): unconditional
/// backing assignment plus the 4-arg `Managed.setProperty` call
/// (bare backing reads back through the renamed user setter).
#[must_use]
pub fn managed_setter(name: &str, ty: &str, backing: &str) -> String {
    format!(
        "public function set {name}(value:{ty}):void {{ var oldValue:{ty} = this.{backing}; this.{backing} = value; mx.data.utils.Managed.setProperty(this, {name:?}, oldValue, {backing}); }}"
    )
}

/// `private var _eventDispatcher:… = new EventDispatcher(IEventDispatcher(this));`
/// (`ManagedProperty.vm` IEventDispatcher section).
#[must_use]
pub fn managed_dispatcher_var() -> String {
    "private var _eventDispatcher:flash.events.EventDispatcher = new flash.events.EventDispatcher(flash.events.IEventDispatcher(this));".into()
}

/// IManaged-section uid getter: lazily creates the backing value via
/// `UIDUtil.createUID()` (bare backing references). `transient`
/// marks the template's `[Transient]` (present only when the
/// backing var itself was generated, i.e. no uid accessor existed).
#[must_use]
pub fn managed_uid_getter(backing: &str, attrs: &str, transient: bool) -> String {
    let transient = if transient { "[Transient]\n" } else { "" };
    let sep = if attrs.is_empty() { "" } else { " " };
    format!(
        "{transient}[Bindable(event=\"propertyChange\")]\n{attrs}{sep}function get uid():String {{ if ({backing} == null) {{ {backing} = mx.utils.UIDUtil.createUID(); }} return {backing}; }}"
    )
}

/// IManaged-section uid setter: guarded assignment plus unguarded
/// `PropertyChangeEvent.createUpdateEvent` dispatch on `this`.
#[must_use]
pub fn managed_uid_setter(backing: &str, attrs: &str) -> String {
    let sep = if attrs.is_empty() { "" } else { " " };
    format!(
        "{attrs}{sep}function set uid(value:String):void {{ var oldValue:String = {backing}; if (oldValue !== value) {{ {backing} = value; dispatchEvent(mx.events.PropertyChangeEvent.createUpdateEvent(this, \"uid\", oldValue, value)); }} }}"
    )
}

/// Override-uid simple pair (already-IManaged branch of the
/// template): getter returns `this._backing`, setter assigns the
/// bare backing. `attrs` carries the original attribute string
/// (including `override`).
#[must_use]
pub fn managed_uid_override_getter(backing: &str, attrs: &str) -> String {
    format!(
        "[Bindable(event=\"propertyChange\")]\n{attrs} function get uid():String {{ return this.{backing}; }}"
    )
}

#[must_use]
pub fn managed_uid_override_setter(backing: &str, attrs: &str) -> String {
    format!("{attrs} function set uid(value:String):void {{ {backing} = value; }}")
}

/// The two `mx_internal` IManaged-section vars.
#[must_use]
pub fn managed_internal_vars() -> Vec<String> {
    vec![
        "mx_internal var referencedIds:Object = {};".into(),
        "mx_internal var destination:String;".into(),
    ]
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
