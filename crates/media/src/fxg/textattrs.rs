//! ATE element kinds and attribute classification for FXG text
//! generation (split from [`textgen`](super::textgen) for the
//! layout cap): per-kind element/content variable bases from
//! Java `Variables.Variable` (`FlexFXG2SWFTranscoder.java:1228-1267`
//! and the `getVar` switch `:1170-1237`), and the
//! property/style classification measured from
//! `generateAttributes` (`:1020-1048`, TypeTable property vs
//! style) per node family.

/// ATE element kinds the generator instantiates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum VarKind {
    RichText,
    Paragraph,
    Span,
    Div,
    Link,
    Tab,
    Tcy,
    TextLayoutFormat,
    Img,
}

impl VarKind {
    pub(crate) fn info(
        self,
    ) -> (
        &'static str,
        &'static str,
        Option<&'static str>,
        Option<&'static str>,
        bool,
    ) {
        // (element class, element var base, content var base,
        // children property, reusable var)
        match self {
            VarKind::RichText => (
                "RichText",
                "textElement",
                Some("textContent"),
                Some("content"),
                true,
            ),
            VarKind::Paragraph => (
                "ParagraphElement",
                "paragraphElement",
                Some("paragraphContent"),
                Some("mxmlChildren"),
                true,
            ),
            VarKind::Span => (
                "SpanElement",
                "spanElement",
                Some("spanContent"),
                Some("mxmlChildren"),
                true,
            ),
            VarKind::Div => (
                "DivElement",
                "divElement",
                Some("divContent"),
                Some("mxmlChildren"),
                false,
            ),
            VarKind::Link => (
                "LinkElement",
                "linkElement",
                Some("linkContent"),
                Some("mxmlChildren"),
                true,
            ),
            VarKind::Tab => ("TabElement", "tabElement", None, None, true),
            VarKind::Tcy => (
                "TCYElement",
                "tcyElement",
                Some("tcyContent"),
                Some("mxmlChildren"),
                true,
            ),
            VarKind::TextLayoutFormat => ("TextLayoutFormat", "tlfElement", None, None, true),
            VarKind::Img => ("InlineGraphicElement", "imgElement", None, None, true),
        }
    }
}

/// Text-format attributes by node family (Java DOM switches).
const LEAF_FORMAT: &[&str] = &[
    "alignmentBaseline",
    "backgroundAlpha",
    "backgroundColor",
    "baselineShift",
    "breakOpportunity",
    "color",
    "digitCase",
    "digitWidth",
    "dominantBaseline",
    "fontFamily",
    "fontSize",
    "fontStyle",
    "fontWeight",
    "kerning",
    "ligatureLevel",
    "lineHeight",
    "lineThrough",
    "locale",
    "textAlpha",
    "textDecoration",
    "textRotation",
    "trackingLeft",
    "trackingRight",
    "typographicCase",
    "whiteSpaceCollapse",
];
const PARAGRAPH_FORMAT: &[&str] = &[
    "direction",
    "justificationRule",
    "justificationStyle",
    "leadingModel",
    "paragraphEndIndent",
    "paragraphSpaceAfter",
    "paragraphSpaceBefore",
    "paragraphStartIndent",
    "tabStops",
    "textAlign",
    "textAlignLast",
    "textIndent",
    "textJustify",
];
const BLOCK_FORMAT: &[&str] = &[
    "blockProgression",
    "columnCount",
    "columnGap",
    "columnWidth",
    "firstBaselineOffset",
    "lineBreak",
    "paddingBottom",
    "paddingLeft",
    "paddingRight",
    "paddingTop",
    "verticalAlign",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AttrAction {
    DirectQuoted,
    DirectUnquoted,
    Style,
    Skip,
}

fn in_any(attr: &str, lists: &[&[&str]]) -> bool {
    lists.iter().any(|list| list.contains(&attr))
}

pub(crate) fn classify_attr(kind: VarKind, attr: &str) -> AttrAction {
    match kind {
        VarKind::RichText => {
            // Measured on the reference: graphic properties assign
            // directly (numbers/booleans unquoted, id quoted),
            // format attributes become styles.
            match attr {
                "x" | "y" | "width" | "height" | "alpha" | "visible" | "scaleX" | "scaleY"
                | "rotation" => AttrAction::DirectUnquoted,
                "id" | "name" | "blendMode" => AttrAction::DirectQuoted,
                _ if in_any(attr, &[LEAF_FORMAT, PARAGRAPH_FORMAT, BLOCK_FORMAT]) => {
                    AttrAction::Style
                }
                _ => AttrAction::Skip,
            }
        }
        VarKind::Span | VarKind::Tab | VarKind::Tcy => match attr {
            "id" => AttrAction::DirectQuoted,
            _ if LEAF_FORMAT.contains(&attr) => AttrAction::DirectQuoted,
            _ => AttrAction::Skip,
        },
        VarKind::Link => match attr {
            "id" | "href" => AttrAction::DirectQuoted,
            _ if LEAF_FORMAT.contains(&attr) => AttrAction::DirectQuoted,
            _ => AttrAction::Skip,
        },
        VarKind::Paragraph => match attr {
            "id" => AttrAction::DirectQuoted,
            _ if in_any(attr, &[LEAF_FORMAT, PARAGRAPH_FORMAT]) => AttrAction::DirectQuoted,
            _ => AttrAction::Skip,
        },
        VarKind::Div => match attr {
            "id" => AttrAction::DirectQuoted,
            _ if in_any(attr, &[LEAF_FORMAT, PARAGRAPH_FORMAT, BLOCK_FORMAT]) => {
                AttrAction::DirectQuoted
            }
            _ => AttrAction::Skip,
        },
        VarKind::Img => match attr {
            // Reference-probed: InlineGraphicElement width/height
            // assign quoted (even percent forms); source is
            // consumed by the embed hack in `generate_attributes`.
            "width" | "height" | "id" => AttrAction::DirectQuoted,
            _ => AttrAction::Skip,
        },
        VarKind::TextLayoutFormat => match attr {
            // Reference-probed: leaf properties assign directly,
            // quoted even when numeric (the ATE
            // TextLayoutFormat property types classify String /
            // noType in `generateAttributes`, `:1030-1035`).
            _ if LEAF_FORMAT.contains(&attr) => AttrAction::DirectQuoted,
            _ => AttrAction::Skip,
        },
    }
}
