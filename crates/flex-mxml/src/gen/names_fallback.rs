//! No-model fallback tables for the MXML naming helpers (unchecked spike
//! path and unit tests without a component model). They are the
//! pre-existing pinned defaults; the model-backed rules live in `names`.

/// No-model fallback for the event table (kept for the unchecked spike /
/// unit-test path only; never consulted when a `ComponentInfo` is present).
pub(crate) fn no_model_event_type(name: &str) -> &'static str {
    match name {
        "click" | "doubleClick" => "flash.events.MouseEvent",
        "creationComplete" | "initialize" | "preinitialize" | "applicationComplete" => {
            "mx.events.FlexEvent"
        }
        _ => "flash.events.Event",
    }
}

/// No-model fallback for the style table (unchecked spike / unit tests).
pub(crate) fn no_model_style_attr(name: &str) -> bool {
    matches!(
        name,
        "fontSize" | "fontFamily" | "fontLookup" | "locale" | "liveDragging"
    )
}

/// No-model fallback for `initialized` publish (FXG wrappers and the
/// framework `IMXMLObject` families; unchecked spike / unit tests only).
pub(crate) fn no_model_uses_initialized(class: &str) -> bool {
    class.starts_with("fxg.views.")
        || class.starts_with("mx.rpc.")
        || class.starts_with("spark.primitives.")
        || class.starts_with("spark.formatters.")
        || class.starts_with("spark.collections.")
        || class.starts_with("mx.collections.")
        || class.starts_with("mx.graphics.")
}

/// No-model fallback for binding destination types (unchecked spike / unit
/// tests only).
pub(crate) fn no_model_binding_dest_type(dest_prop: &str) -> &'static str {
    match dest_prop {
        "digitsType" => "uint",
        "fractionalDigits" => "int",
        _ => "String",
    }
}
