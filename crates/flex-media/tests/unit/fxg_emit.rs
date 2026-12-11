//! FXG lowering structure: shape placement, bitmap-fill gates and group
//! sprites (public API only).

use flex_media::fxg::*;

/// `cm-v-fxg-00` view: a 50×50 solid rect at (10, 10) with `#FF0000` α0.8.
const VIEW_X0: &str = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\" viewWidth=\"100\" viewHeight=\"100\"><Rect x=\"10\" y=\"10\" width=\"50\" height=\"50\"><fill><SolidColor color=\"#FF0000\" alpha=\"0.8\"/></fill></Rect></Graphic>";

#[test]
fn rect_shape_is_origin_based_and_placement_carries_position() {
    // Reference (`DefineShape4` of the `cm-v-fxg-00` view): bounds
    // (0, 1000, 0, 1000) twips, one solid fill, no line styles, and the
    // placement translates by (200, 200) twips (x = y = 10 px). The
    // position must live only in the matrix, never in the shape records.
    let swf = fxg_to_swf(VIEW_X0.as_bytes(), 1).expect("emit view");
    assert_eq!(swf.main.shapes.len(), 1);
    let shape = &swf.main.shapes[0];
    let b = &shape.shape_bounds;
    assert_eq!(
        (b.x_min.get(), b.x_max.get(), b.y_min.get(), b.y_max.get()),
        (0, 1000, 0, 1000)
    );
    assert_eq!(shape.styles.fill_styles.len(), 1);
    assert!(shape.styles.line_styles.is_empty());
    assert!(
        shape.shape.iter().all(|record| !matches!(
            record,
            swf::ShapeRecord::StyleChange(change) if change.new_styles.is_some()
        )),
        "style arrays belong to the shape header, not to a StyleChange"
    );
    let place = &swf.main.placements[0];
    assert_eq!((place.matrix.tx.get(), place.matrix.ty.get()), (200, 200));
}

#[test]
fn bitmap_fill_leaf_gates_without_failing_the_view() {
    // `cm-v-fxg-10`: a `BitmapFill` leaf must not abort the whole asset (the
    // reference compiles it). The leaf is gated; sibling art still emits.
    let text = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><Rect x=\"10\" y=\"10\" width=\"30\" height=\"30\"><fill><BitmapFill source=\"@Embed('a.png')\"/></fill></Rect><Rect x=\"50\" y=\"50\" width=\"10\" height=\"10\"><fill><SolidColor color=\"#00FF00\"/></fill></Rect></Graphic>";
    let swf = fxg_to_swf(text.as_bytes(), 1).expect("bitmap fill gates, not errors");
    assert_eq!(swf.main.shapes.len(), 1, "only the solid leaf emits");
    assert!(swf.main.gates.iter().any(|g| g.element == "BitmapFill"));
}

/// `cm-v-fxg-04` view: a group with a rect and an ellipse.
const VIEW_X4: &str = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\" viewWidth=\"100\" viewHeight=\"100\"><Group><Rect x=\"5\" y=\"55\" width=\"20\" height=\"20\"><fill><SolidColor color=\"#123456\"/></fill></Rect><Ellipse x=\"30\" y=\"55\" width=\"20\" height=\"20\"><fill><SolidColor color=\"#654321\"/></fill></Ellipse></Group></Graphic>";

#[test]
fn group_lowers_to_its_own_sprite_before_the_root() {
    // Reference (`cm-v-fxg-04`): shape 1 (rect), shape 2 (ellipse), sprite 3
    // (the group: two placements, framecount 0), sprite 4 (the view: one
    // placement of sprite 3). Children are defined before the sprite placing
    // them; the root sprite is last.
    let swf = fxg_to_swf(VIEW_X4.as_bytes(), 1).expect("emit group view");
    assert_eq!(swf.main.shapes.len(), 2);
    assert_eq!(swf.main.groups.len(), 1);
    assert_eq!(swf.main.groups[0].placements.len(), 2);
    assert_eq!(swf.main.placements.len(), 1);
    assert_eq!(swf.main.placements[0].target, FxgTarget::Group(0));
    assert_eq!(
        swf.main.order,
        vec![FxgPiece::Shape(0), FxgPiece::Shape(1), FxgPiece::Group(0)]
    );
}
