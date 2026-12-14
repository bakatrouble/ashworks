//! Built-in manifest: (namespace URI, local name) to AS3 class.

use crate::dom::Tag;
use crate::r#gen::PackageClassCheck;

const MXML_2009: &str = "http://ns.adobe.com/mxml/2009";
const MXML_2006: &str = "http://www.adobe.com/2006/mxml";
const SPARK: &str = "library://ns.adobe.com/flex/spark";
const MX: &str = "library://ns.adobe.com/flex/mx";
const HALO: &str = "library://ns.adobe.com/flex/halo";

/// The `mx:` library namespace (for synthetic tags built by codegen).
pub(crate) const MX_NS: &str = MX;

/// `fx:Object` (`parseObject` in full `Grammar.jj`) is not a component:
/// `<fx:Object a="1"/>` is an anonymous object literal. The spike parser
/// types it as a generic `Component` (no `Lang::Object` yet); the emitter
/// re-discovers it here so `fx:Object` still generates correctly.
pub(crate) fn is_object_literal(tag: &Tag) -> bool {
    tag.namespace == MXML_2009 && tag.local == "Object"
}

/// `spark.collections.*` (and `mx.collections.*`) take element
/// children as `source` items via the default property.
pub(crate) fn is_collection_class(class: &str) -> bool {
    matches!(
        class,
        "spark.collections.ArrayCollection"
            | "spark.collections.ArrayList"
            | "spark.collections.XMLListCollection"
            | "mx.collections.ArrayCollection"
            | "mx.collections.ArrayList"
            | "mx.collections.XMLListCollection"
    )
}

/// Component namespaces: tags here resolve via [`component_class`];
/// lowercase locals in these namespaces are property elements.
pub(crate) fn is_component_ns(tag: &Tag) -> bool {
    matches!(tag.namespace.as_str(), SPARK | MX | HALO | MXML_2006)
}

/// Effect classes by namespace (from `spark-manifest.xml` /
/// `mx-manifest.xml`): these live in `*.effects`, not in the component
/// packages, so the catch-alls below would mis-resolve them.
const SPARK_EFFECTS: &[&str] = &[
    "AddAction",
    "Animate",
    "AnimateColor",
    "AnimateFilter",
    "AnimateTransform",
    "AnimateTransform3D",
    "AnimateTransitionShader",
    "CallAction",
    "CrossFade",
    "Fade",
    "Move",
    "Move3D",
    "RemoveAction",
    "Resize",
    "Rotate",
    "Rotate3D",
    "Scale",
    "Scale3D",
    "SetAction",
    "Wipe",
];

const MX_EFFECTS: &[&str] = &[
    "AddChildAction",
    "AddItemAction",
    "AnimateProperty",
    "Blur",
    "DefaultListEffect",
    "DefaultTileListEffect",
    "Dissolve",
    "EffectTargetFilter",
    "Fade",
    "Glow",
    "Iris",
    "MaskEffect",
    "Move",
    "Parallel",
    "Pause",
    "RemoveChildAction",
    "RemoveItemAction",
    "Resize",
    "Rotate",
    "Sequence",
    "SetPropertyAction",
    "SetStyleAction",
    "SoundEffect",
    "UnconstrainItemAction",
    "WipeDown",
    "WipeLeft",
    "WipeRight",
    "WipeUp",
    "Zoom",
];

#[allow(clippy::too_many_lines, reason = "manifest lookup table by namespace")]
pub(crate) fn component_class(tag: &Tag) -> Option<String> {
    let local = tag.local.as_str();
    // The Flex-1 service sub-tags have no manifest lookup entries of
    // their own (`mx-manifest.xml` carries only the `*Operation`
    // lookupOnly classes): as generic components (the scanner's
    // Flex2-state downgrade, `MxmlScanner.java:285-296`) they are
    // unresolvable, never `mx.controls.<local>`.
    if matches!(tag.namespace.as_str(), SPARK | MX | HALO | MXML_2006)
        && matches!(local, "operation" | "method" | "arguments" | "request")
    {
        return None;
    }
    match tag.namespace.as_str() {
        SPARK => {
            // A few spark-namespace tags reuse mx classes
            // (`spark-manifest.xml` lookup entries).
            if let Some(class) = match local {
                "Parallel" => Some("mx.effects.Parallel"),
                "Sequence" => Some("mx.effects.Sequence"),
                "Transition" => Some("mx.states.Transition"),
                // `spark-manifest.xml:224` maps `s:State` to `mx.states.State`.
                "State" => Some("mx.states.State"),
                _ => None,
            } {
                return Some(class.to_string());
            }
            if SPARK_EFFECTS.contains(&local) {
                return Some(format!("spark.effects.{local}"));
            }
            Some(match local {
                // layouts
                "BasicLayout" | "VerticalLayout" | "HorizontalLayout" | "TileLayout" => {
                    format!("spark.layouts.{local}")
                }
                // primitives (fills and strokes live in `mx.graphics`, like
                // the reference's `mx.graphics.SolidColor` for `<s:SolidColor>`)
                "Rect" | "Ellipse" | "Line" | "Path" | "BitmapImage" | "Graphic" => {
                    format!("spark.primitives.{local}")
                }
                "SolidColor" | "SolidColorStroke" | "LinearGradient" | "RadialGradient"
                | "GradientEntry" => {
                    format!("mx.graphics.{local}")
                }
                // collections resolve to the mx implementation classes
                // (the reference emits `mx.collections.ArrayCollection`
                // for `<s:ArrayCollection>`)
                "ArrayCollection" | "ArrayList" | "XMLListCollection" => {
                    format!("mx.collections.{local}")
                }
                // formatters
                "CurrencyFormatter" | "NumberFormatter" | "DateFormatter" | "PhoneFormatter" => {
                    format!("spark.formatters.{local}")
                }
                // `spark-manifest.xml` lookup entry (item renderer base).
                "ItemRenderer" => "spark.components.supportClasses.ItemRenderer".to_string(),
                // `spark-manifest.xml:301-304`: MX renderer tags map to `mx.controls.*Classes`.
                "MXItemRenderer" => "mx.controls.listClasses.MXItemRenderer".to_string(),
                "MXTreeItemRenderer" => "mx.controls.treeClasses.MXTreeItemRenderer".to_string(),
                "MXDataGridItemRenderer" => {
                    "mx.controls.dataGridClasses.MXDataGridItemRenderer".to_string()
                }
                // `spark-manifest.xml`: `<component id="Skin"
                // className="spark.components.supportClasses:Skin">`. The
                // catch-all would mis-resolve it to a nonexistent
                // `spark.components.Skin`.
                "Skin" => "spark.components.supportClasses.Skin".to_string(),
                // grid classes live one package deeper
                "GridColumn" => "spark.components.gridClasses.GridColumn".to_string(),
                _ => format!("spark.components.{local}"),
            })
        }
        MX | HALO | MXML_2006 => {
            if local == "Application" {
                return Some("mx.core.Application".to_string());
            }
            if local == "Module" {
                return Some("mx.modules.Module".to_string());
            }
            if local == "HTTPService" {
                return Some("mx.rpc.http.mxml.HTTPService".to_string());
            }
            if local == "RemoteObject" {
                return Some("mx.rpc.remoting.mxml.RemoteObject".to_string());
            }
            if local == "WebService" {
                return Some("mx.rpc.soap.mxml.WebService".to_string());
            }
            // Namespace-shared classes the catch-all would mis-resolve
            // (`mx-manifest.xml` entries outside `mx.controls`).
            if let Some(class) = match local {
                "Transition" => Some("mx.states.Transition"),
                "Stroke" => Some("mx.graphics.Stroke"),
                // `mx-manifest.xml:30,33,132,140,141,143,153` maps the
                // legacy explicit-state tags to the `mx.states` package.
                "AddChild" => Some("mx.states.AddChild"),
                "AddItems" => Some("mx.states.AddItems"),
                "RemoveChild" => Some("mx.states.RemoveChild"),
                "SetEventHandler" => Some("mx.states.SetEventHandler"),
                "SetProperty" => Some("mx.states.SetProperty"),
                "SetStyle" => Some("mx.states.SetStyle"),
                "State" => Some("mx.states.State"),
                _ => None,
            } {
                return Some(class.to_string());
            }
            Some(match local {
                "VBox"
                | "HBox"
                | "Canvas"
                | "Panel"
                | "Form"
                | "Grid"
                | "Tile"
                | "ViewStack"
                | "TabNavigator"
                | "Accordion"
                | "ControlBar"
                | "ApplicationControlBar"
                | "DividedBox"
                | "HDividedBox"
                | "VDividedBox" => {
                    format!("mx.containers.{local}")
                }
                // effects live in mx.effects (mx-manifest.xml), not
                // mx.controls: the catch-all below would mis-resolve
                // them to unresolvable classes.
                _ if MX_EFFECTS.contains(&local) => {
                    format!("mx.effects.{local}")
                }
                "ModuleLoader" => "mx.modules.ModuleLoader".to_string(),
                "DataGridColumn" => "mx.controls.dataGridClasses.DataGridColumn".to_string(),
                _ => format!("mx.controls.{local}"),
            })
        }
        _ => None,
    }
}

/// Tag reconstructed for RPC service nodes (`Node::HttpService`,
/// `Node::RemoteObject`, `Node::WebService`), which carry attributes but
/// no `Tag`. The generator's `service_decl` and the driver's component
/// model collector use the same shape, so both resolve through this
/// manifest's `mx:` mapping.
#[must_use]
pub fn service_tag(local: &str, line: u32) -> Tag {
    Tag {
        prefix: "mx".to_string(),
        local: local.to_string(),
        namespace: MX.to_string(),
        line,
        col: 0,
    }
}

/// Tag reconstructed for a `State` node (`Node::State` carries attributes
/// but no `Tag`). The generator's explicit-state collector and the
/// driver's component-model collector use the same shape, so both
/// resolve through the manifest's `mx:` mapping to `mx.states.State`
/// (`mx-manifest.xml:153`, `spark-manifest.xml:224`).
#[must_use]
pub fn state_tag(line: u32) -> Tag {
    Tag {
        prefix: "mx".to_string(),
        local: "State".to_string(),
        namespace: MXML_2006.to_string(),
        line,
        col: 0,
    }
}

/// Operation class of an RPC service, from the SDK's `mx-manifest.xml`
/// (`RemoteObjectOperation`, `WebServiceOperation` lookup entries).
/// Shared by the factory emitter and the model collector.
#[must_use]
pub fn rpc_operation_class(service: &str) -> Option<&'static str> {
    match service {
        "mx.rpc.soap.mxml.WebService" => Some("mx.rpc.soap.mxml.Operation"),
        "mx.rpc.remoting.mxml.RemoteObject" => Some("mx.rpc.remoting.mxml.Operation"),
        _ => None,
    }
}

/// Resolve one component tag to its class, mirroring the generator's
/// own lookup (object literal and `Array` fallbacks first, then the
/// manifest plus package-form check). Shared with the driver side so
/// table keys match the classes the generator emits.
#[must_use]
/// Class of a child component tag: the framework table, else a package-form
/// namespace (`<f:x0/>` under `fxg.views.*` → `fxg.views.x0`). Root and
/// base-class positions stay framework-only: a single-document gen cannot
/// prove a package-form base exists, so those keep the reference's
pub fn resolve_tag_class(tag: &Tag, check: Option<&PackageClassCheck>) -> Option<String> {
    if is_object_literal(tag) {
        return Some("Object".to_string());
    }
    if tag.local == "Array" {
        return Some("Array".to_string());
    }
    child_component_class(tag, check)
}

/// `true` for a named-property child element (`<s:label>`, `<s:width>`):
/// a lowercase local in a component namespace. The emitter uses the same
/// predicate to split named properties from default content; validation
/// uses it to skip property elements when resolving component tags.
#[must_use]
pub fn is_named_property_tag(tag: &Tag) -> bool {
    tag.local.starts_with(|c: char| c.is_ascii_lowercase())
        && is_component_ns(tag)
        // The Flex-1 service sub-tags are never property elements: no
        // parent type declares them, and as downgraded generic
        // elements they resolve (and fail) as components.
        && !matches!(tag.local.as_str(), "operation" | "method" | "arguments" | "request")
}

/// `Unable to locate specified base class` rejection.
#[must_use]
pub fn child_component_class(tag: &Tag, check: Option<&PackageClassCheck>) -> Option<String> {
    component_class(tag).or_else(|| {
        let class = package_form_class(&tag.namespace, &tag.local)?;
        check.filter(|check| check.provides(&class))?;
        Some(class)
    })
}

/// A package-form namespace URI (`fxg.views.*`, `graphics.views.comps.*`)
/// names the ActionScript package directly, so `<f:x0>` under `fxg.views.*`
/// is class `fxg.views.x0` (a `.fxg` view or a `.as`/`.mxml` sibling). Same
/// rule as `flex-compiler-core`'s `package_of_namespace_uri`; real URIs
/// (`library://…`, `http://…`) are manifest-mapped elsewhere and yield `None`.
fn package_form_class(uri: &str, local: &str) -> Option<String> {
    let package = uri.strip_suffix(".*")?;
    if package.is_empty() || package.contains("://") || package.contains(['/', ' ', ':', '*']) {
        return None;
    }
    Some(format!("{package}.{local}"))
}
// Attribute classification: explicit event table, then property
// assignment. This ports the Java resolution order in
// `DeclarationHandler.invoke` (event first via
// `type.getEvent(localPart)`, then property / effect / style /
// dynamic): with no type table yet, `EVENT_ATTRS` membership stands in
// for `type.getEvent`, and every other attribute falls through to the
// `TextParser` type-directed property path (`value_expr` here).
// A paren-based `looks_like_code` fallback used to live here; it
// misclassified plain strings like `text="(ex. 123 Main Street)"` as
// handler bodies, so it was removed — never guess from the value.

/// Common Flex event names seen on MXML tags. Membership here is the
/// `type.getEvent(localPart)` stand-in: only these become
/// `addEventListener`. Everything else is a property assignment.
pub const EVENT_ATTRS: &[&str] = &[
    "click",
    "doubleClick",
    "change",
    "valueCommit",
    "itemClick",
    "itemDoubleClick",
    "creationComplete",
    "initialize",
    "preinitialize",
    "applicationComplete",
    "addedToStage",
    "removedFromStage",
    "show",
    "hide",
    "focusIn",
    "focusOut",
    "keyDown",
    "keyUp",
    "mouseDown",
    "mouseUp",
    "mouseOver",
    "mouseOut",
    "mouseMove",
    "dataChange",
    "updateComplete",
    "open",
    "close",
    "scroll",
    "resize",
    "move",
    "stateChange",
    "currentStateChange",
    "enterState",
    "exitState",
];

/// State-filter attributes are MXML-only (no backing property).
pub(crate) fn is_state_filter(name: &str) -> bool {
    matches!(name, "includeIn" | "excludeFrom")
}

/// State-companion pseudo-attributes of a state-specific node. Java
/// `AbstractBuilder.processStateAttributes` (AbstractBuilder.java:
/// 440-506) consumes both alongside `includeIn`/`excludeFrom`:
/// `itemCreationPolicy="immediate"` registers an early-init node and
/// `itemDestructionPolicy="auto"` marks the model transient; neither
/// is ever emitted as a property assignment.
pub(crate) fn is_state_companion(name: &str) -> bool {
    matches!(name, "itemCreationPolicy" | "itemDestructionPolicy")
}

/// `TextParser.isScopedName` / `analyzeScopedName` (TextParser.java:1133,1141):
/// a `name.state` attribute is state-specific when Java's
/// `String.split("\\.")` (trailing empty segments discarded) yields
/// exactly two parts — empty leading/interior segments survive
/// (`gen::values::text_parser`). `ComponentBuilder.ComponentAttributeHandler.invoke`
/// (ComponentBuilder.java:387-410) validates the state and routes the base
/// name through `DeclarationHandler.invoke` (DeclarationHandler.java:81-129).
pub(crate) fn analyze_scoped_name(name: &str) -> Option<(&str, &str)> {
    super::values::analyze_scoped_name(name)
}
