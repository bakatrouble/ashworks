//! Synthetic `ComponentInfo` for the AS3 golden snapshots.

use flex_mxml::r#gen::{ComponentInfo, ComponentModel, PropertyInfo};

const ATTR_NAMES: &[&str] = &[
    // `alpha` on `mx.core.UIComponent` (`DesignLayerTests.mxml`);
    // `creationPolicy` on `spark.components.SkinnableContainer`
    // (`DeferredInstantiationTests.mxml`); `displayPopUp` and the
    // `top` layout constraint on `spark.components.PopUpAnchor`
    // (`TitleWindowTests.mxml`); `enabled` on `mx.core.UIComponent`
    // (scroll bars, `ScrollBarTests.mxml`); `groupName` on
    // `spark.components.RadioButton` (`RadioButtonTests.mxml`);
    // `selected` on `spark.components.supportClasses.ToggleButtonBase`
    // (`ScrollBarTests.mxml` CheckBox) — the real harvest sees each
    // on the named class hierarchy.
    "alpha",
    "available",
    "backgroundColor",
    "baseline",
    "change",
    "className",
    "click",
    "club",
    "code",
    "color",
    "country",
    "creationComplete",
    "creationPolicy",
    "currencyISOCode",
    "currencySymbol",
    "data",
    "dataField",
    "dataProvider",
    "decimalSeparator",
    "description",
    "destination",
    "digitsType",
    "displayPopUp",
    "dragEnabled",
    "dragMoveEnabled",
    "dropEnabled",
    "enabled",
    "encoding",
    "errorText",
    "excludeFrom",
    "firstName",
    "fontFamily",
    "fontLookup",
    "fontSize",
    "fractionalDigits",
    // `spark.layouts.HorizontalLayout` layout properties
    // (`PanelControlBarTests.mxml`); the real harvest sees them on
    // the layout class.
    "gap",
    "groupName",
    "groupingPattern",
    "groupingSeparator",
    "headerText",
    "height",
    // Centered-layout properties on `mx.core.UIComponent`
    // (`BorderContainerTests.mxml` buttons); the real harvest sees
    // them on the base class.
    "horizontalCenter",
    "id",
    "includeIn",
    "initialize",
    "keywords",
    "label",
    "labelField",
    "lastName",
    "layout",
    "left",
    "liveDragging",
    "locale",
    "maximum",
    "method",
    "minimum",
    "moduleLoader.url",
    "msg.text",
    "name",
    "negativeCurrencyFormat",
    "number",
    "paddingBottom",
    "paddingLeft",
    "paddingRight",
    "paddingTop",
    "position",
    // `preliminaryWidth`/`preliminaryHeight` on
    // `spark.components.supportClasses.SkinnableComponent`
    // (`ImageTests.mxml`); the real harvest sees them on the base.
    "preliminaryHeight",
    "preliminaryWidth",
    "propertyName",
    "requireSelection",
    "required",
    "restrict",
    "retries",
    "right",
    "selected",
    "selectedIndex",
    "selectedItem",
    "sequenceLabel",
    "snapInterval",
    "source",
    "target",
    "testID",
    "testLabel.text",
    "testSWF",
    "text",
    "timeout",
    "title",
    "top",
    "trailingZeros",
    "url",
    "useGrouping",
    "value",
    "valueExpression",
    "verbose",
    "version",
    "verticalCenter",
    "visible",
    "waitEvent",
    "waitTarget",
    "width",
    "widthInChars",
    "x",
    "y",
];

/// Synthetic type table for the golden snapshots. It supplies the same
/// metadata the SWC harvest supplies in a real compile: `[Event(name,type)]`,
/// `[Style(format)]`, `[Inspectable(format)]`, `[PercentProxy]`,
/// `[DefaultProperty]`, `Array` property types and the IMXMLObject /
/// IUIComponent ancestor bits. Java citations for each rule are in
/// `flex-mxml/src/gen/names.rs`.
#[derive(Debug)]
pub struct GoldenModel;

impl ComponentModel for GoldenModel {
    fn class_exists(&self, _qname: &str) -> bool {
        true
    }

    fn component_info(&self, qname: &str) -> Option<ComponentInfo> {
        let mut info = ComponentInfo::default();
        // Event handler parameter types (`TypeTable.EventListHelper`).
        for (name, ty) in [
            ("click", "flash.events.MouseEvent"),
            ("creationComplete", "mx.events.FlexEvent"),
            ("initialize", "mx.events.FlexEvent"),
        ] {
            info.event_types.insert(name.into(), ty.into());
        }
        // Style names and color formats (`AbstractBuilder.getIsColor`).
        // Declared types follow the `[Style]` metadata (asdoc style
        // tables): `fontSize` is `Number`, `liveDragging` is
        // `Boolean`, the rest `String` — the typed
        // `TextParser.parseValue` dispatch consumes them.
        for (name, ty) in [
            ("fontFamily", "String"),
            ("fontSize", "Number"),
            ("fontLookup", "String"),
            ("locale", "String"),
            ("liveDragging", "Boolean"),
        ] {
            info.styles.insert(name.into(), Some(ty.into()));
        }
        for name in ["color", "backgroundColor"] {
            info.style_formats.insert(name.into(), Some("Color".into()));
        }
        // Percent proxies and Array-typed properties.
        for (name, proxy) in [("width", "percentWidth"), ("height", "percentHeight")] {
            info.properties.insert(
                name.into(),
                PropertyInfo {
                    type_name: Some("Number".into()),
                    writable: true,
                    percent_proxy: true,
                    percent_proxy_name: Some(proxy.into()),
                    ..Default::default()
                },
            );
        }
        for name in ["mxmlContent", "columns", "helpContent", "source"] {
            info.properties.insert(
                name.into(),
                PropertyInfo {
                    type_name: Some("Array".into()),
                    writable: true,
                    ..Default::default()
                },
            );
        }
        // `text` is `String` on every text-bearing component the harvest
        // sees (`spark/components/supportClasses/TextBase.as:527`
        // `set text(value:String)`); `BindingExpression.
        // getDestinationTypeName` reads it from the property type.
        // `FormItem.sequenceLabel` is String-typed
        // (`FormItem.as:321`): `sequenceLabel="1."` stays a quoted
        // string, never the number `1.0`.
        for (name, ty) in [
            ("digitsType", "uint"),
            ("fractionalDigits", "int"),
            ("text", "String"),
            ("sequenceLabel", "String"),
        ] {
            info.properties.insert(
                name.into(),
                PropertyInfo {
                    type_name: Some(ty.into()),
                    writable: true,
                    ..Default::default()
                },
            );
        }
        // Names that must not trip unknown-attribute validation.
        for name in ATTR_NAMES {
            info.methods.insert((*name).into());
        }
        let short = qname.rsplit('.').next().unwrap_or(qname);
        apply_ancestors(&mut info, qname, short);
        // `[Frame(factoryClass="mx.managers.SystemManager")]` on both
        // Application classes (`Application.as:169`, spark
        // `Application.as:159`) — the harvested census row.
        if matches!(
            qname,
            "mx.core.Application" | "spark.components.Application"
        ) {
            info.frame_factory_class = Some("mx.managers.SystemManager".to_string());
        }
        info.default_property = Some(
            if qname.contains("Application")
                || qname.contains("SkinnableContainer")
                || matches!(short, "Form" | "FormItem")
            {
                "mxmlContentFactory"
            } else {
                "mxmlContent"
            }
            .into(),
        );
        Some(info)
    }
}

/// Interface-ancestor census rows for `GoldenModel::component_info`.
fn apply_ancestors(info: &mut ComponentInfo, qname: &str, short: &str) {
    let imxml = qname.starts_with("fxg.views.")
        || qname.starts_with("mx.rpc.")
        || qname.starts_with("spark.primitives.")
        || qname.starts_with("spark.formatters.")
        || qname.starts_with("spark.collections.")
        || qname.starts_with("mx.collections.")
        || qname.starts_with("mx.graphics.");
    if imxml {
        info.ancestors.insert("mx.core.IMXMLObject".into());
    }
    // `mx.core.UIComponent` implements `IUIComponent`,
    // `IDeferredInstantiationUIComponent`, and `IFlexModule`
    // (`UIComponent.as:1436-1437`); layouts extend
    // `EventDispatcher`, never `UIComponent`.
    if !matches!(short, "GridColumn" | "DataGridColumn" | "Object" | "Array")
        && !qname.starts_with("spark.layouts.")
    {
        info.ancestors.insert("mx.core.IUIComponent".into());
        info.ancestors
            .insert("mx.core.IDeferredInstantiationUIComponent".into());
        info.ancestors.insert("mx.core.IFlexModule".into());
        // `UIComponent` implements `IAdvancedStyleClient`, which
        // extends `IStyleClient`, which extends
        // `ISimpleStyleClient` (`IAdvancedStyleClient.as:32`,
        // `IStyleClient.as:42`).
        info.ancestors.insert("mx.styles.ISimpleStyleClient".into());
    }
    // Halo containers implement `mx.core.IContainer`
    // (`mx.containers.Container`); the harvest supplies the
    // interface closure through the base chain.
    if qname == "mx.core.Application" || qname.starts_with("mx.containers.") {
        info.ancestors.insert("mx.core.IContainer".into());
    }
}
