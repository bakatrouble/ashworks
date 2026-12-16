//! Synthetic `ComponentInfo` for the AS3 golden snapshots.

use flex_mxml::r#gen::{ComponentInfo, ComponentModel, PropertyInfo};

use super::custom_rows::apply_custom_rows;

const ATTR_NAMES: &[&str] = &[
    // `alpha`/`enabled` on `mx.core.UIComponent`; `creationPolicy` on
    // `spark.components.SkinnableContainer`; `displayPopUp`/`top` on
    // `spark.components.PopUpAnchor`; `groupName`, `selected` — harvest rows.
    "alpha",
    // `spark.filters.DropShadowFilter.angle`/`distance` setters
    // (`DropShadowFilter.as:207,266`); spark `RectangularDropShadow`
    // `angle`/`distance` (`RectangularDropShadow.as:157,231`).
    "angle",
    // `mx.olap.OLAPMeasure.aggregator` (`OLAPMeasure.as:131`) and
    // `mx.olap.OLAPLevel.attributeName` (`OLAPLevel.as:236`).
    "aggregator",
    "attributeName",
    "available",
    "backgroundColor",
    "baseline",
    // `GraphicElement.blendMode` setter (`GraphicElement.as:530`).
    "blendMode",
    // Layout constraint on `spark.core.SpriteVisualElement` and
    // `spark.primitives.supportClasses.GraphicElement` (`bottom`,
    // `GraphicElement.as:589`); Rect corner radii setters
    // (`bottomLeftRadiusX` `Rect.as:106`, `bottomRightRadiusX` `:176`).
    "bottom",
    "bottomLeftRadiusX",
    "bottomRightRadiusX",
    // `BaseDimensionFilter.blurX`/`blurY`/`knockout` setters
    // (`BaseDimensionFilter.as:76,112,146`); spark `RectangularDropShadow.blurX`/`blurY`.
    "blurX",
    "blurY",
    // `mx.charts.CategoryAxis.categoryField` (`CategoryAxis.as:242`).
    "categoryField",
    "change",
    "className",
    "click",
    "club",
    "code",
    // `complete` event on `mx.olap.OLAPCube` (`OLAPCube.as:61`).
    "complete",
    "color",
    "country",
    "creationComplete",
    "creationPolicy",
    "currencyISOCode",
    "currencySymbol",
    "data",
    "dataField",
    "dataProvider",
    // `spark.formatters.DateTimeFormatter` setters (`DateTimeFormatter.as:388,469,614`).
    "dateStyle",
    "dateTimePattern",
    "decimalSeparator",
    "description",
    "destination",
    "digitsType",
    "distance",
    "displayPopUp",
    "dragEnabled",
    "dragMoveEnabled",
    "dropEnabled",
    // `spark.effects.animation.Animation.duration` (`Animation.as:310`).
    "duration",
    "enabled",
    // `editable` on `mx.controls.DataGrid` (`DataGrid.as:1488`) and
    // `focusEnabled` on `mx.core.UIComponent` (`UIComponent.as:5007`)
    // — the real harvest sees each on the named class
    // (`MXItemRendererTests.mxml`).
    "editable",
    "encoding",
    "errorText",
    "excludeFrom",
    // `mx.collections.Sort.fields` setter (`mx/collections/Sort.as:309`).
    "fields",
    "firstName",
    // `mx.graphics.RadialGradient.focalPointRatio` (`RadialGradient.as:215`).
    "focalPointRatio",
    "focusEnabled",
    "fontFamily",
    "fontLookup",
    "fontSize",
    "fractionalDigits",
    // `mx.charts.series.PieSeries.field` (`PieSeries.as:693`).
    "field",
    // `spark.layouts.HorizontalLayout` layout properties.
    "gap",
    "groupName",
    "groupingPattern",
    "groupingSeparator",
    // `mx.olap.OLAPHierarchy.hasAll` (`OLAPHierarchy.as:140`).
    "hasAll",
    // `UIComponent.hasFocusableChildren` setter (`UIComponent.as:5069`).
    "hasFocusableChildren",
    "headerText",
    "height",
    // `RichEditableText.heightInLines` setter (`RichEditableText.as:1593`).
    "heightInLines",
    // `VerticalLayout.horizontalAlign` setter (`VerticalLayout.as:340`).
    "horizontalAlign",
    // Centered-layout properties on `mx.core.UIComponent`.
    "horizontalCenter",
    "id",
    "includeIn",
    "initialize",
    "keywords",
    "knockout",
    "label",
    "labelField",
    "lastName",
    "layout",
    "left",
    // `RichEditableText.lineBreak` setter (`RichEditableText.as:1670`).
    "lineBreak",
    "liveDragging",
    "locale",
    // `Scroller.measuredSizeIncludesScrollBars` setter (`Scroller.as:1213`).
    "measuredSizeIncludesScrollBars",
    // `TextBase.maxDisplayedLines` setter (`TextBase.as:439`).
    "maxDisplayedLines",
    "maximum",
    // `GraphicElement.mask` setter (`GraphicElement.as:1181`).
    "mask",
    // `mx.core.UIComponent` min/max size setters (`UIComponent.as:5479,5535,5597,5660`).
    "maxHeight",
    "maxWidth",
    "method",
    "minHeight",
    // `Scroller.minViewportInset` (`Scroller.as:1135`).
    "minViewportInset",
    "minWidth",
    "minimum",
    // `SolidColorStroke.miterLimit` (`SolidColorStroke.as:334`);
    // `RichEditableText.multiline` (`RichEditableText.as:1744`).
    "miterLimit",
    "moduleLoader.url",
    "msg.text",
    "multiline",
    "name",
    "negativeCurrencyFormat",
    "number",
    "paddingBottom",
    "paddingLeft",
    "paddingRight",
    "paddingTop",
    "position",
    // `preliminaryWidth`/`preliminaryHeight` on `SkinnableComponent`.
    "preliminaryHeight",
    "preliminaryWidth",
    // `spark.effects.animation.MotionPath.property` (`MotionPath.as:106`).
    "property",
    "propertyName",
    // `Rect.radiusX`/`radiusY` accessors (`Rect.as:242-247,278-283`).
    // `GradientEntry.ratio` setter (`GradientEntry.as:192`).
    "ratio",
    "radiusX",
    "radiusY",
    // `GradientBase.rotation` setter (`GradientBase.as:366`).
    "rotation",
    "requireSelection",
    "required",
    "restrict",
    "retries",
    "right",
    // `RichEditableText.selectable` setter (`RichEditableText.as:1824`).
    "selectable",
    "selected",
    "selectedIndex",
    "selectedItem",
    "sequenceLabel",
    // `SolidColorStroke.scaleMode` setter (`SolidColorStroke.as:427`).
    "scaleMode",
    "snapInterval",
    "source",
    "target",
    "testID",
    "testLabel.text",
    "testSWF",
    "text",
    // `mx.effects.Effect.targets` setter (`Effect.as:919`).
    "targets",
    "timeStyle",
    "timeout",
    "top",
    "title",
    "top",
    // `Rect.topLeftRadiusX`/`topRightRadiusX` setters
    // (`Rect.as:318,388`; graphite tab/spinner skins).
    "topLeftRadiusX",
    "topRightRadiusX",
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
    // `mx.graphics.SolidColorStroke.weight` setter (`SolidColorStroke.as:467`).
    "weight",
    "width",
    "widthInChars",
    "x",
    // Transform endpoints: `spark.effects.Move` (`Move.as:146-239`),
    // `spark.primitives.Line` setters (`Line.as:102,139,176,213`).
    "xField",
    "xFrom",
    "xTo",
    "y",
    // `mx.charts.series.ColumnSeries.yField` setter
    // (`ColumnSeries.as:1036`) and `BarSeries.xField` (`BarSeries.as:1009`).
    "yField",
    "yFrom",
    "yTo",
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
            // `[Event(name="complete", type="mx.events.CubeEvent")]`
            // on `mx.olap.OLAPCube` (`OLAPCube.as:61`).
            ("complete", "mx.events.CubeEvent"),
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
            // `[Style(name="fontWeight", type="String", …)]`
            // (`BasicInheritingTextStyles.as:273`; arcade `PanelSkin` Label).
            ("fontWeight", "String"),
            ("fontSize", "Number"),
            ("fontLookup", "String"),
            ("locale", "String"),
            ("liveDragging", "Boolean"),
            // `[Style(name="textAlign", type="String", …)]`
            // (`BasicInheritingTextStyles.as:484`; graphite
            // `TextInputSkin.mxml` `RichEditableText`).
            ("textAlign", "String"),
            // `[Style(name="verticalAlign", type="String", …)]`
            // (`BasicNonInheritingTextStyles.as:120`; skins' `Label`).
            ("verticalAlign", "String"),
        ] {
            info.styles.insert(name.into(), Some(ty.into()));
        }
        for name in ["color", "backgroundColor"] {
            info.style_formats.insert(name.into(), Some("Color".into()));
        }
        // `spark.components.Label.color` is a style
        // (`BasicInheritingTextStyles.as:93`, at Label.as:63) — the
        // harvest sees it on Label, not `spark.primitives.SolidColor`.
        if qname == "spark.components.Label" {
            info.styles.insert("color".into(), Some("uint".into()));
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
        // `columns` is scoped to DataGrid in `custom_rows` (a blanket
        // row would wrongly suppress `spark-datagrid`'s Group-root id).
        for name in ["mxmlContent", "helpContent", "source"] {
            info.properties.insert(
                name.into(),
                PropertyInfo {
                    type_name: Some("Array".into()),
                    writable: true,
                    ..Default::default()
                },
            );
        }
        apply_custom_rows(&mut info, qname);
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
                // `NavigatorContent.as:77` extends `SkinnableContainer`,
                // inheriting its `[DefaultProperty("mxmlContentFactory")]`
                // (`SkinnableContainer.as:231`).
                || matches!(short, "Form" | "FormItem" | "NavigatorContent")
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
