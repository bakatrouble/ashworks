//! Parser kinds for the non-text FXG elements, mined from the
//! DOM node `setAttribute` chains (`GraphicContentNode` shared
//! placement attrs plus each node's own branches).

use super::{BEVEL, CAPS, FILLMODE, INTERP, JOINTS, Kind, RD01, SCALEMODE, SPREAD, WINDING};

pub(crate) fn kind_for(element: &str, attr: &str) -> Kind {
    match element {
        "Graphic" => match attr {
            "luminosityClip" | "luminosityInvert" => Kind::Boolean,
            "maskType" => Kind::MaskType,
            "scaleGridBottom" | "scaleGridLeft" | "scaleGridRight" | "scaleGridTop"
            | "viewHeight" | "viewWidth" => Kind::Double,
            _ => Kind::Any,
        },
        "Rect" | "Ellipse" | "Line" | "Path" | "Group" | "BitmapImage" | "BitmapGraphic"
        | "PlaceObject" | "Transform" => shape_kind(element, attr),
        "SolidColor" => match attr {
            "alpha" => RD01,
            "color" => Kind::Color,
            _ => Kind::Any,
        },
        "LinearGradient" => gradient_kind(attr, false),
        "RadialGradient" => gradient_kind(attr, true),
        "BitmapFill" => match attr {
            "fillMode" => FILLMODE,
            "repeat" => Kind::Boolean,
            "rotation" | "scaleX" | "scaleY" | "x" | "y" => Kind::Double,
            _ => Kind::Any,
        },
        "GradientEntry" => match attr {
            "alpha" | "ratio" => RD01,
            "color" => Kind::Color,
            _ => Kind::Any,
        },
        "SolidColorStroke" => match attr {
            "alpha" => RD01,
            "color" => Kind::Color,
            a => stroke_common_kind(a),
        },
        "LinearGradientStroke" => match attr {
            "interpolationMethod" => INTERP,
            "spreadMethod" => SPREAD,
            "rotation" | "scaleX" | "x" | "y" => Kind::Double,
            a => stroke_common_kind(a),
        },
        "RadialGradientStroke" => match attr {
            "focalPointRatio" => Kind::RangedDouble(-1.0, 1.0),
            "interpolationMethod" => INTERP,
            "spreadMethod" => SPREAD,
            "rotation" | "scaleX" | "scaleY" | "x" | "y" => Kind::Double,
            a => stroke_common_kind(a),
        },
        "ColorTransform" => {
            if attr.ends_with("Multiplier") {
                Kind::Double
            } else if attr.ends_with("Offset") {
                Kind::RangedDouble(-255.0, 255.0)
            } else {
                Kind::Any
            }
        }
        "Matrix" => match attr {
            "a" | "b" | "c" | "d" | "tx" | "ty" => Kind::Double,
            _ => Kind::Any,
        },
        "Definition" => match attr {
            "name" => Kind::Identifier,
            _ => Kind::Any,
        },
        "DropShadowFilter"
        | "BevelFilter"
        | "GlowFilter"
        | "GradientBevelFilter"
        | "GradientGlowFilter"
        | "BlurFilter" => filter_kind(element, attr),
        "ColorMatrixFilter" => match attr {
            "matrix" => Kind::ColorMatrix,
            _ => Kind::Any,
        },
        _ => Kind::Any,
    }
}

fn shape_kind(element: &str, attr: &str) -> Kind {
    match element {
        "Rect" => match attr {
            "width" | "height" => Kind::Double,
            "radiusX" | "radiusY" | "topLeftRadiusX" | "topLeftRadiusY" | "topRightRadiusX"
            | "topRightRadiusY" | "bottomLeftRadiusX" | "bottomLeftRadiusY"
            | "bottomRightRadiusX" | "bottomRightRadiusY" => Kind::NonNegDouble,
            a => place_kind(a),
        },
        "Ellipse" => match attr {
            "width" | "height" => Kind::Double,
            a => place_kind(a),
        },
        "Line" => match attr {
            "xFrom" | "xTo" | "yFrom" | "yTo" => Kind::Double,
            a => place_kind(a),
        },
        "Path" => match attr {
            "winding" => WINDING,
            a => place_kind(a),
        },
        "Group" => match attr {
            "scaleGridBottom" | "scaleGridLeft" | "scaleGridRight" | "scaleGridTop" => Kind::Double,
            a => place_kind(a),
        },
        "BitmapImage" | "BitmapGraphic" => match attr {
            "fillMode" => FILLMODE,
            "height" | "width" => Kind::Double,
            "repeat" => Kind::Boolean,
            a => place_kind(a),
        },
        _ => place_kind(attr),
    }
}

/// `GraphicContentNode` attributes (shapes, groups, PlaceObject).
pub(crate) fn place_kind(attr: &str) -> Kind {
    match attr {
        "alpha" => RD01,
        "blendMode" => Kind::Blend,
        "luminosityClip" | "luminosityInvert" | "visible" => Kind::Boolean,
        "maskType" => Kind::MaskType,
        "rotation" | "scaleX" | "scaleY" | "x" | "y" => Kind::Double,
        _ => Kind::Any,
    }
}

fn gradient_kind(attr: &str, radial: bool) -> Kind {
    match attr {
        "focalPointRatio" if radial => Kind::RangedDouble(-1.0, 1.0),
        "interpolationMethod" => INTERP,
        "spreadMethod" => SPREAD,
        "rotation" | "scaleX" | "x" | "y" => Kind::Double,
        "scaleY" if radial => Kind::Double,
        _ => Kind::Any,
    }
}

fn stroke_common_kind(attr: &str) -> Kind {
    match attr {
        "caps" => CAPS,
        "joints" => JOINTS,
        "scaleMode" => SCALEMODE,
        "miterLimit" => Kind::RangedDouble(1.0, 255.0),
        "pixelHinting" => Kind::Boolean,
        "weight" => Kind::RangedDouble(0.0, 255.0),
        _ => Kind::Any,
    }
}

fn filter_kind(element: &str, attr: &str) -> Kind {
    match attr {
        "type" if element == "BevelFilter" || element == "GradientBevelFilter" => BEVEL,
        "quality" => Kind::RangedInt(1, 3),
        "alpha" | "highlightAlpha" | "shadowAlpha" => RD01,
        "color" | "highlightColor" | "shadowColor" => Kind::Color,
        "hideObject" | "inner" | "knockout" => Kind::Boolean,
        "angle" | "blurX" | "blurY" | "distance" | "strength" => Kind::Double,
        _ => Kind::Any,
    }
}
