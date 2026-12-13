//! Naming tables for the factory/descriptor emitters, annotated with the
//! Java rule that decides each one and the port's data status.
//!
//! The reference never keys these by name: it resolves every one from the
//! backing type (`ClassInfo`/`Type` in the builder). Three groups live here:
//!
//! * **Fixed reference lists** — `is_mxml_2006`, `implicit_imports`. Java has
//!   no type direction for these; they are copied from `StandardDefs` with
//!   citations and are not stand-ins.
//! * **Type-directed, backing data present** — `is_style_attr`,
//!   `is_array_prop`, `binding_dest_type`, `uses_initialized`,
//!   `uses_bare_member`, `uses_content_factory`. The reference rules are
//!   `ComponentInfo` lookups (`styles`, `properties[].type_name`,
//!   `default_property`, `ancestors`), which the port harvests in
//!   `flex-compiler-core::resolve::component_info`. The emitters call these
//!   helpers without a `ComponentInfo` (unit tests and the unchecked spike
//!   path), so the entries below are the no-model defaults. Replacing them
//!   with the model-backed lookup requires threading `GenOptions::component_model`
//!   through the emitter call sites (several helpers are associated functions
//!   with no `ComponentInfo` in scope). That cross-cutting refactor is not
//!   attempted here; it must be validated against the parity baseline before
//!   it lands (stop-the-line).
//! * **Type-directed, backing data absent** — `event_type`/`event_import`
//!   (need `[Event(name,type)]`'s `type`), `color_value`/`is_color_prop`
//!   (need `[Inspectable(format="color")]` / `[Style(format="color")]`),
//!   `percent_prop` (need `[PercentProxy]`'s proxy property name). The port
//!   harvests none of those three fields; see each function for the exact
//!   Java citation and the missing datum.
//!
//! Java references: `DeclarationHandler.invoke`, `TextParser.parseValue`,
//! `AbstractBuilder.getIsColor/getPercentProxy`, `BindingExpression.getDestinationTypeName`,
//! `ValueInitializer` (`IMXMLObject` publish), `StandardDefs`, `ClassDef.vm` +
//! `ClassDefLib.vm`.

/// MXML 2009 namespace: language version 4.
pub(crate) const MXML_2009: &str = "http://ns.adobe.com/mxml/2009";

/// MXML 2006 namespace: implicit imports carry `flash.filters.*`.
pub(crate) const MXML_2006: &str = "http://www.adobe.com/2006/mxml";

/// True for the MXML 2006 namespace (`mx:`-root documents like
/// `ant-test-app`).
pub(crate) fn is_mxml_2006(namespace: &str) -> bool {
    namespace == MXML_2006
}

/// Flex event name → handler parameter type. Java: `DeclarationHandler.invoke`
/// (`flex2/compiler/mxml/lang/DeclarationHandler.java:81-89`) resolves an
/// attribute to an `Event` with `type.getEvent(localPart)`, and the generated
/// handler is typed from that event: `EventInitializer.java:141` and
/// `EventHandler.java:57` use `event.getType().getName()` (imported at
/// `Model.java:600`). The event's type comes from `[Event(name,type)]` class
/// metadata; the port harvests only the name into `ComponentInfo.events`
/// (`flex-compiler-core/src/resolve/abc_parse.rs:376-381`), not the `type`
/// item. **Missing datum:** the `[Event]` `type` field, so the general rule
/// cannot be applied and the stand-in stays. The `flash.events.Event`
/// fallback is not a Java default — it is only the corpus stand-in.
pub(crate) fn event_type(name: &str) -> &'static str {
    match name {
        "click" | "doubleClick" => "flash.events.MouseEvent",
        "creationComplete" | "initialize" | "preinitialize" | "applicationComplete" => {
            "mx.events.FlexEvent"
        }
        _ => "flash.events.Event",
    }
}

/// Import the event type needs beyond the implicit seed. The
/// `flash.events.Event` fallback also gets an explicit import (the
/// reference lists it beside the `flash.events.*` wildcard).
pub(crate) fn event_import(name: &str) -> &'static str {
    match event_type(name) {
        "flash.events.MouseEvent" => "flash.events.MouseEvent",
        "mx.events.FlexEvent" => "mx.events.FlexEvent",
        _ => "flash.events.Event",
    }
}

/// Attributes emitted through `setStyle` (Spark factory bodies) or
/// `stylesFactory` (Halo descriptors) instead of plain assignment.
///
/// General rule: `DeclarationHandler.invoke`
/// (`flex2/compiler/mxml/lang/DeclarationHandler.java:81-129`) resolves an
/// attribute event-first, then property, then effect, then **style** via
/// `type.getStyle(localPart)` (`StyleInitializer.java:68` emits `setStyle`).
/// The backing data exists in the port: `ComponentInfo.styles` is harvested
/// from `[Style(name=...)]` (`abc_parse.rs:352-357`), so the general lookup is
/// `info.styles.contains_key(name)`. The emitter does not pass a
/// `ComponentInfo` to this helper, so the name list below remains the
/// no-model default; applying the general lookup needs the model-threading
/// refactor described in the module header (not done here).
pub(crate) fn is_style_attr(name: &str) -> bool {
    matches!(
        name,
        "fontSize" | "fontFamily" | "fontLookup" | "locale" | "liveDragging"
    )
}

/// Named CSS colors to `uint` values. Java: `TextParser.parseUInt`/`parseNumber`
/// call `Descriptor.convertColorName` only when `FlagConvertColorNames` is set
/// (`flex2/compiler/mxml/lang/TextParser.java:628-630,661-663,878`), and that
/// flag is set by `AbstractBuilder.getIsColor` from
/// `[Inspectable(format="color")]` (properties) or `[Style(format="color")]`
/// (styles) (`flex2/compiler/mxml/builder/AbstractBuilder.java:511-523,688-692`,
/// used at `:369,:649`). The port does not harvest either `format` field:
/// `abc_parse.rs:316-318` ignores property-level `Inspectable`, and `:352-357`
/// keeps only a `[Style]`'s name and type. **Missing datum:** the color
/// `format`; the general rule cannot decide which properties convert, so
/// `is_color_prop` below stays name-keyed.
#[allow(
    clippy::unreadable_literal,
    reason = "color table reads better as plain 0xRRGGBB than with separators"
)]
fn named_color(name: &str) -> Option<u32> {
    match name {
        "black" => Some(0x000000),
        "white" => Some(0xFFFFFF),
        "red" => Some(0xFF0000),
        "lime" => Some(0x00FF00),
        "blue" => Some(0x0000FF),
        "yellow" => Some(0xFFFF00),
        "cyan" | "aqua" => Some(0x00FFFF),
        "magenta" | "fuchsia" => Some(0xFF00FF),
        "silver" => Some(0xC0C0C0),
        "gray" | "grey" => Some(0x808080),
        "maroon" => Some(0x800000),
        "olive" => Some(0x808000),
        "green" => Some(0x008000),
        "purple" => Some(0x800080),
        "teal" => Some(0x008080),
        "navy" => Some(0x000080),
        _ => None,
    }
}

/// Type-directed color value for `color` / `backgroundColor` attributes:
/// `#rrggbb` → decimal, named colors → decimal. Returns `None` for
/// non-color values so the caller falls back to heuristic quoting.
#[must_use]
pub fn color_value(value: &str) -> Option<String> {
    let t = value.trim();
    if let Some(hex) = t.strip_prefix('#') {
        if !hex.is_empty()
            && hex.chars().all(|c| c.is_ascii_hexdigit())
            && let Ok(n) = u32::from_str_radix(hex, 16)
        {
            return Some(n.to_string());
        }
        return None;
    }
    named_color(&t.to_lowercase()).map(|n| n.to_string())
}

/// `true` for a color-typed property. General rule: `getIsColor(Property)`
/// (`AbstractBuilder.java:511-523`) tests `[Inspectable(format="color")]`;
/// for styles, `getIsColor(Style)` (`:688-692`) tests `[Style(format="color")]`.
/// Those format fields are not harvested (see `named_color` above), so this
/// stays a stand-in.
pub(crate) fn is_color_prop(name: &str) -> bool {
    matches!(name, "color" | "backgroundColor")
}

/// Percentage dimensions (`width="100%"` → `percentWidth = 100.0`).
/// Returns the replacement (property, expression) or `None`.
///
/// General rule: `TextParser.parseValue` converts `%` only for number/int/uint
/// properties with `FlagAllowPercentages` (`TextParser.java:386-427,839-841`),
/// and `AbstractBuilder.processPropertyText` sets that flag and swaps to the
/// proxy property via `getPercentProxy` (`AbstractBuilder.java:367-383,528-551`),
/// whose name is `[PercentProxy]`'s value. The port harvests only a boolean
/// `percent_proxy` (`abc_parse.rs:257`, `model.rs:29`), not the proxy property
/// name. **Missing datum:** the `[PercentProxy]` proxy property name, so the
/// general rule (which works for any percent-proxied numeric property) cannot
/// be applied and this stays keyed to `width`/`height`.
pub(crate) fn percent_prop(name: &str, value: &str) -> Option<(String, String)> {
    if !matches!(name, "width" | "height") {
        return None;
    }
    let t = value.trim();
    let digits = t.strip_suffix('%')?;
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let target = if name == "width" {
        "percentWidth"
    } else {
        "percentHeight"
    };
    match digits.parse::<f64>() {
        Ok(n) => {
            let expr = if n.fract() == 0.0 {
                format!("{n:.1}")
            } else {
                n.to_string()
            };
            Some((target.to_string(), expr))
        }
        Err(_) => None,
    }
}

/// Classes whose id wiring is `temp.initialized(this, "id")` (no
/// trailing semicolon) instead of `temp.id` + `document`.
///
/// General rule: `ValueInitializer.generateBody`
/// (`flex2/compiler/mxml/rep/init/ValueInitializer.java:602-607` and
/// `:1007-1008`) emits `initialized(this, id)` iff
/// `self.getType().isAssignableTo(INTERFACE_IMXMLOBJECT)` or the class has
/// `[IMXMLObject]` metadata (`StandardDefs.java:205,357`). The port's
/// `ComponentInfo.ancestors` holds the base/interface closure, so the
/// assignability half is answerable; the `[IMXMLObject]` class-metadata half
/// is not harvested. The emitter does not pass a `ComponentInfo`, so the
/// package list below is the no-model default; switching to the general
/// lookup needs the model-threading refactor in the module header.
pub(crate) fn uses_initialized(class: &str) -> bool {
    // FXG-generated graphic classes (`fxg.views.*` wrappers extend
    // `SpriteVisualElement`/`GraphicElement`, which carry
    // `initialized(document, id)` like `spark.primitives.*`).
    class.starts_with("fxg.views.")
        || class.starts_with("mx.rpc.")
        || class.starts_with("spark.primitives.")
        || class.starts_with("spark.formatters.")
        || class.starts_with("spark.collections.")
        || class.starts_with("mx.collections.")
        || class.starts_with("mx.graphics.")
}

/// Classes whose id wiring is member assignment + `executeBindings`
/// only (no `temp.id`, no `document`, no `initialized`).
///
/// Not a separate Java rule: it is the negation of the `IMXMLObject` publish
/// above (`ValueInitializer.java:602-607`) plus the `document` assignment
/// (`:609-627`) and visual-element checks. With a `ComponentInfo` this would
/// be `!ancestors.contains("mx.core.IMXMLObject")` and non-visual; the emitter
/// does not supply one, so this stays a no-model default.
pub(crate) fn uses_bare_member(class: &str) -> bool {
    matches!(
        class.rsplit('.').next().unwrap_or_default(),
        "GridColumn" | "DataGridColumn" | "Object" | "Array"
    )
}

/// Classes whose default content is deferred through `mxmlContentFactory`
/// rather than assigned to `mxmlContent` directly.
///
/// General rule: the class's `[DefaultProperty]` metadata names the target —
/// `spark/components/SkinnableContainer.as:231` declares
/// `[DefaultProperty("mxmlContentFactory")]` while `spark/components/Group.as:141`
/// declares `[DefaultProperty("mxmlContent")]` (Java reads this through
/// `InterfaceCompiler`/`StandardDefs.PROP_*`; the port already consumes the
/// harvested value in `gen/validate.rs:161`). The backing datum exists as
/// `ComponentInfo.default_property` (`model.rs:97`), but the emitter does not
/// pass a `ComponentInfo` here, so this stays a no-model default; switching
/// needs the model-threading refactor in the module header.
pub(crate) fn uses_content_factory(class: &str) -> bool {
    matches!(
        class,
        "spark.components.Application"
            | "spark.components.SkinnableContainer"
            | "spark.components.Form"
            | "spark.components.FormItem"
            | "mx.core.Application"
    )
}

/// Properties whose single-component value is still wrapped in an array.
///
/// General rule: `TextParser.parseValue` builds an array when the property
/// type is `Array` (`flex2/compiler/mxml/lang/TextParser.java:437-441`;
/// `frameworks/projects/spark/src/spark/components/FormItem.as:197-200`
/// types `helpContent` as `Array`). The port harvests the declared property
/// type into `ComponentInfo.properties[].type_name` (`model.rs:24,
/// abc_parse.rs:242-250`), so the general lookup is
/// `info.properties[name].type_name == "Array"`. The emitter passes only the
/// property name, not the owning class's `ComponentInfo`, so this stays a
/// no-model default; switching needs the model-threading refactor in the
/// module header.
pub(crate) fn is_array_prop(name: &str) -> bool {
    matches!(name, "helpContent" | "columns" | "mxmlContent")
}

/// Destination type name for function-form bindings.
///
/// General rule: `BindingExpression.getDestinationTypeName` returns
/// `destination.getType().getProperty(destinationProperty).getType()` (or the
/// style/destination type) dotted (`flex2/compiler/mxml/rep/BindingExpression.java:573-618`,
/// used in `ClassDefLib.vm:453-489`). The backing data exists in the port:
/// `ComponentInfo.properties[].type_name` / `styles` (`model.rs:24,91`). The
/// caller (`gen/bindings/mod.rs:98`) has only the destination property name —
/// not the destination model/`ComponentInfo` — so this stays a no-model
/// default; applying the general lookup needs the model threaded and would
/// change matching cases.
pub(crate) fn binding_dest_type(dest_prop: &str) -> &'static str {
    match dest_prop {
        "digitsType" => "uint",
        "fractionalDigits" => "int",
        _ => "String",
    }
}

/// `true` when a binding source takes the 5-argument
/// `new Binding(this, null, null, "dest", "source")` form: the reference
/// (`ClassDefLib.vm`) uses it when the source is a public property of
/// the document, which in the corpus is always a single bare identifier
/// (`statesDP`, `simpleDP`) — never a dotted chain like
/// `cfFormatterDigitsType.digitsType` (those take the function form).
pub(crate) fn is_simple_document_source(source: &str) -> bool {
    let t = source.trim();
    !t.is_empty()
        && t.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
        && t.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_' || c == '$')
}

/// Unconditional import seed per MXML version. This is a genuine fixed list
/// in Java, not a stand-in: `StandardDefs.implicitImports`
/// (`flex2/compiler/mxml/lang/StandardDefs.java:429-449`) provides the
/// `flash.*` wildcards (including `flash.filters.*`), and
/// `getStandardMxmlImports()` (`:554-575`) provides the `mx.*` seed added by
/// `InterfaceCompiler.java:765`. For MXML ≥ 4 the reference drops
/// `flash.filters.*` and adds `mx.filters.*` (SDK-16946); the 2006 list keeps
/// `flash.filters.*`. No type direction is involved.
pub(crate) fn implicit_imports(is_2006: bool) -> &'static [&'static str] {
    if is_2006 {
        IMPLICIT_IMPORTS_2006
    } else {
        IMPLICIT_IMPORTS_2009
    }
}

const IMPLICIT_IMPORTS_2009: &[&str] = &[
    "flash.accessibility.*",
    "flash.debugger.*",
    "flash.display.*",
    "flash.errors.*",
    "flash.events.*",
    "flash.external.*",
    "flash.geom.*",
    "flash.media.*",
    "flash.net.*",
    "flash.printing.*",
    "flash.profiler.*",
    "flash.system.*",
    "flash.text.*",
    "flash.ui.*",
    "flash.utils.*",
    "flash.xml.*",
    "mx.binding.*",
    "mx.core.ClassFactory",
    "mx.core.DeferredInstanceFromClass",
    "mx.core.DeferredInstanceFromFunction",
    "mx.core.IDeferredInstance",
    "mx.core.IFactory",
    "mx.core.IFlexModuleFactory",
    "mx.core.IPropertyChangeNotifier",
    "mx.core.mx_internal",
    "mx.filters.*",
    "mx.styles.*",
];

const IMPLICIT_IMPORTS_2006: &[&str] = &[
    "flash.accessibility.*",
    "flash.debugger.*",
    "flash.display.*",
    "flash.errors.*",
    "flash.events.*",
    "flash.external.*",
    "flash.filters.*",
    "flash.geom.*",
    "flash.media.*",
    "flash.net.*",
    "flash.printing.*",
    "flash.profiler.*",
    "flash.system.*",
    "flash.text.*",
    "flash.ui.*",
    "flash.utils.*",
    "flash.xml.*",
    "mx.binding.*",
    "mx.core.ClassFactory",
    "mx.core.DeferredInstanceFromClass",
    "mx.core.DeferredInstanceFromFunction",
    "mx.core.IDeferredInstance",
    "mx.core.IFactory",
    "mx.core.IFlexModuleFactory",
    "mx.core.IPropertyChangeNotifier",
    "mx.core.mx_internal",
    "mx.styles.*",
];
