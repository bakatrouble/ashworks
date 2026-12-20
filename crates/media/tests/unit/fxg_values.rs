//! FXG attribute *value* validation and first-error order
//! (`FXGSAXScanner.java:224-235` attribute loop, per-node
//! `setAttribute` parsers in `DOMParserHelper`/`TextHelper`).
//!
//! Java parses each attribute value as the SAX scanner reaches
//! it, interleaved with the unknown-attribute check, so the
//! FIRST error in document order wins — including bad values
//! on earlier elements/attributes over structural errors later
//! on. Shapes mirror the recorded `mf-fxg-sax-invalid` case
//! (bad width numeric, bad color, unknown element, bad text
//! enums in one document) and its single-problem reductions,
//! all probed against the reference compiler: every message
//! below is the reference's exact first error.

use flex_media::fxg::validate_fxg;

const NS: &str = "http://ns.adobe.com/fxg/2008";

fn doc(body: &str) -> String {
    format!("<Graphic xmlns=\"{NS}\" version=\"2.0\">{body}</Graphic>")
}

fn first_error(xml: &str) -> flex_media::fxg::FxgError {
    validate_fxg(xml.as_bytes()).expect_err("document must fail validation")
}

#[test]
fn recorded_case_first_error_is_the_width_numeric() {
    // The mf-fxg-sax-invalid document: four problems in order
    // (width numeric, color, unknown element, text enums). The
    // reference reports the width (line 3); the pre-fix port
    // reported the line-6 unknown element.
    let text = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <Graphic version=\"2.0\" xmlns=\"{NS}\" xmlns:bogus=\"urn:bogus\">\n\
         \x20 <Rect width=\"not-a-number\" height=\"40\">\n\
         \x20   <fill><SolidColor color=\"no-such-color\"/></fill>\n\
         \x20 </Rect>\n\
         \x20 <bogus:Unknown width=\"10\" height=\"10\"/>\n\
         </Graphic>"
    );
    let err = first_error(&text);
    assert_eq!(err.line, 3, "first error must be on the Rect line");
    assert_eq!(
        err.message,
        "Attribute 'width' contains invalid numeric value 'not-a-number' - must be a double value.",
        "got: {}",
        err.message
    );
}

#[test]
fn bad_value_beats_later_unknown_element() {
    let body = concat!(
        "<Rect width=\"not-a-number\" height=\"40\"/>",
        "<bogus:Unknown xmlns:bogus=\"urn:bogus\" width=\"10\" height=\"10\"/>"
    );
    let err = first_error(&doc(body));
    assert!(
        err.message.contains("invalid numeric value 'not-a-number'"),
        "got: {}",
        err.message
    );
}

#[test]
fn attribute_order_decides_between_value_and_name_errors() {
    // Same element, both orders (probed): whichever attribute
    // the SAX loop reaches first throws first.
    let bad_first = doc("<Rect width=\"not-a-number\" bogusAttr=\"1\" height=\"40\"/>");
    let err = first_error(&bad_first);
    assert!(
        err.message.contains("invalid numeric value 'not-a-number'"),
        "bad value first must win, got: {}",
        err.message
    );
    let name_first = doc("<Rect bogusAttr=\"1\" width=\"not-a-number\" height=\"40\"/>");
    let err = first_error(&name_first);
    assert_eq!(
        err.message,
        "Attribute 'bogusAttr' not supported by node 'Rect'."
    );
}

#[test]
fn color_value_validated() {
    let body = "<Rect width=\"10\" height=\"40\"><fill><SolidColor color=\"no-such-color\"/></fill></Rect>";
    let err = first_error(&doc(body));
    assert_eq!(
        err.message,
        "Attribute 'color' contains malformed color value 'no-such-color' - must be of the form '#RRGGBB'."
    );
}

#[test]
fn numeric_kinds_messages() {
    // Double (alphaabc/width), ranged double with Java
    // MessageFormat bound rendering, boolean, integer.
    let err = first_error(&doc("<Rect width=\"1\" height=\"1\" alpha=\"abc\"/>"));
    assert_eq!(
        err.message,
        "Attribute 'alpha' contains invalid numeric value 'abc' - must be a double value."
    );
    let err = first_error(&doc("<Rect width=\"1\" height=\"1\" alpha=\"2\"/>"));
    assert_eq!(
        err.message,
        "Attribute 'alpha' contains invalid value '2' - must be greater than or equal to '0' and less than or equal to '1'."
    );
    let err = first_error(&doc("<Rect width=\"1\" height=\"1\" visible=\"yes\"/>"));
    assert_eq!(
        err.message,
        "Attribute 'visible' contains invalid boolean value 'yes' - must be 'true' or 'false', case sensitive."
    );
    let err = first_error(&doc(
        "<BlurFilter blurX=\"1\" blurY=\"1\" quality=\"abc\"/>",
    ));
    assert_eq!(
        err.message,
        "Attribute 'quality' contains invalid numeric value 'abc' - must be an integer value."
    );
}

#[test]
fn ranged_int_message_shifts_like_java() {
    // Java parseInt ranged passes (value, min, max) into the
    // 4-slot OutOfRangeValue template (DOMParserHelper.java:353):
    // the reference renders the shifted text with a literal {3}.
    let body = "<Rect width=\"1\" height=\"1\"><filters><BlurFilter blurX=\"1\" blurY=\"1\" quality=\"9\"/></filters></Rect>";
    let err = first_error(&doc(body));
    assert_eq!(
        err.message,
        "Attribute '9' contains invalid value '1' - must be greater than or equal to '3' and less than or equal to '{3}'."
    );
}

#[test]
fn grouped_range_bounds_render_like_messageformat() {
    let body = concat!(
        "<RichText width=\"1\" height=\"1\"><content><div>",
        "<p paragraphSpaceBefore=\"2000\">x</p></div></content></RichText>"
    );
    let err = first_error(&doc(body));
    assert_eq!(
        err.message,
        "Attribute 'paragraphSpaceBefore' contains invalid value '2000' - must be greater than or equal to '0' and less than or equal to '1,000'."
    );
}

#[test]
fn rect_radius_negative_and_non_numeric() {
    let err = first_error(&doc("<Rect width=\"1\" height=\"1\" radiusX=\"-1\"/>"));
    assert_eq!(err.message, "RadiusX and RadiusY must be greater than 0.");
    let err = first_error(&doc("<Rect width=\"1\" height=\"1\" radiusX=\"abc\"/>"));
    assert_eq!(
        err.message,
        "Attribute 'radiusX' contains invalid numeric value 'abc' - must be a double value."
    );
    // Zero is allowed by the Java `< 0` check.
    validate_fxg(doc("<Rect width=\"1\" height=\"1\" radiusX=\"0\"/>").as_bytes())
        .expect("radiusX=0 is valid");
}

#[test]
fn custom_enum_getters() {
    let err = first_error(&doc("<Path data=\"M0 0\" winding=\"bogus\"/>"));
    assert_eq!(err.message, "Unknown winding value 'bogus'.");
    let body = "<Rect width=\"1\" height=\"1\"><stroke><SolidColorStroke caps=\"bogus\" weight=\"1\"/></stroke></Rect>";
    let err = first_error(&doc(body));
    assert_eq!(err.message, "Unsupported caps setting 'bogus'");
    let body =
        "<Rect width=\"1\" height=\"1\"><filters><BevelFilter type=\"bogus\"/></filters></Rect>";
    let err = first_error(&doc(body));
    assert_eq!(err.message, "Unknown bevel type 'bogus'.");
    let body = "<Rect width=\"1\" height=\"1\"><fill><LinearGradient interpolationMethod=\"bogus\"/></fill></Rect>";
    let err = first_error(&doc(body));
    assert_eq!(err.message, "Unknown interpolation method 'bogus'.");
}

#[test]
fn color_matrix_tokens() {
    let bad = "<Rect width=\"1\" height=\"1\"><filters><ColorMatrixFilter matrix=\"1,x,3\"/></filters></Rect>";
    let err = first_error(&doc(bad));
    assert_eq!(
        err.message,
        "Invalid color matrix value '1,x,3' - must be a comma delimited String of 20 numbers."
    );
    // Fewer than 20 numbers is accepted (zero-padded).
    let ok = "<Rect width=\"1\" height=\"1\"><filters><ColorMatrixFilter matrix=\"1,2,3\"/></filters></Rect>";
    validate_fxg(doc(ok).as_bytes()).expect("short color matrix is valid");
}

#[test]
fn text_enums_and_smart_numeric_words() {
    let body = "<RichText width=\"100\" height=\"20\" whiteSpaceCollapse=\"bogus\"><content><div><p>text</p></div></content></RichText>";
    let err = first_error(&doc(body));
    assert_eq!(err.message, "Unknown white space collapse 'bogus'.");

    let body = "<RichText width=\"100\" height=\"20\" backgroundAlpha=\"9\"><content><div><p>x</p></div></content></RichText>";
    let err = first_error(&doc(body));
    assert_eq!(err.message, "Unknown background alpha '9'.");

    let body = "<RichText width=\"100\" height=\"20\"><content><div columnCount=\"99\"><p>x</p></div></content></RichText>";
    let err = first_error(&doc(body));
    assert_eq!(err.message, "Unknown column count '99'.");

    let body = "<RichText width=\"100\" height=\"20\"><content><div><p><span baselineShift=\"bogus\">x</span></p></div></content></RichText>";
    let err = first_error(&doc(body));
    assert_eq!(err.message, "Unknown baseline shift 'bogus'.");
}

#[test]
fn percent_forms() {
    // Percent-suffixed values parse against the percent range;
    // failures render InvalidPercentValue with the raw value.
    let ok = "<RichText width=\"100\" height=\"20\"><content><div><p><span lineHeight=\"120%\" baselineShift=\"50%\">x</span></p></div></content></RichText>";
    validate_fxg(doc(ok).as_bytes()).expect("in-range percents are valid");
    let body = "<RichText width=\"100\" height=\"20\"><content><div><p><span lineHeight=\"5000%\">x</span></p></div></content></RichText>";
    let err = first_error(&doc(body));
    assert_eq!(
        err.message,
        "Attribute 'lineHeight' contains invalid percent value '5000%'."
    );
}

#[test]
fn tab_stops_validated() {
    let body = "<RichText width=\"100\" height=\"20\"><content><div><p tabStops=\"bogus!!\">x</p></div></content></RichText>";
    let err = first_error(&doc(body));
    assert_eq!(err.message, "Malformed tab stops 'bogus!!'.");
    let ok = "<RichText width=\"100\" height=\"20\"><content><div><p tabStops=\"S10 D20|x 30\">x</p></div></content></RichText>";
    validate_fxg(doc(ok).as_bytes()).expect("well-formed tab stops are valid");
}

#[test]
fn blend_and_mask_tier_rules_by_version() {
    // FXG 2.0: PixelBender blend modes and luminosity mask pass.
    validate_fxg(
        doc("<Rect width=\"1\" height=\"1\" blendMode=\"softlight\" maskType=\"luminosity\"/>")
            .as_bytes(),
    )
    .expect("v2 tier-2 blend + luminosity mask valid");
    let v1 = |body: &str| format!("<Graphic xmlns=\"{NS}\" version=\"1.0\">{body}</Graphic>");
    let err = first_error(&v1(
        "<Rect width=\"1\" height=\"1\" blendMode=\"softlight\"/>",
    ));
    assert_eq!(err.message, "Unknown blend mode 'softlight'.");
    let err = first_error(&v1(
        "<Rect width=\"1\" height=\"1\" maskType=\"luminosity\"/>",
    ));
    assert_eq!(err.message, "Unknown maskType 'luminosity'.");
    let err = first_error(&doc("<Rect width=\"1\" height=\"1\" blendMode=\"bogus\"/>"));
    assert_eq!(err.message, "Unknown blend mode 'bogus'.");
}

#[test]
fn definition_name_identifier_validated() {
    let body = "<Library><Definition name=\"9bad\"><Rect width=\"1\" height=\"1\"/></Definition></Library>";
    let err = first_error(&doc(body));
    assert_eq!(err.message, "Invalid identifier format.");
}

#[test]
fn valid_values_across_kinds_pass() {
    // Guard against over-strict tables: one document touching
    // every kind family with Java-valid values (recorded-case
    // shapes with values repaired).
    let body = concat!(
        "<Rect width=\"10.5\" height=\"40\" radiusX=\"0\" alpha=\"0.5\" rotation=\"-90\" ",
        "scaleX=\"1e2\" visible=\"true\" blendMode=\"softlight\" maskType=\"luminosity\">",
        "<fill><LinearGradient spreadMethod=\"reflect\" interpolationMethod=\"linearRGB\" x=\"0\" y=\"0\">",
        "<GradientEntry color=\"#FF0000\" ratio=\"0.25\" alpha=\"1\"/>",
        "</LinearGradient></fill>",
        "<stroke><SolidColorStroke color=\"#00FF00\" weight=\"2\" caps=\"round\" joints=\"miter\" ",
        "scaleMode=\"normal\" pixelHinting=\"false\" miterLimit=\"4\"/></stroke>",
        "<filters><DropShadowFilter angle=\"45\" distance=\"2\" blurX=\"1\" blurY=\"1\" ",
        "color=\"#000000\" alpha=\"0.5\" quality=\"2\" inner=\"true\" knockout=\"false\" hideObject=\"true\" strength=\"1\"/></filters>",
        "<transform><ColorTransform redMultiplier=\"0.5\" alphaOffset=\"-10\"/></transform>",
        "</Rect>",
        "<RichText width=\"100\" height=\"20\" backgroundColor=\"transparent\" backgroundAlpha=\"inherit\" ",
        "baselineShift=\"superscript\" whiteSpaceCollapse=\"preserve\" kerning=\"auto\" fontSize=\"12\" ",
        "lineHeight=\"120%\" textAlpha=\"0.9\" columnCount=\"auto\" paddingTop=\"inherit\" ",
        "firstBaselineOffset=\"auto\" tabStops=\"S10 20\">",
        "<content><div><p><span lineHeight=\"150%\">text</span></p></div></content>",
        "</RichText>",
        "<Private><Rect width=\"1\" height=\"1\"/></Private>"
    );
    let ok = validate_fxg(doc(body).as_bytes()).expect("all-valid document must pass");
    assert!(ok.warnings.is_empty(), "warnings: {:?}", ok.warnings);
}
