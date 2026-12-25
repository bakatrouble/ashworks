//! Shared helpers for morph-emission tests: inspect
//! `DefineMorphShape` definitions and placement ratios, and
//! evaluate paired start/end geometry at a progress ratio.

use ash_xfl_compile::Lowerer;

pub(super) fn morph_defs(lowerer: &Lowerer<'_>) -> Vec<swf::DefineMorphShape> {
    lowerer
        .defs()
        .iter()
        .filter_map(|t| match t {
            swf::Tag::DefineMorphShape(m) => Some((**m).clone()),
            _ => None,
        })
        .collect()
}

pub(super) fn single_morph(lowerer: &Lowerer<'_>) -> swf::DefineMorphShape {
    let mut morphs = morph_defs(lowerer);
    assert_eq!(morphs.len(), 1, "one morph definition expected");
    morphs.remove(0)
}

/// Morph placement ratio sequence from all PlaceObject tags
/// (DefineSprite sub-tags and root timeline tags), in tag order.
pub(super) fn placed_morph_ratios(lowerer: &Lowerer<'_>) -> Vec<u16> {
    fn scan(tags: &[swf::Tag<'_>], out: &mut Vec<u16>) {
        for tag in tags {
            match tag {
                swf::Tag::PlaceObject(p) => {
                    if let Some(ratio) = p.ratio {
                        out.push(ratio);
                    }
                }
                swf::Tag::DefineSprite(sprite) => scan(&sprite.tags, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    scan(lowerer.defs(), &mut out);
    out
}

/// Interpolated outline points of a morph at progress `p`
/// (0..=1) over paired start/end shape records.
pub(super) fn morph_points_at(morph: &swf::DefineMorphShape, p: f64) -> Vec<(i32, i32)> {
    let mut start_pen = (0i32, 0i32);
    let mut end_pen = (0i32, 0i32);
    let mut points = Vec::new();
    let lerp = |a: (i32, i32), b: (i32, i32)| -> (i32, i32) {
        let x = f64::from(a.0) + (f64::from(b.0) - f64::from(a.0)) * p;
        let y = f64::from(a.1) + (f64::from(b.1) - f64::from(a.1)) * p;
        let round = |v: f64| v.round().to_string().parse::<i32>().unwrap();
        (round(x), round(y))
    };
    for (a, b) in morph.start.shape.iter().zip(&morph.end.shape) {
        match (a, b) {
            (swf::ShapeRecord::StyleChange(sa), swf::ShapeRecord::StyleChange(sb)) => {
                if let Some(mv) = sa.move_to {
                    start_pen = (mv.x.get(), mv.y.get());
                }
                if let Some(mv) = sb.move_to {
                    end_pen = (mv.x.get(), mv.y.get());
                }
                if sa.move_to.is_some() && sb.move_to.is_some() {
                    points.push(lerp(start_pen, end_pen));
                }
            }
            (
                swf::ShapeRecord::StraightEdge { delta: da },
                swf::ShapeRecord::StraightEdge { delta: db },
            ) => {
                start_pen = (start_pen.0 + da.dx.get(), start_pen.1 + da.dy.get());
                end_pen = (end_pen.0 + db.dx.get(), end_pen.1 + db.dy.get());
                points.push(lerp(start_pen, end_pen));
            }
            (
                swf::ShapeRecord::CurvedEdge {
                    control_delta: ca,
                    anchor_delta: aa,
                },
                swf::ShapeRecord::CurvedEdge {
                    control_delta: cb,
                    anchor_delta: ab,
                },
            ) => {
                start_pen = (
                    start_pen.0 + ca.dx.get() + aa.dx.get(),
                    start_pen.1 + ca.dy.get() + aa.dy.get(),
                );
                end_pen = (
                    end_pen.0 + cb.dx.get() + ab.dx.get(),
                    end_pen.1 + cb.dy.get() + ab.dy.get(),
                );
                points.push(lerp(start_pen, end_pen));
            }
            _ => panic!("morph record layouts must pair"),
        }
    }
    points
}

pub(super) fn morph_bounds_at(morph: &swf::DefineMorphShape, p: f64) -> (i32, i32, i32, i32) {
    let points = morph_points_at(morph, p);
    let x_min = points.iter().map(|p| p.0).min().unwrap_or(0);
    let x_max = points.iter().map(|p| p.0).max().unwrap_or(0);
    let y_min = points.iter().map(|p| p.1).min().unwrap_or(0);
    let y_max = points.iter().map(|p| p.1).max().unwrap_or(0);
    (x_min, y_min, x_max, y_max)
}
