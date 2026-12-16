//! Parser kinds for the text elements, by attribute name.
//!
//! The port validates text nodes against the shared `TEXT_ATTRS`
//! union (see `attrs.rs`), so kinds are keyed by name from the
//! v2 rich-text chains (`AbstractRichTextLeafNode`,
//! `AbstractRichBlockTextNode`, `AbstractRichParagraphNode`,
//! `RichTextNode`) and `TextHelper` getters
//! (`TextHelper.java:106-678`), with `TextGraphicNode` legacy
//! overrides and the `ImgNode` percent-auto override.

use super::graphic::place_kind;
use super::{Kind, NumKind, RD01};

fn text_enum(values: &'static [&'static str], template: &'static str) -> Kind {
    Kind::Enum(values, template, false)
}

pub(crate) fn kind_for(element: &str, attr: &str) -> Kind {
    if element == "TextGraphic" {
        match attr {
            "fontSize" | "paddingBottom" | "paddingLeft" | "paddingRight" | "paddingTop"
            | "textIndent" => return Kind::Double,
            "lineHeight" => return Kind::Percent,
            _ => {}
        }
    }
    if element == "img" {
        match attr {
            "width" => {
                return Kind::Smart(
                    NumKind::Percent,
                    &["auto"],
                    "Unknown image width '{value}'.",
                );
            }
            "height" => {
                return Kind::Smart(
                    NumKind::Percent,
                    &["auto"],
                    "Unknown image height '{value}'.",
                );
            }
            _ => {}
        }
    }
    match attr {
        "backgroundAlpha" => Kind::Smart(
            NumKind::RangedDouble(0.0, 1.0),
            &["inherit"],
            "Unknown background alpha '{value}'.",
        ),
        "backgroundColor" => Kind::ColorWithEnum,
        "baselineShift" => Kind::Smart(
            NumKind::NumPercent(-1000.0, 1000.0),
            &["superscript", "subscript"],
            "Unknown baseline shift '{value}'.",
        ),
        "color" => Kind::Color,
        "columnCount" => Kind::Smart(
            NumKind::RangedInt(0, 50),
            &["auto", "inherit"],
            "Unknown column count '{value}'.",
        ),
        "columnGap" => Kind::Smart(
            NumKind::RangedDouble(0.0, 1000.0),
            &["inherit"],
            "Unknown column gap '{value}'.",
        ),
        "columnWidth" => Kind::Smart(
            NumKind::RangedDouble(0.0, 8000.0),
            &["auto", "inherit"],
            "Unknown column width '{value}'.",
        ),
        "firstBaselineOffset" => Kind::Smart(
            NumKind::RangedDouble(0.0, 1000.0),
            &["auto", "ascent", "lineHeight"],
            "Unknown first baseline offset '{value}'.",
        ),
        "fontSize" => Kind::RangedDouble(1.0, 720.0),
        "lineHeight" => Kind::NumPercentSep(-720.0, 720.0, -1000.0, 1000.0),
        "lineThrough" => Kind::Boolean,
        "marginBottom" | "marginLeft" | "marginRight" | "marginTop" | "width" | "height" => {
            Kind::Double
        }
        "paddingBottom" => Kind::Smart(
            NumKind::RangedDouble(0.0, 1000.0),
            &["inherit"],
            "Unknown padding bottom '{value}'.",
        ),
        "paddingLeft" => Kind::Smart(
            NumKind::RangedDouble(0.0, 1000.0),
            &["inherit"],
            "Unknown padding left '{value}'.",
        ),
        "paddingRight" => Kind::Smart(
            NumKind::RangedDouble(0.0, 1000.0),
            &["inherit"],
            "Unknown padding right '{value}'.",
        ),
        "paddingTop" => Kind::Smart(
            NumKind::RangedDouble(0.0, 1000.0),
            &["inherit"],
            "Unknown padding top '{value}'.",
        ),
        "paragraphEndIndent"
        | "paragraphStartIndent"
        | "paragraphSpaceAfter"
        | "paragraphSpaceBefore" => Kind::RangedDouble(0.0, 1000.0),
        "tabStops" => Kind::TabStops,
        "textAlpha" => RD01,
        "textIndent" => Kind::RangedDouble(-1000.0, 1000.0),
        "tracking" => Kind::Percent,
        "trackingLeft" | "trackingRight" => Kind::NumPercent(-1000.0, 1000.0),
        a => enum_kind(a).unwrap_or_else(|| place_kind(a)),
    }
}

/// `TextHelper.parseTabStops` (`TextHelper.java:689-737`): split on
/// whitespace with backslash-join, each token must match one of
/// the four tab-stop patterns (`:64-67`).
fn enum_kind(attr: &str) -> Option<Kind> {
    enum_kind_a(attr).or_else(|| enum_kind_b(attr))
}

fn enum_kind_a(attr: &str) -> Option<Kind> {
    Some(match attr {
        "alignmentBaseline" => text_enum(
            &[
                "useDominantBaseline",
                "roman",
                "ascent",
                "descent",
                "ideographicTop",
                "ideographicCenter",
                "ideographicBottom",
            ],
            "Unknown alignment baseline '{value}'.",
        ),
        "blockProgression" => text_enum(&["tb", "rl"], "Unknown block progression '{value}'."),
        "breakOpportunity" => text_enum(
            &["auto", "any", "none", "all"],
            "Unknown break opportunity '{value}'.",
        ),
        "digitCase" => text_enum(
            &["default", "lining", "oldStyle"],
            "Unknown digit case '{value}'.",
        ),
        "digitWidth" => text_enum(
            &["default", "proportional", "tabular"],
            "Unknown digit width '{value}'.",
        ),
        "direction" => text_enum(&["ltr", "rtl"], "Unknown direction '{value}'."),
        "dominantBaseline" => text_enum(
            &[
                "auto",
                "roman",
                "ascent",
                "descent",
                "ideographicTop",
                "ideographicCenter",
                "ideographicBottom",
            ],
            "Unknown dominant baseline '{value}'.",
        ),
        "fontStyle" => text_enum(&["normal", "italic"], "Unknown font style '{value}'."),
        "fontWeight" => text_enum(&["normal", "bold"], "Unknown font weight '{value}'."),
        "justificationRule" => text_enum(
            &["auto", "space", "eastAsian"],
            "Unknown justification rule '{value}'.",
        ),
        "justificationStyle" => text_enum(
            &[
                "auto",
                "prioritizeLeastAdjustment",
                "pushInKinsoku",
                "pushOutOnly",
            ],
            "Unknown justification style '{value}'.",
        ),
        _ => return None,
    })
}

fn enum_kind_b(attr: &str) -> Option<Kind> {
    Some(match attr {
        "kerning" => text_enum(&["auto", "on", "off"], "Unknown kerning '{value}'."),
        "leadingModel" => text_enum(
            &[
                "auto",
                "romanUp",
                "ideographicTopUp",
                "ideographicCenterUp",
                "ascentDescentUp",
                "ideographicTopDown",
                "ideographicCenterDown",
                "approximateTextField",
            ],
            "Unknown leading model '{value}'.",
        ),
        "ligatureLevel" => text_enum(
            &["minimum", "common", "uncommon", "exotic"],
            "Unknown ligature level '{value}'.",
        ),
        "textAlign" | "textAlignLast" => text_enum(
            &["start", "end", "left", "center", "right", "justify"],
            "Unknown text align '{value}'.",
        ),
        "textDecoration" => text_enum(&["none", "underline"], "Unknown text decoration '{value}'."),
        "textJustify" => text_enum(
            &["interWord", "distribute"],
            "Unknown text justify '{value}'.",
        ),
        "textRotation" => text_enum(
            &["auto", "rotate0", "rotate90", "rotate180", "rotate270"],
            "Unknown text rotation '{value}'.",
        ),
        "typographicCase" => text_enum(
            &[
                "default",
                "capsToSmallCaps",
                "uppercase",
                "lowercase",
                "lowercaseToSmallCaps",
            ],
            "Unknown typographic case '{value}'.",
        ),
        "verticalAlign" => text_enum(
            &["top", "bottom", "middle", "justify", "inherit"],
            "Unknown vertical align '{value}'.",
        ),
        "whiteSpaceCollapse" => text_enum(
            &["preserve", "collapse"],
            "Unknown white space collapse '{value}'.",
        ),
        _ => return None,
    })
}
pub(crate) fn tab_stops_ok(value: &str) -> bool {
    let trimmed = value.trim_matches(|c: char| c <= ' ');
    let tokens: Vec<&str> = if trimmed.is_empty() {
        vec![""]
    } else {
        trimmed
            .split(|c: char| c.is_ascii_whitespace() || c == '\x0b')
            .filter(|t| !t.is_empty())
            .collect()
    };
    let mut finals: Vec<String> = Vec::new();
    let mut escaped = false;
    for token in tokens {
        if escaped {
            if let Some(last) = finals.last_mut() {
                last.push_str(token);
            }
        } else {
            finals.push(token.to_string());
        }
        escaped = token.ends_with('\\');
    }
    finals.iter().all(|t| tab_token_ok(t))
}

fn tab_token_ok(t: &str) -> bool {
    fn digits(b: &[u8], mut i: usize) -> usize {
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        i
    }
    fn eat(b: &[u8], i: usize, set: &[u8]) -> usize {
        if i < b.len() && set.contains(&b[i]) {
            i + 1
        } else {
            i
        }
    }
    fn tail(b: &[u8], i: usize) -> bool {
        i == b.len() || (i < b.len() && b[i] == b'|' && i + 1 < b.len())
    }
    let b = t.as_bytes();
    // Non-D numeric: [SsEeCc]? digits '.'? digits
    let i = digits(b, eat(b, 0, b"SsEeCc"));
    let i = digits(b, eat(b, i, b"."));
    if i == b.len() {
        return true;
    }
    // Non-D scientific: sign? digits '.' digits [Ee] sign? digits+
    let mut i = digits(b, eat(b, eat(b, 0, b"SsEeCc"), b"+-"));
    if i < b.len() && b[i] == b'.' {
        i = digits(b, i + 1);
        let with_e = eat(b, i, b"Ee");
        if with_e > i {
            let after_sign = eat(b, with_e, b"+-");
            let j = digits(b, after_sign);
            if j == b.len() && j > after_sign {
                return true;
            }
        }
    }
    // D numeric: [Dd] digits '.'? digits ('|'.+)?
    if !b.is_empty() && (b[0] == b'D' || b[0] == b'd') {
        let i = digits(b, eat(b, digits(b, 1), b"."));
        if tail(b, i) {
            return true;
        }
        // D scientific: '-'? digits '.' digits [Ee] '+' digits*
        let mut i = digits(b, eat(b, 1, b"-"));
        if i < b.len() && b[i] == b'.' {
            i = digits(b, i + 1);
            i = eat(b, i, b"Ee");
            if i < b.len() && b[i] == b'+' {
                return tail(b, digits(b, i + 1));
            }
        }
    }
    false
}
