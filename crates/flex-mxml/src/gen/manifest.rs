//! Built-in manifest: (namespace URI, local name) to AS3 class.

use crate::dom::Tag;
use crate::gen::PackageClassCheck;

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

pub(crate) fn component_class(tag: &Tag) -> Option<String> {
    let local = tag.local.as_str();
    match tag.namespace.as_str() {
        SPARK => Some(match local {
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
            // grid classes live one package deeper
            "GridColumn" => "spark.components.gridClasses.GridColumn".to_string(),
            _ => format!("spark.components.{local}"),
        }),
        MX | HALO | MXML_2006 => {
            if local == "Application" {
                return Some("mx.core.Application".to_string());
            }
            if local == "Module" {
                return Some("mx.modules.Module".to_string());
            }
            if local == "HTTPService" {
                return Some("mx.rpc.http.HTTPService".to_string());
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
                "ModuleLoader" => "mx.modules.ModuleLoader".to_string(),
                "DataGridColumn" => "mx.controls.dataGridClasses.DataGridColumn".to_string(),
                _ => format!("mx.controls.{local}"),
            })
        }
        _ => None,
    }
}

/// Class of a child component tag: the framework table, else a package-form
/// namespace (`<f:x0/>` under `fxg.views.*` → `fxg.views.x0`). Root and
/// base-class positions stay framework-only: a single-document gen cannot
/// prove a package-form base exists, so those keep the reference's
/// `Unable to locate specified base class` rejection.
pub(crate) fn child_component_class(
    tag: &Tag,
    check: Option<&PackageClassCheck>,
) -> Option<String> {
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
pub(crate) const EVENT_ATTRS: &[&str] = &[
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
