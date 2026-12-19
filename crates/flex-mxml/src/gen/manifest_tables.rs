//! Spark-manifest lookup families outside the component package.
//!
//! Split from `manifest.rs` for the layout line cap (same precedent as
//! `event_attrs.rs`). Every entry is a `(namespace, id) -> class` row
//! from the binary SDK `frameworks/spark-manifest.xml`, the table
//! Java's `ManifestParser` loads for `CompilerAPI.getNameMappings`;
//! the catch-all in `manifest.rs` (`spark.components.*`) would
//! mis-resolve these locals to nonexistent classes.
//!
//! Generated from the SDK XML (2026-12-15 audit, FLEX-30): each const
//! groups the ids whose manifest class is `<package>.<id>`; ids whose
//! class suffix differs (text-layout elements, RPC operations) are
//! explicit arms. The duplicate `Transform` row maps to the same
//! class both times.

const SPARK_FLASH_GEOM: &[&str] = &["ColorTransform", "Matrix", "Matrix3D"];
const SPARK_FLASHX_TEXTLAYOUT_ELEMENTS: &[&str] = &["TextFlow"];
const SPARK_FLASHX_TEXTLAYOUT_FORMATS: &[&str] = &["ListMarkerFormat", "TextLayoutFormat"];
const SPARK_MX_COLLECTIONS: &[&str] = &[
    "ArrayCollection",
    "ArrayList",
    "AsyncListView",
    "XMLListCollection",
];
const SPARK_MX_CONTAINERS_UTILITYCLASSES: &[&str] = &["ConstraintColumn", "ConstraintRow"];
const SPARK_MX_CONTROLS: &[&str] = &[
    "MXFTETextInput",
    "MovieClipSWFLoader",
    "SWFLoader",
    "Spacer",
];
const SPARK_MX_CONTROLS_DATAGRIDCLASSES: &[&str] =
    &["FTEDataGridItemRenderer", "MXDataGridItemRenderer"];
const SPARK_MX_CONTROLS_LISTCLASSES: &[&str] = &["MXItemRenderer"];
const SPARK_MX_CONTROLS_TREECLASSES: &[&str] = &["MXTreeItemRenderer"];
const SPARK_MX_DATA_MXML: &[&str] = &["DataService"];
const SPARK_MX_EFFECTS: &[&str] = &["Parallel", "Pause", "Sequence"];
const SPARK_MX_GEOM: &[&str] = &["CompoundTransform", "Transform", "TransformOffsets"];
const SPARK_MX_GRAPHICS: &[&str] = &[
    "BitmapFill",
    "BitmapFillMode",
    "GradientEntry",
    "LinearGradient",
    "LinearGradientStroke",
    "RadialGradient",
    "RadialGradientStroke",
    "SolidColor",
    "SolidColorStroke",
    "Stroke",
];
const SPARK_MX_LOGGING_TARGETS: &[&str] = &["MiniDebugTarget", "TraceTarget"];
const SPARK_MX_MESSAGING: &[&str] = &["ChannelSet", "Consumer", "Producer"];
const SPARK_MX_MESSAGING_CHANNELS: &[&str] = &[
    "AMFChannel",
    "HTTPChannel",
    "RTMPChannel",
    "SecureAMFChannel",
    "SecureHTTPChannel",
    "SecureRTMPChannel",
    "SecureStreamingAMFChannel",
    "SecureStreamingHTTPChannel",
    "StreamingAMFChannel",
    "StreamingHTTPChannel",
];
const SPARK_MX_RPC: &[&str] = &["CallResponder"];
const SPARK_MX_RPC_HTTP_MXML: &[&str] = &["HTTPService"];
const SPARK_MX_RPC_REMOTING_MXML: &[&str] = &["RemoteObject"];
const SPARK_MX_RPC_SOAP_MXML: &[&str] = &["WebService"];
const SPARK_MX_STATES: &[&str] = &["AddItems", "State", "Transition"];
const SPARK_SPARK_COLLECTIONS: &[&str] = &[
    "ComplexSortField",
    "NumericDataProvider",
    "Sort",
    "SortField",
    "SubListView",
];
const SPARK_SPARK_COMPONENTS: &[&str] = &[
    "Application",
    "BorderContainer",
    "BusyIndicator",
    "Button",
    "ButtonBar",
    "ButtonBarButton",
    "Callout",
    "CalloutButton",
    "CheckBox",
    "ComboBox",
    "DataGrid",
    "DataGroup",
    "DataRenderer",
    "DropDownList",
    "Form",
    "FormHeading",
    "FormItem",
    "Grid",
    "GridColumnHeaderGroup",
    "Group",
    "HGroup",
    "HScrollBar",
    "HSlider",
    "Image",
    "Label",
    "List",
    "NavigatorContent",
    "NumericStepper",
    "Panel",
    "PopUpAnchor",
    "PopUpPosition",
    "RadioButton",
    "RadioButtonGroup",
    "RichEditableText",
    "RichText",
    "Scroller",
    "SkinnableContainer",
    "SkinnableDataContainer",
    "SkinnablePopUpContainer",
    "Spinner",
    "TabBar",
    "TextArea",
    "TextInput",
    "TextSelectionHighlighting",
    "TileGroup",
    "TitleWindow",
    "ToggleButton",
    "VGroup",
    "VScrollBar",
    "VSlider",
    "VideoDisplay",
    "VideoPlayer",
    "Window",
    "WindowedApplication",
];
const SPARK_SPARK_COMPONENTS_GRIDCLASSES: &[&str] = &[
    "CellPosition",
    "CellRegion",
    "ComboBoxGridItemEditor",
    "DefaultGridItemEditor",
    "GridColumn",
    "GridItemEditor",
    "GridItemRenderer",
    "GridLayer",
    "GridSortFieldComplex",
    "GridSortFieldSimple",
    "GridView",
];
const SPARK_SPARK_COMPONENTS_MEDIACLASSES: &[&str] = &[
    "DynamicStreamingVideoItem",
    "DynamicStreamingVideoSource",
    "MuteButton",
    "ScrubBar",
    "VolumeBar",
];
const SPARK_SPARK_COMPONENTS_SUPPORTCLASSES: &[&str] = &[
    "ButtonBarHorizontalLayout",
    "ButtonBase",
    "GroupBase",
    "ItemRenderer",
    "ListBase",
    "Range",
    "ScrollBarBase",
    "ScrollerLayout",
    "Skin",
    "SkinnableComponent",
    "SkinnableContainerBase",
    "SkinnableTextBase",
    "SliderBase",
    "TextBase",
    "ToggleButtonBase",
    "TrackBase",
];
const SPARK_SPARK_COMPONENTS_WINDOWCLASSES: &[&str] = &["TitleBar"];
const SPARK_SPARK_CORE: &[&str] = &["ContentCache", "MaskType", "SpriteVisualElement"];
const SPARK_SPARK_EFFECTS: &[&str] = &[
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
const SPARK_SPARK_EFFECTS_ANIMATION: &[&str] = &[
    "Animation",
    "Keyframe",
    "MotionPath",
    "SimpleMotionPath",
    "Timeline",
];
const SPARK_SPARK_EFFECTS_EASING: &[&str] = &["Bounce", "Elastic", "Linear", "Power", "Sine"];
const SPARK_SPARK_EFFECTS_INTERPOLATION: &[&str] = &[
    "HSBInterpolator",
    "MultiValueInterpolator",
    "NumberInterpolator",
    "RGBInterpolator",
];
const SPARK_SPARK_FILTERS: &[&str] = &[
    "BevelFilter",
    "BlurFilter",
    "ColorMatrixFilter",
    "ConvolutionFilter",
    "DisplacementMapFilter",
    "DropShadowFilter",
    "GlowFilter",
    "GradientBevelFilter",
    "GradientFilter",
    "GradientGlowFilter",
    "ShaderFilter",
];
const SPARK_SPARK_FORMATTERS: &[&str] =
    &["CurrencyFormatter", "DateTimeFormatter", "NumberFormatter"];
const SPARK_SPARK_GLOBALIZATION: &[&str] = &[
    "LastOperationStatus",
    "MatchingCollator",
    "SortingCollator",
    "StringTools",
];
const SPARK_SPARK_LAYOUTS: &[&str] = &[
    "BasicLayout",
    "ColumnAlign",
    "ConstraintLayout",
    "FormItemLayout",
    "FormLayout",
    "HorizontalLayout",
    "RowAlign",
    "TileLayout",
    "TileOrientation",
    "VerticalAlign",
    "VerticalLayout",
];
const SPARK_SPARK_LAYOUTS_SUPPORTCLASSES: &[&str] = &["Block", "DropLocation", "LayoutBase"];
const SPARK_SPARK_MODULES: &[&str] = &["Module", "ModuleLoader"];
const SPARK_SPARK_PRIMITIVES: &[&str] = &[
    "BitmapImage",
    "Ellipse",
    "Graphic",
    "Line",
    "Path",
    "Rect",
    "RectangularDropShadow",
];
const SPARK_SPARK_PRIMITIVES_SUPPORTCLASSES: &[&str] =
    &["FilledElement", "GraphicElement", "StrokedElement"];
const SPARK_SPARK_SKINS: &[&str] = &["SparkButtonSkin", "SparkSkin"];
const SPARK_SPARK_SKINS_SPARK: &[&str] = &[
    "DefaultGridHeaderRenderer",
    "DefaultGridItemRenderer",
    "UITextFieldGridItemRenderer",
];
const SPARK_SPARK_UTILS: &[&str] = &["DataItem", "MultiDPIBitmapSource", "TextUtil"];
const SPARK_SPARK_VALIDATORS: &[&str] = &["CurrencyValidator", "NumberValidator"];

/// Spark-namespace families: every `spark-manifest.xml` row not resolved by the earlier arms in `manifest.rs` (lookup entries, effects, layouts, primitives, formatters, collections).
#[expect(
    clippy::cognitive_complexity,
    reason = "manifest lookup table by namespace"
)]
pub(crate) fn spark_family_class(local: &str) -> Option<String> {
    match local {
        "RemoteObjectOperation" => Some("mx.rpc.remoting.mxml.Operation".to_string()),
        "WebServiceOperation" => Some("mx.rpc.soap.mxml.Operation".to_string()),
        "a" => Some("flashx.textLayout.elements.LinkElement".to_string()),
        "br" => Some("flashx.textLayout.elements.BreakElement".to_string()),
        "div" => Some("flashx.textLayout.elements.DivElement".to_string()),
        "g" => Some("flashx.textLayout.elements.SubParagraphGroupElement".to_string()),
        "img" => Some("flashx.textLayout.elements.InlineGraphicElement".to_string()),
        "li" => Some("flashx.textLayout.elements.ListItemElement".to_string()),
        "list" => Some("flashx.textLayout.elements.ListElement".to_string()),
        "p" => Some("flashx.textLayout.elements.ParagraphElement".to_string()),
        "span" => Some("flashx.textLayout.elements.SpanElement".to_string()),
        "tab" => Some("flashx.textLayout.elements.TabElement".to_string()),
        "tcy" => Some("flashx.textLayout.elements.TCYElement".to_string()),
        _ if SPARK_FLASH_GEOM.contains(&local) => Some(format!("flash.geom.{local}")),
        _ if SPARK_FLASHX_TEXTLAYOUT_ELEMENTS.contains(&local) => {
            Some(format!("flashx.textLayout.elements.{local}"))
        }
        _ if SPARK_FLASHX_TEXTLAYOUT_FORMATS.contains(&local) => {
            Some(format!("flashx.textLayout.formats.{local}"))
        }
        _ if SPARK_MX_COLLECTIONS.contains(&local) => Some(format!("mx.collections.{local}")),
        _ if SPARK_MX_CONTAINERS_UTILITYCLASSES.contains(&local) => {
            Some(format!("mx.containers.utilityClasses.{local}"))
        }
        _ if SPARK_MX_CONTROLS.contains(&local) => Some(format!("mx.controls.{local}")),
        _ if SPARK_MX_CONTROLS_DATAGRIDCLASSES.contains(&local) => {
            Some(format!("mx.controls.dataGridClasses.{local}"))
        }
        _ if SPARK_MX_CONTROLS_LISTCLASSES.contains(&local) => {
            Some(format!("mx.controls.listClasses.{local}"))
        }
        _ if SPARK_MX_CONTROLS_TREECLASSES.contains(&local) => {
            Some(format!("mx.controls.treeClasses.{local}"))
        }
        _ if SPARK_MX_DATA_MXML.contains(&local) => Some(format!("mx.data.mxml.{local}")),
        _ if SPARK_MX_EFFECTS.contains(&local) => Some(format!("mx.effects.{local}")),
        _ if SPARK_MX_GEOM.contains(&local) => Some(format!("mx.geom.{local}")),
        _ if SPARK_MX_GRAPHICS.contains(&local) => Some(format!("mx.graphics.{local}")),
        _ if SPARK_MX_LOGGING_TARGETS.contains(&local) => {
            Some(format!("mx.logging.targets.{local}"))
        }
        _ if SPARK_MX_MESSAGING.contains(&local) => Some(format!("mx.messaging.{local}")),
        _ if SPARK_MX_MESSAGING_CHANNELS.contains(&local) => {
            Some(format!("mx.messaging.channels.{local}"))
        }
        _ if SPARK_MX_RPC.contains(&local) => Some(format!("mx.rpc.{local}")),
        _ if SPARK_MX_RPC_HTTP_MXML.contains(&local) => Some(format!("mx.rpc.http.mxml.{local}")),
        _ if SPARK_MX_RPC_REMOTING_MXML.contains(&local) => {
            Some(format!("mx.rpc.remoting.mxml.{local}"))
        }
        _ if SPARK_MX_RPC_SOAP_MXML.contains(&local) => Some(format!("mx.rpc.soap.mxml.{local}")),
        _ if SPARK_MX_STATES.contains(&local) => Some(format!("mx.states.{local}")),
        _ if SPARK_SPARK_COLLECTIONS.contains(&local) => Some(format!("spark.collections.{local}")),
        _ if SPARK_SPARK_COMPONENTS.contains(&local) => Some(format!("spark.components.{local}")),
        _ if SPARK_SPARK_COMPONENTS_GRIDCLASSES.contains(&local) => {
            Some(format!("spark.components.gridClasses.{local}"))
        }
        _ if SPARK_SPARK_COMPONENTS_MEDIACLASSES.contains(&local) => {
            Some(format!("spark.components.mediaClasses.{local}"))
        }
        _ if SPARK_SPARK_COMPONENTS_SUPPORTCLASSES.contains(&local) => {
            Some(format!("spark.components.supportClasses.{local}"))
        }
        _ if SPARK_SPARK_COMPONENTS_WINDOWCLASSES.contains(&local) => {
            Some(format!("spark.components.windowClasses.{local}"))
        }
        _ if SPARK_SPARK_CORE.contains(&local) => Some(format!("spark.core.{local}")),
        _ if SPARK_SPARK_EFFECTS.contains(&local) => Some(format!("spark.effects.{local}")),
        _ if SPARK_SPARK_EFFECTS_ANIMATION.contains(&local) => {
            Some(format!("spark.effects.animation.{local}"))
        }
        _ if SPARK_SPARK_EFFECTS_EASING.contains(&local) => {
            Some(format!("spark.effects.easing.{local}"))
        }
        _ if SPARK_SPARK_EFFECTS_INTERPOLATION.contains(&local) => {
            Some(format!("spark.effects.interpolation.{local}"))
        }
        _ if SPARK_SPARK_FILTERS.contains(&local) => Some(format!("spark.filters.{local}")),
        _ if SPARK_SPARK_FORMATTERS.contains(&local) => Some(format!("spark.formatters.{local}")),
        _ if SPARK_SPARK_GLOBALIZATION.contains(&local) => {
            Some(format!("spark.globalization.{local}"))
        }
        _ if SPARK_SPARK_LAYOUTS.contains(&local) => Some(format!("spark.layouts.{local}")),
        _ if SPARK_SPARK_LAYOUTS_SUPPORTCLASSES.contains(&local) => {
            Some(format!("spark.layouts.supportClasses.{local}"))
        }
        _ if SPARK_SPARK_MODULES.contains(&local) => Some(format!("spark.modules.{local}")),
        _ if SPARK_SPARK_PRIMITIVES.contains(&local) => Some(format!("spark.primitives.{local}")),
        _ if SPARK_SPARK_PRIMITIVES_SUPPORTCLASSES.contains(&local) => {
            Some(format!("spark.primitives.supportClasses.{local}"))
        }
        _ if SPARK_SPARK_SKINS.contains(&local) => Some(format!("spark.skins.{local}")),
        _ if SPARK_SPARK_SKINS_SPARK.contains(&local) => Some(format!("spark.skins.spark.{local}")),
        _ if SPARK_SPARK_UTILS.contains(&local) => Some(format!("spark.utils.{local}")),
        _ if SPARK_SPARK_VALIDATORS.contains(&local) => Some(format!("spark.validators.{local}")),
        _ => None,
    }
}
