//! FXG attribute *value* validation.
//!
//! Java validates values inside `node.setAttribute` during
//! `startElement` (`FXGSAXScanner.java:224-235`), in document
//! attribute order, interleaved with the unknown-attribute check:
//! `DOMParserHelper.parse*` (`dom/DOMParserHelper.java`) and the
//! `TextHelper.get*` enum getters (`dom/richtext/TextHelper.java`)
//! throw on the first bad value. The port validator previously
//! checked names only, so a bad value never fired and a later
//! unknown element won the first-error slot
//! (`mf-fxg-sax-invalid`). [`check`] restores Java's sequential
//! order; [`kind_for`] is the per-element parser table mined from
//! the DOM node `setAttribute` chains. Ranged/enum parsers warn
//! and continue on newer-than-compiler documents in Java
//! (`DefaultAttributeValue`, `FXGLog_en.properties:23`); the port
//! suppresses the error and records no warning (see the
//! follow-up doc section).

mod check;
mod graphic;
mod text;

pub(crate) use check::check;

#[derive(Clone, Copy)]
pub(crate) enum NumKind {
    RangedDouble(f64, f64),
    RangedInt(i32, i32),
    NumPercent(f64, f64),
    Percent,
}

#[derive(Clone, Copy)]
pub(crate) enum Kind {
    Any,
    Double,
    Percent,
    Boolean,
    Color,
    Identifier,
    NonNegDouble,
    RangedDouble(f64, f64),
    RangedInt(i32, i32),
    NumPercent(f64, f64),
    NumPercentSep(f64, f64, f64, f64),
    /// Allowed values + message template (`{value}`); the bool is
    /// Java's warn-and-continue arm on newer-version documents
    /// (the `DOMParserHelper` enum parsers only).
    Enum(&'static [&'static str], &'static str, bool),
    Blend,
    MaskType,
    ColorWithEnum,
    TabStops,
    ColorMatrix,
    /// Numeric parse with word fallbacks (`getNumberInherit`,
    /// `getNumberAutoDbl`, `getBaselineShift`, … in the Java text
    /// nodes): a parse/range failure accepts a listed word,
    /// else throws the template.
    Smart(NumKind, &'static [&'static str], &'static str),
}

pub(crate) const RD01: Kind = Kind::RangedDouble(0.0, 1.0);
pub(crate) const INTERP: Kind = Kind::Enum(
    &["linearRGB", "rgb"],
    "Unknown interpolation method '{value}'.",
    true,
);
pub(crate) const SPREAD: Kind = Kind::Enum(
    &["pad", "reflect", "repeat"],
    "Unknown spreadMethod '{value}'.",
    true,
);
pub(crate) const FILLMODE: Kind = Kind::Enum(
    &["scale", "clip", "repeat"],
    "Unknown fill mode '{value}'.",
    true,
);
pub(crate) const BEVEL: Kind = Kind::Enum(
    &["inner", "outer", "full"],
    "Unknown bevel type '{value}'.",
    false,
);
pub(crate) const WINDING: Kind = Kind::Enum(
    &["evenOdd", "nonZero"],
    "Unknown winding value '{value}'.",
    false,
);
pub(crate) const CAPS: Kind = Kind::Enum(
    &["round", "square", "none"],
    "Unsupported caps setting '{value}'",
    false,
);
pub(crate) const JOINTS: Kind = Kind::Enum(
    &["round", "miter", "bevel"],
    "Unsupported joints setting: '{value}'.",
    false,
);
pub(crate) const SCALEMODE: Kind = Kind::Enum(
    &["none", "vertical", "normal", "horizontal"],
    "Unsupported scaleMode setting: '{value}'.",
    false,
);
const BLEND_TIER1: &[&str] = &[
    "add",
    "alpha",
    "darken",
    "difference",
    "erase",
    "hardlight",
    "invert",
    "layer",
    "lighten",
    "multiply",
    "normal",
    "overlay",
    "screen",
    "subtract",
    "auto",
];
const BLEND_TIER2: &[&str] = &[
    "colordodge",
    "colorburn",
    "exclusion",
    "softlight",
    "hue",
    "saturation",
    "color",
    "luminosity",
];

/// Parser kind for one (element, attribute) pair, or `Any` when
/// Java assigns the value without validation (strings).
pub(crate) fn kind_for(element: &str, attr: &str) -> Kind {
    match element {
        "RichText" | "TextGraphic" | "p" | "div" | "span" | "a" | "img" | "tcy" | "br" | "tab"
        | "format" | "TextLayoutFormat" | "linkNormalFormat" | "linkHoverFormat"
        | "linkActiveFormat" => text::kind_for(element, attr),
        _ => graphic::kind_for(element, attr),
    }
}

/// Blend-mode tiers (`GraphicContentNode.parseBlendMode`,
/// `GraphicContentNode.java:435-560`): tier 1 + `auto` are valid
/// in FXG 1.0, tier 2 (PixelBender modes) is not.
pub(crate) fn blend_class(value: &str) -> u8 {
    if BLEND_TIER1.contains(&value) {
        1
    } else if BLEND_TIER2.contains(&value) {
        2
    } else {
        0
    }
}
