#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "path-coordinate lowering to twips: canvas-bounded floats, segment counts tiny; casts cannot overflow"
)]
use super::classify::parse_f32;
use super::parse::parse_path_data;
use super::tree::FxgNode;

// ---------------------------------------------------------------------------
// Geometry: FXG leaves → absolute segment streams
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub(crate) enum Seg {
    Move(f32, f32),
    Line(f32, f32),
    Quad(f32, f32, f32, f32),
    Cubic(f32, f32, f32, f32, f32, f32),
    Close,
}

pub(crate) fn geometry_for(node: &FxgNode) -> Result<Vec<Seg>, String> {
    match node.name.as_str() {
        "Path" => {
            let data = node
                .attr("data")
                .ok_or_else(|| "Path needs data".to_string())?;
            parse_path_data(data)
        }
        "Rect" => {
            // Geometry is origin-based: `x`/`y` place the element through its
            // placement matrix (`Transform::from_attrs`), never in the shape.
            let (x, y) = (0.0, 0.0);
            let w = parse_f32(node.attr("width"), 0.0);
            let h = parse_f32(node.attr("height"), 0.0);
            Ok(vec![
                Seg::Move(x, y),
                Seg::Line(x + w, y),
                Seg::Line(x + w, y + h),
                Seg::Line(x, y + h),
                Seg::Close,
            ])
        }
        "Ellipse" => {
            // Four-bezier kappa approximation, then flattened at lowering.
            // Origin-based like `Rect`: the placement matrix carries `x`/`y`.
            let (x, y) = (0.0, 0.0);
            let w = parse_f32(node.attr("width"), 0.0);
            let h = parse_f32(node.attr("height"), 0.0);
            let kappa = 0.552_284_8;
            let (cx, cy) = (x + w / 2.0, y + h / 2.0);
            let (rx, ry) = (w / 2.0, h / 2.0);
            Ok(vec![
                Seg::Move(cx + rx, cy),
                Seg::Cubic(
                    cx + rx,
                    cy + kappa * ry,
                    cx + kappa * rx,
                    cy + ry,
                    cx,
                    cy + ry,
                ),
                Seg::Cubic(
                    cx - kappa * rx,
                    cy + ry,
                    cx - rx,
                    cy + kappa * ry,
                    cx - rx,
                    cy,
                ),
                Seg::Cubic(
                    cx - rx,
                    cy - kappa * ry,
                    cx - kappa * rx,
                    cy - ry,
                    cx,
                    cy - ry,
                ),
                Seg::Cubic(
                    cx + kappa * rx,
                    cy - ry,
                    cx + rx,
                    cy - kappa * ry,
                    cx + rx,
                    cy,
                ),
                Seg::Close,
            ])
        }
        "Line" => {
            let x1 = parse_f32(node.attr("xFrom"), 0.0);
            let y1 = parse_f32(node.attr("yFrom"), 0.0);
            let x2 = parse_f32(node.attr("xTo"), 0.0);
            let y2 = parse_f32(node.attr("yTo"), 0.0);
            Ok(vec![Seg::Move(x1, y1), Seg::Line(x2, y2)])
        }
        other => Err(format!("no geometry for {other}")),
    }
}
