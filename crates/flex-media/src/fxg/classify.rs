use super::tree::{FxgNode, parse_fxg_tree};
use std::collections::HashSet;

// ---------------------------------------------------------------------------
// Classification (mirrors svg.rs SvgSprite: what maps, what gates)
// ---------------------------------------------------------------------------

/// How one FXG leaf maps onto SWF constructs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FxgMapping {
    Shape,
    Definition,
    Reference,
    /// RichText/TextGraphic: lowers through a generated AS3
    /// wrapper class (`super::text`), never inline shapes.
    TextWrapper,
    Gated,
}

/// One mappable shape in the graphic.
#[derive(Debug, Clone)]
pub struct FxgShape {
    pub kind: &'static str,
    pub mapping: FxgMapping,
    pub fill: Option<FxgFill>,
    pub stroke: Option<FxgStroke>,
    pub note: Option<&'static str>,
}

/// Fill classification for one shape.
#[derive(Debug, Clone, PartialEq)]
pub enum FxgFill {
    Solid { r: u8, g: u8, b: u8, alpha: f32 },
    Linear { stops: usize, alpha: f32 },
    Radial { stops: usize, alpha: f32 },
}

/// Stroke classification for one shape.
#[derive(Debug, Clone, PartialEq)]
pub struct FxgStroke {
    pub weight_px: f32,
    pub gradient: bool,
}

/// Why a subtree cannot lower to `DefineShape` directly.
#[derive(Debug, Clone)]
pub struct FxgGate {
    pub element: &'static str,
    pub reason: &'static str,
}

/// Prototype graphic: canvas size plus classified shapes, shared
/// definitions, and gates.
#[derive(Debug, Clone, Default)]
pub struct FxgSprite {
    pub width: f32,
    pub height: f32,
    pub shapes: Vec<FxgShape>,
    pub definitions: Vec<String>,
    pub gates: Vec<FxgGate>,
}

/// Classify one FXG document (no SWF bytes; see [`fxg_to_swf`]).
pub fn transcode_fxg(bytes: &[u8]) -> Result<FxgSprite, String> {
    let root = parse_fxg_tree(bytes)?;
    if root.name != "Graphic" {
        return Err(format!("expected FXG Graphic root, saw {}", root.name));
    }
    let mut sprite = FxgSprite {
        width: root
            .attr("viewWidth")
            .or(root.attr("width"))
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.0),
        height: root
            .attr("viewHeight")
            .or(root.attr("height"))
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.0),
        ..FxgSprite::default()
    };
    let mut defs = HashSet::new();
    collect_definitions(&root, &mut defs);
    sprite.definitions = defs.iter().cloned().collect();
    sprite.definitions.sort();
    classify_children(&root, &defs, &mut sprite, 0)?;
    Ok(sprite)
}

fn collect_definitions(root: &FxgNode, defs: &mut HashSet<String>) {
    if root.name == "Definition"
        && let Some(name) = root.attr("name")
    {
        defs.insert(name.to_string());
    }
    for child in &root.children {
        collect_definitions(child, defs);
    }
}

fn classify_children(
    node: &FxgNode,
    defs: &HashSet<String>,
    sprite: &mut FxgSprite,
    depth: u8,
) -> Result<(), String> {
    if depth > 32 {
        return Err("FXG nesting too deep".to_string());
    }
    for child in &node.children {
        classify_node(child, defs, sprite, depth + 1)?;
    }
    Ok(())
}

fn classify_node(
    node: &FxgNode,
    defs: &HashSet<String>,
    sprite: &mut FxgSprite,
    depth: u8,
) -> Result<(), String> {
    match node.name.as_str() {
        "Group" => classify_group(node, defs, sprite, depth)?,
        "Library" => classify_children(node, defs, sprite, depth)?,
        "Definition" => {
            sprite.shapes.push(FxgShape {
                kind: "Definition",
                mapping: FxgMapping::Definition,
                fill: None,
                stroke: None,
                note: Some("shared art; lowers to its own DefineSprite"),
            });
            classify_children(node, defs, sprite, depth)?;
        }
        "Path" | "Rect" | "Ellipse" | "Line" => {
            let (fill, stroke) = classify_paint(node);
            sprite.shapes.push(FxgShape {
                kind: node_kind(node),
                mapping: FxgMapping::Shape,
                fill,
                stroke,
                note: None,
            });
        }
        "BitmapImage" | "BitmapGraphic" => {
            sprite.shapes.push(FxgShape {
                kind: "BitmapImage",
                mapping: FxgMapping::Gated,
                fill: None,
                stroke: None,
                note: Some(
                    "external raster source; resolved by the embed pipeline, not inline art",
                ),
            });
            gate(
                sprite,
                "BitmapImage",
                "external-source BitmapImage needs the embed pipeline (source= + mime); FXGTranscoder resolves it to a bitmap fill at link time",
            );
        }
        "fill"
        | "stroke"
        | "Private"
        | "metadata"
        | "mask"
        | "filters"
        | "SolidColor"
        | "LinearGradient"
        | "RadialGradient"
        | "SolidColorStroke"
        | "LinearGradientStroke"
        | "RadialGradientStroke"
        | "GradientEntry"
        | "BitmapFill" => {}
        "RichText" | "TextGraphic" => {
            sprite.shapes.push(FxgShape {
                kind: "text",
                mapping: FxgMapping::TextWrapper,
                fill: None,
                stroke: None,
                note: Some(
                    "generated RichText wrapper class (fxg::text); SWF keeps an empty sprite",
                ),
            });
        }
        "p" | "div" | "span" | "link" | "br" | "img" | "tab" | "tcy" => {
            sprite.shapes.push(FxgShape {
                kind: "text",
                mapping: FxgMapping::Gated,
                fill: None,
                stroke: None,
                note: Some("gated: text"),
            });
            gate(
                sprite,
                "text",
                "FXG text lowers through generated RichText/TextGraphic AS3 wrappers (FlexFXG2SWFTranscoder), never inline DefineShape text",
            );
        }
        other => {
            if defs.contains(other) {
                sprite.shapes.push(FxgShape {
                    kind: "Reference",
                    mapping: FxgMapping::Reference,
                    fill: None,
                    stroke: None,
                    note: Some("Definition use; inlined at the use transform"),
                });
            } else {
                gate(
                    sprite,
                    "element",
                    "unknown FXG element has no DefineShape mapping; children still walked",
                );
                classify_children(node, defs, sprite, depth)?;
            }
        }
    }
    Ok(())
}

fn classify_group(
    node: &FxgNode,
    defs: &HashSet<String>,
    sprite: &mut FxgSprite,
    depth: u8,
) -> Result<(), String> {
    if node.attr("maskType").is_some() || node.children.iter().any(|c| c.name == "mask") {
        gate(
            sprite,
            "mask",
            "FXG Group mask/maskType lowers through an AS3 wrapper in FlexFXG2SWFTranscoder, not a DefineShape",
        );
    }
    if node.children.iter().any(|c| c.name == "filters") {
        gate(
            sprite,
            "filter",
            "FXG filters (Blur/Glow/DropShadow) are raster effects; the reference shells them to AS3, no DefineShape equivalent",
        );
    }
    classify_children(node, defs, sprite, depth)
}

fn node_kind(node: &FxgNode) -> &'static str {
    match node.name.as_str() {
        "Path" => "Path",
        "Rect" => "Rect",
        "Ellipse" => "Ellipse",
        "Line" => "Line",
        _ => "shape",
    }
}

fn gate(sprite: &mut FxgSprite, element: &'static str, reason: &'static str) {
    if !sprite
        .gates
        .iter()
        .any(|g| g.element == element && g.reason == reason)
    {
        sprite.gates.push(FxgGate { element, reason });
    }
}

fn classify_paint(node: &FxgNode) -> (Option<FxgFill>, Option<FxgStroke>) {
    let mut fill = None;
    let mut stroke = None;
    for child in &node.children {
        match child.name.as_str() {
            "fill" => {
                for paint in &child.children {
                    fill = classify_fill(paint);
                }
            }
            "stroke" => {
                for paint in &child.children {
                    stroke = classify_stroke(paint);
                }
            }
            _ => {}
        }
    }
    (fill, stroke)
}

fn classify_fill(paint: &FxgNode) -> Option<FxgFill> {
    match paint.name.as_str() {
        "SolidColor" => {
            let (r, g, b) =
                parse_fxg_color(paint.attr("color").unwrap_or("#000000")).unwrap_or((0, 0, 0));
            Some(FxgFill::Solid {
                r,
                g,
                b,
                alpha: parse_f32(paint.attr("alpha"), 1.0),
            })
        }
        "LinearGradient" => Some(FxgFill::Linear {
            stops: paint
                .children
                .iter()
                .filter(|c| c.name == "GradientEntry")
                .count(),
            alpha: parse_f32(paint.attr("alpha"), 1.0),
        }),
        "RadialGradient" => Some(FxgFill::Radial {
            stops: paint
                .children
                .iter()
                .filter(|c| c.name == "GradientEntry")
                .count(),
            alpha: parse_f32(paint.attr("alpha"), 1.0),
        }),
        _ => None,
    }
}

fn classify_stroke(paint: &FxgNode) -> Option<FxgStroke> {
    match paint.name.as_str() {
        "SolidColorStroke" => Some(FxgStroke {
            weight_px: parse_f32(paint.attr("weight"), 1.0),
            gradient: false,
        }),
        "LinearGradientStroke" | "RadialGradientStroke" => Some(FxgStroke {
            weight_px: parse_f32(paint.attr("weight"), 1.0),
            gradient: true,
        }),
        _ => None,
    }
}

pub(crate) fn parse_f32(raw: Option<&str>, default: f32) -> f32 {
    raw.and_then(|v| v.parse().ok()).unwrap_or(default)
}

/// `#rgb` / `#rrggbb` (FXG `SolidColor.color`); named colors are rejected —
/// the SDK fixtures use hex only.
#[must_use]
pub fn parse_fxg_color(raw: &str) -> Option<(u8, u8, u8)> {
    let hex = raw.strip_prefix('#')?;
    match hex.len() {
        3 => {
            let v: Vec<u8> = hex
                .chars()
                .map(|c| c.to_digit(16).and_then(|d| u8::try_from(d * 17).ok()))
                .collect::<Option<Vec<_>>>()?;
            Some((v[0], v[1], v[2]))
        }
        6 => Some((
            u8::from_str_radix(&hex[0..2], 16).ok()?,
            u8::from_str_radix(&hex[2..4], 16).ok()?,
            u8::from_str_radix(&hex[4..6], 16).ok()?,
        )),
        _ => None,
    }
}
