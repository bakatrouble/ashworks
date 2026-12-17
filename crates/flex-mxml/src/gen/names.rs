//! Naming decisions for the factory/descriptor emitters.
//!
//! The reference resolves every one of these from the backing type
//! (`ClassInfo`/`Type`), never from a name-keyed table. Each helper takes an
//! `Option<&ComponentInfo>`: with a model it applies the cited Java rule to
//! harvested metadata; without one it uses the Java default for "no type
//! information" — never a name-keyed guess.
//!
//! Harvesting lives in `flex-compiler-core::resolve::{abc_parse, abc_meta,
//! component_info}`: `[Event(name,type)]`, `[Inspectable(format)]`,
//! `[Style(format)]`, `[PercentProxy]`, `[IMXMLObject]`, `DefaultProperty`,
//! member types and the base/interface closure. Fixed lists (`is_mxml_2006`,
//! `implicit_imports`, `named_color`) have no type direction.
//!
//! Java: `DeclarationHandler.invoke`, `TextParser.parseValue`,
//! `AbstractBuilder.getIsColor/getPercentProxy`, `BindingExpression`,
//! `ValueInitializer`, `StandardDefs`, `ClassDef.vm`, `ClassDefLib.vm`.

use super::model::ComponentInfo;
/// MXML 2009 namespace: language version 4.
pub(crate) const MXML_2009: &str = "http://ns.adobe.com/mxml/2009";
/// MXML 2006 namespace: imports carry `flash.filters.*`.
pub(crate) const MXML_2006: &str = "http://www.adobe.com/2006/mxml";
/// FXG 2008 namespace (`MXMLNamespaces.java:30`); `AbstractBuilder.java:102-107` ignore flags.
pub(crate) const FXG_2008: &str = "http://ns.adobe.com/fxg/2008";

/// True for the MXML 2006 namespace (`mx:`-root documents).
pub(crate) fn is_mxml_2006(namespace: &str) -> bool {
    namespace == MXML_2006
}

/// Handler parameter type for event `name` (`DeclarationHandler.java:81-89`,
/// `EventHandler.java:57`): from `[Event(name,type)]` harvested into
/// `event_types`; absent `type` defaults to `flash.events.Event`
/// (`SymbolTable.java:71`, `TypeTable.java:848-866`).
pub(crate) fn event_type(name: &str, info: Option<&ComponentInfo>) -> String {
    if let Some(info) = info
        && let Some(ty) = info.event_types.get(name)
    {
        return ty.clone();
    }
    // Per-class `[Event(...)]` rows (e.g. `SetEventHandler.as:48`) arrive
    // through `event_types` above — no per-name override.
    "flash.events.Event".to_string()
}

/// Java assignability (`TypeTable.java:716-784`; `As3Class.java:436-484`):
/// identity, NOTYPE (`*`, `SymbolTable.java:56`) always-true
/// (`TypeTable.java:742`), or an ancestor/interface in the harvested
/// closure. The `Repeater` arm makes Java's non-assignability memo
/// (`TypeTable.java:737-740,777-781`) explicit: only `mx.core.Repeater`
/// (`StandardDefs.java:271`, colon form normalized to dotted) and its
/// subclasses pass. Without a type table only identity/NOTYPE are known.
#[must_use]
pub fn is_assignable_to(class: &str, info: Option<&ComponentInfo>, target: &str) -> bool {
    let target = target.trim();
    if target == "*" {
        return true;
    }
    let dotted = target.replace(':', ".");
    if dotted == "mx.core.Repeater"
        && class.replace(':', ".") != dotted
        && !info.is_some_and(|info| info.ancestors.contains(&dotted))
    {
        return false;
    }
    class == target
        || class.replace(':', ".") == dotted
        || info
            .is_some_and(|info| info.ancestors.contains(target) || info.ancestors.contains(&dotted))
}

/// Java subclass test (`TypeTable.java:684-714`; `As3Class.java:410-420`):
/// unlike assignability, NOTYPE (`*`) is never a supertype.
#[must_use]
pub fn is_subclass_of(class: &str, info: Option<&ComponentInfo>, target: &str) -> bool {
    if target.trim() == "*" {
        return false;
    }
    is_assignable_to(class, info, target)
}

/// Explicit import for the event type (`Model.java:600`).
pub(crate) fn event_import(name: &str, info: Option<&ComponentInfo>) -> String {
    event_type(name, info)
}

/// Whether an attribute is emitted through `setStyle` (Spark factory
/// bodies) or `stylesFactory` (Halo descriptors) instead of plain
/// assignment.
///
/// Java: `DeclarationHandler.invoke`
/// (`flex2/compiler/mxml/lang/DeclarationHandler.java:81-129`) resolves an
/// attribute event-first, then property, then effect, then **style** via
/// `type.getStyle(localPart)` (`StyleInitializer.java:68` emits `setStyle`).
/// The caller has already handled events/effects; the model check therefore
/// excludes properties too. `ComponentInfo.styles` is harvested from
/// `[Style(name=...)]` (`abc_parse.rs`).
pub(crate) fn is_style_attr(name: &str, info: Option<&ComponentInfo>) -> bool {
    match info {
        Some(info) => {
            info.styles.contains_key(name)
                && !info.properties.contains_key(name)
                && !info.effects.contains(name)
        }
        // Without a type table `type.getStyle(name)` cannot resolve:
        // `DeclarationHandler.java:108-112` only emits a style when the
        // lookup succeeds, so no name is a style here.
        None => false,
    }
}

/// Named CSS colors to `uint` values. Java: `TextParser.parseUInt`/`parseNumber`
/// call `Descriptor.convertColorName` only when `FlagConvertColorNames` is set
/// (`flex2/compiler/mxml/lang/TextParser.java:628-630,661-663,878`), and that
/// flag is set by `AbstractBuilder.getIsColor` from
/// `[Inspectable(format="Color")]` (properties) or `[Style(format="Color")]`
/// (styles) (`AbstractBuilder.java:511-523,688-692`, used at `:369,:649`).
/// Both formats are harvested and consulted by `is_color_prop`; `named_color`
/// is the fixed CSS list (`Descriptor.convertColorName`), no type direction.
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

/// Whether `name` is a color-typed property or style: Java
/// `getIsColor` tests `[Inspectable(format="Color")]` /
/// `[Style(format="Color")]` (`AbstractBuilder.java:511-523,688-692`).
pub(crate) fn is_color_prop(name: &str, info: Option<&ComponentInfo>) -> bool {
    match info {
        Some(info) => {
            info.properties
                .get(name)
                .and_then(|p| p.format.as_deref())
                .is_some_and(|f| f == "Color")
                || info
                    .style_formats
                    .get(name)
                    .and_then(Option::as_deref)
                    .is_some_and(|f| f == "Color")
        }
        // `[Inspectable(format)]`/`[Style(format)]` live on the type
        // (`AbstractBuilder.java:511-523,688-692`); without one nothing is
        // known to be a color.
        None => false,
    }
}

/// Percentage dimensions (`width="100%"` → `percentWidth = 100.0`).
/// Returns the replacement (property, expression) or `None`.
///
/// General rule: `TextParser.parseValue` converts `%` only for number/int/uint
/// properties with `FlagAllowPercentages` (`TextParser.java:386-427,839-841`),
/// and `AbstractBuilder.processPropertyText` sets that flag and swaps to the
/// proxy property via `getPercentProxy` (`AbstractBuilder.java:367-383,528-551`),
/// whose name is `[PercentProxy]`'s positional value
/// (`TypeTable.PropertyHelper.getPercentProxy`, `TypeTable.java:1212-1226`).
/// The proxy name is harvested into `ComponentInfo.properties[].percent_proxy_name`.
pub(crate) fn percent_prop(
    name: &str,
    value: &str,
    info: Option<&ComponentInfo>,
) -> Option<(String, String)> {
    // `getPercentProxy` is metadata-driven (`AbstractBuilder.java:528-551`):
    // without a type table no property is known to accept percentages.
    let info = info?;
    let target = info
        .properties
        .get(name)
        .filter(|p| p.percent_proxy)
        .and_then(|p| p.percent_proxy_name.as_deref())?
        .to_string();
    // `TextParser.parsePercentage` shape (unsigned digits with an
    // optional fractional part) via the shared `values` port.
    let n = super::values::parse_percentage(value)?;
    let expr = if n.fract() == 0.0 {
        format!("{n:.1}")
    } else {
        n.to_string()
    };
    Some((target, expr))
}

/// Whether id wiring is `initialized(this, id)` (no trailing semicolon)
/// instead of `temp.id` + `document`.
///
/// Java: `ValueInitializer.generateBody`
/// (`flex2/compiler/mxml/rep/init/ValueInitializer.java:602-607` and
/// `:1007-1008`) emits `initialized(this, id)` iff
/// `self.getType().isAssignableTo(INTERFACE_IMXMLOBJECT)` or the class has
/// `[IMXMLObject]` metadata (`StandardDefs.java:205,357`; metadata half:
/// `TypeTable.hasMetadata(name, true)`, `TypeTable.java:596-603`). Both
/// halves are harvested (`ancestors`; `imxmlobject` unions the chain).
pub(crate) fn uses_initialized(info: Option<&ComponentInfo>) -> bool {
    match info {
        Some(info) => info.imxmlobject || info.ancestors.contains("mx.core.IMXMLObject"),
        // `ValueInitializer.java:602-607`: publish only for a known
        // IMXMLObject assignability or metadata hit; neither is available
        // without a type table.
        None => false,
    }
}

/// Classes whose default content is deferred through `mxmlContentFactory`
/// rather than assigned to `mxmlContent` directly.
///
/// General rule: the class's `[DefaultProperty]` metadata names the target —
/// `spark/components/SkinnableContainer.as:231` declares
/// `[DefaultProperty("mxmlContentFactory")]` while `spark/components/Group.as:141`
/// declares `[DefaultProperty("mxmlContent")]` (Java reads this through
/// `InterfaceCompiler`/`StandardDefs.PROP_*`; the port already consumes the
/// harvested value in `gen/validate.rs:161`). With a model the check is the
/// harvested `ComponentInfo.default_property`.
pub(crate) fn uses_content_factory(info: Option<&ComponentInfo>) -> bool {
    match info {
        Some(info) => info.default_property.as_deref() == Some("mxmlContentFactory"),
        // `[DefaultProperty]` is read from the type (`SkinnableContainer.as:231`,
        // `Group.as:141`); without it the default is not a deferred factory.
        None => false,
    }
}

/// Properties whose single-component value is still wrapped in an array.
///
/// General rule: `TextParser.parseValue` builds an array when the property
/// type is `Array` (`flex2/compiler/mxml/lang/TextParser.java:437-441`;
/// `frameworks/projects/spark/src/spark/components/FormItem.as:197-200`
/// types `helpContent` as `Array`). With a model the check is the harvested
/// `ComponentInfo.properties[name].type_name == "Array"`.
pub(crate) fn is_array_prop(name: &str, info: Option<&ComponentInfo>) -> bool {
    match info {
        Some(info) => {
            info.properties
                .get(name)
                .and_then(|p| p.type_name.as_deref())
                == Some("Array")
        }
        // The `Array` decision is the property's declared type
        // (`TextParser.java:437-441`); without it the value is singular.
        None => false,
    }
}

/// Destination type name for function-form bindings.
///
/// General rule: `BindingExpression.getDestinationTypeName` returns
/// `destination.getType().getProperty(destinationProperty).getType()` (or the
/// style/destination type) dotted (`flex2/compiler/mxml/rep/BindingExpression.java:573-618`,
/// used in `ClassDefLib.vm:453-489`). With a model the type is the harvested
/// property/style type; the caller resolves the destination object's
/// `ComponentInfo` from the binding path.
#[must_use]
pub fn binding_dest_type(dest_prop: &str, info: Option<&ComponentInfo>) -> String {
    if let Some(info) = info {
        if let Some(ty) = info
            .properties
            .get(dest_prop)
            .and_then(|p| p.type_name.as_deref())
        {
            return ty.to_string();
        }
        if let Some(Some(ty)) = info.styles.get(dest_prop) {
            return ty.clone();
        }
        // Untyped/absent: Java leaves `type` null → NOTYPE
        // (`BindingExpression.java:611-618`) — never a `String` guess.
    }
    // Java's general no-type result (`BindingExpression.java:611`).
    "*".to_string()
}

/// `true` when a binding source takes the 5-argument
/// `new Binding(this, null, null, "dest", "source")` form: reference
/// (`ClassDefLib.vm`) uses it when the source is a public property of
/// the document (a bare identifier); dotted chains take the function
/// form.
pub(crate) fn is_simple_document_source(source: &str) -> bool {
    let t = source.trim();
    !t.is_empty()
        && t.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
        && t.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_' || c == '$')
}

/// AIR-only implicit import seeds
/// (`StandardDefs.airOnlyImplicitImports`, `StandardDefs.java:523-531`),
/// added by `InterfaceCompiler` when compiling against `airglobal.swc`
/// (`InterfaceCompiler.java:742,760`).
const AIR_ONLY_IMPORTS: &[&str] = &[
    "flash.data.*",
    "flash.desktop.*",
    "flash.filesystem.*",
    "flash.html.*",
    "flash.html.script.*",
];

/// Unconditional import seed per MXML version — a genuine fixed list in
/// Java (`StandardDefs.java:429-449,554-575`; `InterfaceCompiler.java:765`).
/// MXML ≥ 4 swaps `flash.filters.*` for `mx.filters.*`; no type direction.
/// When `compiling_for_air` the AIR-only seeds join the list
/// (`InterfaceCompiler.java:742,760`); the merged list stays sorted
/// (DocumentInfo import order), matching the reference's generated
/// interface imports.
#[must_use]
pub(crate) fn implicit_imports(is_2006: bool, compiling_for_air: bool) -> Vec<&'static str> {
    let base: &[&str] = if is_2006 {
        IMPLICIT_IMPORTS_2006
    } else {
        IMPLICIT_IMPORTS_2009
    };
    if !compiling_for_air {
        return base.to_vec();
    }
    let mut out: Vec<&'static str> = base.to_vec();
    out.extend(AIR_ONLY_IMPORTS.iter().copied());
    out.sort_unstable();
    out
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
