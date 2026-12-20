//! Mx-manifest lookup families, second half (see
//! `mx_manifest_tables.rs` for generation notes).

pub(super) const MX_MX_CONTROLS_SLIDERCLASSES: &[&str] = &["Slider"];
pub(super) const MX_MX_CONTROLS_TABBARCLASSES: &[&str] = &["Tab"];
pub(super) const MX_MX_CONTROLS_TREECLASSES: &[&str] = &["TreeItemRenderer"];
pub(super) const MX_MX_CORE: &[&str] = &[
    "Application",
    "Container",
    "Repeater",
    "ScrollControlBase",
    "UIComponent",
    "Window",
    "WindowedApplication",
];
pub(super) const MX_MX_DATA_MXML: &[&str] = &["DataService"];
pub(super) const MX_MX_EFFECTS: &[&str] = &[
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
pub(super) const MX_MX_FORMATTERS: &[&str] = &[
    "CurrencyFormatter",
    "DateFormatter",
    "NumberFormatter",
    "PhoneFormatter",
    "ZipCodeFormatter",
];
pub(super) const MX_MX_GEOM: &[&str] = &["Transform", "TransformOffsets"];
pub(super) const MX_MX_GRAPHICS: &[&str] = &[
    "BitmapFill",
    "BitmapFillMode",
    "BitmapScaleMode",
    "BitmapSmoothingQuality",
    "GradientEntry",
    "LinearGradient",
    "LinearGradientStroke",
    "RadialGradient",
    "RadialGradientStroke",
    "SolidColor",
    "SolidColorStroke",
    "Stroke",
];
pub(super) const MX_MX_LOGGING_TARGETS: &[&str] = &["TraceTarget"];
pub(super) const MX_MX_MANAGERS: &[&str] = &["CursorManager", "DragManager"];
pub(super) const MX_MX_MESSAGING: &[&str] = &[
    "ChannelSet",
    "Consumer",
    "MultiTopicConsumer",
    "MultiTopicProducer",
    "Producer",
];
pub(super) const MX_MX_MESSAGING_CHANNELS: &[&str] = &[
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
pub(super) const MX_MX_MODULES: &[&str] = &["Module", "ModuleLoader"];
pub(super) const MX_MX_OLAP: &[&str] = &[
    "OLAPAttribute",
    "OLAPCube",
    "OLAPDimension",
    "OLAPHierarchy",
    "OLAPLevel",
    "OLAPMeasure",
    "OLAPMember",
    "OLAPSchema",
];
pub(super) const MX_MX_PRINTING: &[&str] = &[
    "PrintAdvancedDataGrid",
    "PrintDataGrid",
    "PrintOLAPDataGrid",
];
pub(super) const MX_MX_RPC: &[&str] = &["AsyncToken", "CallResponder"];
pub(super) const MX_MX_RPC_HTTP_MXML: &[&str] = &["HTTPMultiService", "HTTPService"];
pub(super) const MX_MX_RPC_REMOTING_MXML: &[&str] = &["RemoteObject"];
pub(super) const MX_MX_RPC_SOAP_MXML: &[&str] = &["WebService"];
pub(super) const MX_MX_SKINS_HALO: &[&str] = &["AdvancedDataGridHeaderHorizontalSeparator"];
pub(super) const MX_MX_STATES: &[&str] = &[
    "AddChild",
    "AddItems",
    "RemoveChild",
    "SetEventHandler",
    "SetProperty",
    "SetStyle",
    "State",
    "Transition",
];
pub(super) const MX_MX_VALIDATORS: &[&str] = &[
    "CreditCardValidator",
    "CurrencyValidator",
    "DateValidator",
    "EmailValidator",
    "NumberValidator",
    "PhoneNumberValidator",
    "RegExpValidator",
    "SocialSecurityValidator",
    "StringValidator",
    "Validator",
    "ZipCodeValidator",
];
