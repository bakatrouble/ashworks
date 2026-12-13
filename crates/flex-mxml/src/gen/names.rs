//! Reference-pinned tables for the factory/descriptor emitters.
//!
//! Java sources: `DeclarationHandler.invoke` (event-first resolution),
//! `TextGen`/`TextParser` (value forms), `MxmlDocument` (implicit
//! imports), `ClassDef.vm` + `ClassDefLib.vm` (binding forms). Where the
//! backing type table would decide, a small pinned table stands in and
//! is documented as such (full type direction needs the builder layer).

/// MXML 2009 namespace: language version 4.
pub(crate) const MXML_2009: &str = "http://ns.adobe.com/mxml/2009";

/// MXML 2006 namespace: implicit imports carry `flash.filters.*`.
pub(crate) const MXML_2006: &str = "http://www.adobe.com/2006/mxml";

/// True for the MXML 2006 namespace (`mx:`-root documents like
/// `ant-test-app`).
pub(crate) fn is_mxml_2006(namespace: &str) -> bool {
    namespace == MXML_2006
}

/// Flex event name → handler parameter type. Ports the
/// `type.getEvent(name)` side of `DeclarationHandler.invoke` for the
/// event names the blessed corpus uses; anything else falls back to
/// `flash.events.Event` (a documented stand-in until the builder type
/// table resolves real event classes).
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

/// Attributes the reference emits through `setStyle` (Spark factory
/// bodies) or `stylesFactory` (Halo descriptors) instead of plain
/// assignment. Pinned from the blessed corpus (`fontSize`, `fontFamily`,
/// `fontLookup`, `locale`, `liveDragging`); everything else assigns.
pub(crate) fn is_style_attr(name: &str) -> bool {
    matches!(
        name,
        "fontSize" | "fontFamily" | "fontLookup" | "locale" | "liveDragging"
    )
}

/// Named CSS colors to `uint` values (`TextParser` color conversion for
/// the two color-typed properties the corpus uses). Only consulted for
/// `color` / `backgroundColor`, so `String` properties that happen to
/// name a color keep their quotes.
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

/// `true` for the two color-typed properties the corpus converts.
pub(crate) fn is_color_prop(name: &str) -> bool {
    matches!(name, "color" | "backgroundColor")
}

/// Percentage dimensions (`width="100%"` → `percentWidth = 100.0`).
/// Returns the replacement (property, expression) or `None`.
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
/// trailing semicolon, like the reference) instead of `temp.id` +
/// `document`: non-visual `IMXMLObject` types (formatters, collections,
/// graphic elements). Pinned by package, matching the blessed corpus.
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
/// only (no `temp.id`, no `document`, no `initialized`): data-model
/// types like `GridColumn` (either namespace) and `Object`.
pub(crate) fn uses_bare_member(class: &str) -> bool {
    matches!(
        class.rsplit('.').next().unwrap_or_default(),
        "GridColumn" | "DataGridColumn" | "Object" | "Array"
    )
}

/// Classes whose default content is deferred through
/// `mxmlContentFactory` (`IDeferredContentOwner`: Application,
/// SkinnableContainer, Form, FormItem). Everything else with component
/// children assigns `mxmlContent` directly (Group).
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

/// Properties whose single-component value is still wrapped in an
/// array (`temp.helpContent = [Label1_c()]` for one child, while
/// `this.layout = BasicLayout1_c()` is not). Stand-in for the
/// backing-class property type (array-typed vs singular); pinned from
/// the corpus (`helpContent`, `columns`).
pub(crate) fn is_array_prop(name: &str) -> bool {
    matches!(name, "helpContent" | "columns" | "mxmlContent")
}

/// Destination type for function-form bindings, by destination property
/// name. Stand-in for `BindingExpression.getDestinationTypeName`
/// (needs backing types): the corpus only needs `text` → `String`,
/// `digitsType` → `uint`, `fractionalDigits` → `int`; anything else
/// assumes `String` (the common binding shape).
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

/// Unconditional import seed per MXML version. Ports `InterfaceCompiler`
/// (`StandardDefs.implicitImports` minus `flash.filters.*` for MXML ≥ 4
/// per SDK-16946 — `mx.filters.*` is added instead — plus
/// `getStandardMxmlImports()`).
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
