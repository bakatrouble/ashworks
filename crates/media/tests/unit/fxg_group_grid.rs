//! `Group` scale-grid + rotation rejection (Java
//! `GroupNode.setAttribute`, `GroupNode.java:160-163`): defining
//! a scale grid (`scaleGrid{Left,Top,Right,Bottom}`) while
//! `rotation` is set throws `InvalidScaleGridRotationAttribute`
//! ("A Group that defines scale grid cannot specify rotation
//! attribute.", `FXGException_en.properties:43`). The check runs
//! per attribute in document order, after that attribute's value
//! parse — mirroring the SAX validator attr loop. Root `Graphic`
//! has no such check (its `rotation` is an unsupported attribute).

use flex_media::fxg::{fxg_to_swf, validate_fxg};

const NS: &str = "http://ns.adobe.com/fxg/2008";
const GRIDROT: &str = "A Group that defines scale grid cannot specify rotation attribute.";
const RECT: &str = "<Rect width=\"40\" height=\"30\"/>";

fn doc(body: &str) -> String {
    format!("<Graphic xmlns=\"{NS}\" version=\"2.0\">{body}</Graphic>")
}

#[test]
fn group_scale_grid_with_rotation_errors() {
    let err = validate_fxg(
        doc(&format!(
            "<Group scaleGridLeft=\"10\" rotation=\"45\">{RECT}</Group>"
        ))
        .as_bytes(),
    )
    .expect_err("grid+rotation must fail");
    assert_eq!(err.message, GRIDROT, "got: {}", err.message);
    // Line 1, at the Group start tag end (61-char Graphic prefix
    // + 41-char Group tag; matches the reference SAX locator).
    assert_eq!((err.line, err.col), (1, 101), "position past <Group ...>");
}

#[test]
fn group_rotation_before_scale_grid_errors() {
    let err = validate_fxg(
        doc(&format!(
            "<Group rotation=\"45\" scaleGridLeft=\"10\">{RECT}</Group>"
        ))
        .as_bytes(),
    )
    .expect_err("rotation+grid must fail in either order");
    assert_eq!(err.message, GRIDROT, "got: {}", err.message);
}

#[test]
fn group_scale_grid_with_zero_rotation_errors() {
    // Java `rotationSet` is set by attribute presence, not value.
    let err = validate_fxg(
        doc(&format!(
            "<Group scaleGridTop=\"5\" rotation=\"0\">{RECT}</Group>"
        ))
        .as_bytes(),
    )
    .expect_err("rotation=0 still counts as set");
    assert_eq!(err.message, GRIDROT, "got: {}", err.message);
}

#[test]
fn group_scale_grid_alone_and_rotation_alone_validate() {
    for body in [
        format!("<Group scaleGridLeft=\"10\">{RECT}</Group>"),
        format!("<Group rotation=\"45\">{RECT}</Group>"),
        format!("<Group scaleX=\"2\" scaleY=\"2\">{RECT}</Group>"),
    ] {
        validate_fxg(doc(&body).as_bytes()).expect("single-kind attrs validate");
    }
}

#[test]
fn root_graphic_rotation_is_unsupported_not_gridrot() {
    // `GraphicNode` has no rotation/grid check; `rotation` simply
    // is not a supported Graphic attribute (both compilers agree).
    let text = format!(
        "<Graphic xmlns=\"{NS}\" version=\"2.0\" scaleGridLeft=\"10\" rotation=\"45\">{RECT}</Graphic>"
    );
    let err = validate_fxg(text.as_bytes()).expect_err("root rotation must fail");
    assert_eq!(
        err.message, "Attribute 'rotation' not supported by node 'Graphic'.",
        "got: {}",
        err.message
    );
}

#[test]
fn bad_rotation_value_before_grid_wins() {
    // Java parses `rotation` (super.setAttribute) before the
    // pair check can trigger: the numeric error comes first.
    let err = validate_fxg(
        doc(&format!(
            "<Group rotation=\"abc\" scaleGridLeft=\"10\">{RECT}</Group>"
        ))
        .as_bytes(),
    )
    .expect_err("bad rotation value must fail");
    assert_eq!(
        err.message,
        "Attribute 'rotation' contains invalid numeric value 'abc' - must be a double value.",
        "got: {}",
        err.message
    );
}

#[test]
fn gridrot_before_later_bad_value_wins() {
    // The pair completes at `rotation`; a malformed later
    // scaleGrid attr is never reached.
    let err = validate_fxg(
        doc(&format!(
            "<Group scaleGridLeft=\"10\" rotation=\"45\" scaleGridTop=\"abc\">{RECT}</Group>"
        ))
        .as_bytes(),
    )
    .expect_err("grid+rotation must fail before later bad value");
    assert_eq!(err.message, GRIDROT, "got: {}", err.message);
}

#[test]
fn definition_group_grid_rotation_errors() {
    let err = validate_fxg(
        doc(&format!(
            "<Library><Definition name=\"MyDef\"><Group scaleGridLeft=\"10\" rotation=\"45\">{RECT}</Group></Definition></Library>"
        ))
        .as_bytes(),
    )
    .expect_err("definition group grid+rotation must fail");
    assert_eq!(err.message, GRIDROT, "got: {}", err.message);
}

#[test]
fn direct_api_group_grid_rotation_aborts() {
    // Java DOM parse throws during transcode; the direct emit
    // API mirrors the abort (compile path rejects in validator).
    let view = doc(&format!(
        "<Group scaleGridLeft=\"10\" rotation=\"45\">{RECT}</Group>"
    ));
    let err = fxg_to_swf(view.as_bytes(), 1).expect_err("direct API must abort");
    assert_eq!(err, GRIDROT);
}

#[test]
fn direct_api_masked_group_grid_rotation_aborts() {
    let view = doc(&format!(
        "<Group scaleGridLeft=\"10\" rotation=\"45\"><mask><Group>{RECT}</Group></mask>{RECT}</Group>"
    ));
    let err = fxg_to_swf(view.as_bytes(), 1).expect_err("masked direct API must abort");
    assert_eq!(err, GRIDROT);
}

#[test]
fn direct_api_group_scale_grid_alone_lowers() {
    let view = doc(&format!("<Group scaleGridLeft=\"10\">{RECT}</Group>"));
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("grid alone lowers");
    assert_eq!(swf.main.groups[0].scaling_grid, Some((10.0, 0.0, 0.0, 0.0)));
}
