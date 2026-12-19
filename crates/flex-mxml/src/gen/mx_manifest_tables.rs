//! Mx-manifest lookup families outside the component packages.
//!
//! Companion to `manifest_tables.rs` (spark rows), split for the
//! layout line cap (second half in `mx_manifest_tables2.rs`). Every
//! entry is a `(namespace, id) -> class` row from the binary SDK
//! `frameworks/mx-manifest.xml`, the table Java's `ManifestParser`
//! loads for `CompilerAPI.getNameMappings`; the catch-all in
//! `manifest.rs` (`mx.controls.*`) would mis-resolve these locals
//! to nonexistent classes.
//!
//! Generated from the SDK XML (2026-12-15 audit, FLEX-30): each const
//! groups the ids whose manifest class is `<package>.<id>`; ids whose
//! class suffix differs (`HTTPOperation`, `*Operation`) are explicit
//! arms. The duplicate `UIComponent` row maps to the same class both
//! times.

const MX_FLASH_DISPLAY: &[&str] = &["Sprite"];
const MX_FLASH_FILTERS: &[&str] = &[
    "BevelFilter",
    "BlurFilter",
    "ColorMatrixFilter",
    "ConvolutionFilter",
    "DisplacementMapFilter",
    "DropShadowFilter",
    "GlowFilter",
    "GradientBevelFilter",
    "GradientGlowFilter",
];
const MX_FLASH_GEOM: &[&str] = &["ColorTransform", "Matrix", "Matrix3D", "Point"];
const MX_MX_CHARTS: &[&str] = &[
    "AreaChart",
    "AxisRenderer",
    "BarChart",
    "BubbleChart",
    "CandlestickChart",
    "CategoryAxis",
    "ColumnChart",
    "DateTimeAxis",
    "GridLines",
    "HLOCChart",
    "Legend",
    "LegendItem",
    "LineChart",
    "LinearAxis",
    "LogAxis",
    "PieChart",
    "PlotChart",
];
const MX_MX_CHARTS_CHARTCLASSES: &[&str] = &[
    "CartesianChart",
    "CartesianDataCanvas",
    "ChartBase",
    "PolarChart",
    "PolarDataCanvas",
];
const MX_MX_CHARTS_EFFECTS: &[&str] = &[
    "SeriesEffect",
    "SeriesInterpolate",
    "SeriesSlide",
    "SeriesZoom",
];
const MX_MX_CHARTS_RENDERERS: &[&str] = &[
    "AreaRenderer",
    "BoxItemRenderer",
    "CandlestickItemRenderer",
    "CircleItemRenderer",
    "CrossItemRenderer",
    "DiamondItemRenderer",
    "HLOCItemRenderer",
    "LineRenderer",
    "ShadowBoxItemRenderer",
    "ShadowLineRenderer",
    "TriangleItemRenderer",
    "WedgeItemRenderer",
];
const MX_MX_CHARTS_SERIES: &[&str] = &[
    "AreaSeries",
    "AreaSet",
    "BarSeries",
    "BarSet",
    "BubbleSeries",
    "CandlestickSeries",
    "ColumnSeries",
    "ColumnSet",
    "HLOCSeries",
    "LineSeries",
    "PieSeries",
    "PlotSeries",
];
const MX_MX_COLLECTIONS: &[&str] = &[
    "ArrayCollection",
    "ArrayList",
    "AsyncListView",
    "Grouping",
    "GroupingCollection",
    "GroupingCollection2",
    "GroupingField",
    "HierarchicalCollectionView",
    "HierarchicalData",
    "ListCollectionView",
    "Sort",
    "SortField",
    "SummaryField",
    "SummaryField2",
    "SummaryRow",
    "XMLListCollection",
];
const MX_MX_CONTAINERS: &[&str] = &[
    "Accordion",
    "ApplicationControlBar",
    "Box",
    "Canvas",
    "ControlBar",
    "DividedBox",
    "Form",
    "FormHeading",
    "FormItem",
    "Grid",
    "GridItem",
    "GridRow",
    "HBox",
    "HDividedBox",
    "Panel",
    "TabNavigator",
    "Tile",
    "TitleWindow",
    "VBox",
    "VDividedBox",
    "ViewStack",
];
const MX_MX_CONTAINERS_ACCORDIONCLASSES: &[&str] = &["AccordionHeader"];
const MX_MX_CONTAINERS_UTILITYCLASSES: &[&str] = &["ConstraintColumn", "ConstraintRow"];
const MX_MX_CONTROLS: &[&str] = &[
    "AdvancedDataGrid",
    "Alert",
    "Button",
    "ButtonBar",
    "CalendarLayout",
    "CheckBox",
    "ColorPicker",
    "ComboBox",
    "DataGrid",
    "DateChooser",
    "DateField",
    "FileSystemComboBox",
    "FileSystemDataGrid",
    "FileSystemHistoryButton",
    "FileSystemList",
    "FileSystemTree",
    "FlexNativeMenu",
    "FormItemLabel",
    "HRule",
    "HScrollBar",
    "HSlider",
    "HTML",
    "HorizontalList",
    "Image",
    "Label",
    "LinkBar",
    "LinkButton",
    "List",
    "Menu",
    "MenuBar",
    "NumericStepper",
    "OLAPDataGrid",
    "PopUpButton",
    "PopUpMenuButton",
    "ProgressBar",
    "RadioButton",
    "RadioButtonGroup",
    "RichTextEditor",
    "SWFLoader",
    "Spacer",
    "TabBar",
    "Text",
    "TextArea",
    "TextInput",
    "TileList",
    "ToggleButtonBar",
    "ToolTip",
    "Tree",
    "VRule",
    "VScrollBar",
    "VSlider",
    "VideoDisplay",
];
const MX_MX_CONTROLS_ADVANCEDDATAGRIDCLASSES: &[&str] = &[
    "AdvancedDataGridBaseSelectionData",
    "AdvancedDataGridBaseSelectionPending",
    "AdvancedDataGridColumn",
    "AdvancedDataGridColumnGroup",
    "AdvancedDataGridGroupItemRenderer",
    "AdvancedDataGridHeaderRenderer",
    "AdvancedDataGridItemRenderer",
    "AdvancedDataGridRendererProvider",
    "AdvancedDataGridSortItemRenderer",
    "SortInfo",
];
const MX_MX_CONTROLS_ALERTCLASSES: &[&str] = &["AlertForm"];
const MX_MX_CONTROLS_BUTTONBARCLASSES: &[&str] = &["ButtonBarButton"];
const MX_MX_CONTROLS_COLORPICKERCLASSES: &[&str] = &["SwatchPanel"];
const MX_MX_CONTROLS_DATAGRIDCLASSES: &[&str] = &["DataGridColumn", "DataGridItemRenderer"];
const MX_MX_CONTROLS_LISTCLASSES: &[&str] = &[
    "AdvancedListBase",
    "ListBase",
    "ListItemRenderer",
    "TileListItemRenderer",
];
const MX_MX_CONTROLS_MENUCLASSES: &[&str] = &["MenuBarItem", "MenuItemRenderer"];
const MX_MX_CONTROLS_OLAPDATAGRIDCLASSES: &[&str] = &[
    "OLAPDataGridHeaderRendererProvider",
    "OLAPDataGridItemRendererProvider",
];
const MX_MX_CONTROLS_RICHTEXTEDITORCLASSES: &[&str] = &["ToolBar"];
const MX_MX_CONTROLS_SCROLLCLASSES: &[&str] = &["ScrollBar"];

#[allow(
    clippy::wildcard_imports,
    reason = "manifest consts share one namespace; the lint fires only in the non-test compilation, so #[expect] would be unfulfilled under --all-targets"
)]
use super::mx_manifest_tables2::*;

/// Mx-namespace families: every `mx-manifest.xml` row not resolved by the earlier arms in `manifest.rs` (collections, formatters, validators, containers, graphics, charts, messaging/rpc, OLAP classes).
#[expect(
    clippy::cognitive_complexity,
    reason = "manifest lookup table by namespace"
)]
pub(crate) fn mx_family_class(local: &str) -> Option<String> {
    match local {
        "HTTPOperation" => Some("mx.rpc.http.Operation".to_string()),
        "RemoteObjectOperation" => Some("mx.rpc.remoting.mxml.Operation".to_string()),
        "WebServiceOperation" => Some("mx.rpc.soap.mxml.Operation".to_string()),
        _ if MX_FLASH_DISPLAY.contains(&local) => Some(format!("flash.display.{local}")),
        _ if MX_FLASH_FILTERS.contains(&local) => Some(format!("flash.filters.{local}")),
        _ if MX_FLASH_GEOM.contains(&local) => Some(format!("flash.geom.{local}")),
        _ if MX_MX_CHARTS.contains(&local) => Some(format!("mx.charts.{local}")),
        _ if MX_MX_CHARTS_CHARTCLASSES.contains(&local) => {
            Some(format!("mx.charts.chartClasses.{local}"))
        }
        _ if MX_MX_CHARTS_EFFECTS.contains(&local) => Some(format!("mx.charts.effects.{local}")),
        _ if MX_MX_CHARTS_RENDERERS.contains(&local) => {
            Some(format!("mx.charts.renderers.{local}"))
        }
        _ if MX_MX_CHARTS_SERIES.contains(&local) => Some(format!("mx.charts.series.{local}")),
        _ if MX_MX_COLLECTIONS.contains(&local) => Some(format!("mx.collections.{local}")),
        _ if MX_MX_CONTAINERS.contains(&local) => Some(format!("mx.containers.{local}")),
        _ if MX_MX_CONTAINERS_ACCORDIONCLASSES.contains(&local) => {
            Some(format!("mx.containers.accordionClasses.{local}"))
        }
        _ if MX_MX_CONTAINERS_UTILITYCLASSES.contains(&local) => {
            Some(format!("mx.containers.utilityClasses.{local}"))
        }
        _ if MX_MX_CONTROLS.contains(&local) => Some(format!("mx.controls.{local}")),
        _ if MX_MX_CONTROLS_ADVANCEDDATAGRIDCLASSES.contains(&local) => {
            Some(format!("mx.controls.advancedDataGridClasses.{local}"))
        }
        _ if MX_MX_CONTROLS_ALERTCLASSES.contains(&local) => {
            Some(format!("mx.controls.alertClasses.{local}"))
        }
        _ if MX_MX_CONTROLS_BUTTONBARCLASSES.contains(&local) => {
            Some(format!("mx.controls.buttonBarClasses.{local}"))
        }
        _ if MX_MX_CONTROLS_COLORPICKERCLASSES.contains(&local) => {
            Some(format!("mx.controls.colorPickerClasses.{local}"))
        }
        _ if MX_MX_CONTROLS_DATAGRIDCLASSES.contains(&local) => {
            Some(format!("mx.controls.dataGridClasses.{local}"))
        }
        _ if MX_MX_CONTROLS_LISTCLASSES.contains(&local) => {
            Some(format!("mx.controls.listClasses.{local}"))
        }
        _ if MX_MX_CONTROLS_MENUCLASSES.contains(&local) => {
            Some(format!("mx.controls.menuClasses.{local}"))
        }
        _ if MX_MX_CONTROLS_OLAPDATAGRIDCLASSES.contains(&local) => {
            Some(format!("mx.controls.olapDataGridClasses.{local}"))
        }
        _ if MX_MX_CONTROLS_RICHTEXTEDITORCLASSES.contains(&local) => {
            Some(format!("mx.controls.richTextEditorClasses.{local}"))
        }
        _ if MX_MX_CONTROLS_SCROLLCLASSES.contains(&local) => {
            Some(format!("mx.controls.scrollClasses.{local}"))
        }
        _ if MX_MX_CONTROLS_SLIDERCLASSES.contains(&local) => {
            Some(format!("mx.controls.sliderClasses.{local}"))
        }
        _ if MX_MX_CONTROLS_TABBARCLASSES.contains(&local) => {
            Some(format!("mx.controls.tabBarClasses.{local}"))
        }
        _ if MX_MX_CONTROLS_TREECLASSES.contains(&local) => {
            Some(format!("mx.controls.treeClasses.{local}"))
        }
        _ if MX_MX_CORE.contains(&local) => Some(format!("mx.core.{local}")),
        _ if MX_MX_DATA_MXML.contains(&local) => Some(format!("mx.data.mxml.{local}")),
        _ if MX_MX_EFFECTS.contains(&local) => Some(format!("mx.effects.{local}")),
        _ if MX_MX_FORMATTERS.contains(&local) => Some(format!("mx.formatters.{local}")),
        _ if MX_MX_GEOM.contains(&local) => Some(format!("mx.geom.{local}")),
        _ if MX_MX_GRAPHICS.contains(&local) => Some(format!("mx.graphics.{local}")),
        _ if MX_MX_LOGGING_TARGETS.contains(&local) => Some(format!("mx.logging.targets.{local}")),
        _ if MX_MX_MANAGERS.contains(&local) => Some(format!("mx.managers.{local}")),
        _ if MX_MX_MESSAGING.contains(&local) => Some(format!("mx.messaging.{local}")),
        _ if MX_MX_MESSAGING_CHANNELS.contains(&local) => {
            Some(format!("mx.messaging.channels.{local}"))
        }
        _ if MX_MX_MODULES.contains(&local) => Some(format!("mx.modules.{local}")),
        _ if MX_MX_OLAP.contains(&local) => Some(format!("mx.olap.{local}")),
        _ if MX_MX_PRINTING.contains(&local) => Some(format!("mx.printing.{local}")),
        _ if MX_MX_RPC.contains(&local) => Some(format!("mx.rpc.{local}")),
        _ if MX_MX_RPC_HTTP_MXML.contains(&local) => Some(format!("mx.rpc.http.mxml.{local}")),
        _ if MX_MX_RPC_REMOTING_MXML.contains(&local) => {
            Some(format!("mx.rpc.remoting.mxml.{local}"))
        }
        _ if MX_MX_RPC_SOAP_MXML.contains(&local) => Some(format!("mx.rpc.soap.mxml.{local}")),
        _ if MX_MX_SKINS_HALO.contains(&local) => Some(format!("mx.skins.halo.{local}")),
        _ if MX_MX_STATES.contains(&local) => Some(format!("mx.states.{local}")),
        _ if MX_MX_VALIDATORS.contains(&local) => Some(format!("mx.validators.{local}")),
        _ => None,
    }
}
