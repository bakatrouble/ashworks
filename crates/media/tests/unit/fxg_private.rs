//! `FXGSAXScanner.validatePrivateElement`
//! (`modules/fxgutils/src/java/com/adobe/internal/fxg/sax/
//! FXGSAXScanner.java:574-612`) semantics through `validate_fxg`.
//!
//! Java calls the validator from `isSkippedElement`
//! (`FXGSAXScanner.java:451-467`), which `startElement`/`endElement`
//! invoke before any skipped-subtree return (`:157,353`), for every
//! element in a URI whose skipped set contains `Private` (the FXG
//! namespace in every handler). Rules ported here:
//! - a second `Private` anywhere throws `PrivateElementMultipleOccurrences`
//!   (`:583-588`), even nested inside the first;
//! - a first `Private` whose node stack is not `[Graphic]` (size 1)
//!   throws `PrivateElementNotChildOfGraphic` (`:589-595`);
//! - after `Private`, any non-`mask` start element outside a skipped
//!   subtree throws `PrivateElementNotLast` (`:597-611`); a `mask`
//!   start sets `inMaskAfterPrivateElement`, its end clears it
//!   (`:578-580,601-604`), so mask children and a following second
//!   `mask` are allowed but a later sibling is not.
//!
//! Messages are the `FXGException_en.properties:69-71` bundle texts as
//! resolved by `java.util.Properties` (the two "should/needs" values
//! retain their trailing space in the bundle; verified by loading the
//! file with `Properties.load`). Shapes mirror the recorded coverage
//! cases `mf-fxg-private-{duplicate,nested,order,mask}`.

use flex_media::fxg::validate_fxg;

const NS: &str = "http://ns.adobe.com/fxg/2008";

const MULTIPLE: &str = "Multiple occurrences of Private Element is not supported.";
const NOT_CHILD: &str = "Private Element should be a child of Graphic element. ";
const NOT_LAST: &str = "Private Element needs to be the last child of Graphic element. ";

fn doc(body: &str) -> String {
    format!(
        "<Graphic xmlns=\"{NS}\" version=\"2.0\" viewWidth=\"100\" viewHeight=\"100\">{body}</Graphic>"
    )
}

#[test]
fn duplicate_private_element_errors() {
    let body = concat!(
        "<Private><Rect width=\"10\" height=\"10\"/></Private>",
        "<Private><Rect width=\"20\" height=\"20\"/></Private>"
    );
    let err = validate_fxg(doc(body).as_bytes()).expect_err("second Private must fail");
    assert_eq!(err.message, MULTIPLE, "got: {}", err.message);
}

#[test]
fn duplicate_private_position_is_past_the_second_start_tag() {
    let text =
        format!("<Graphic xmlns=\"{NS}\" version=\"2.0\">\n  <Private/>\n  <Private/>\n</Graphic>");
    let err = validate_fxg(text.as_bytes()).expect_err("second Private must fail");
    assert_eq!(err.message, MULTIPLE, "got: {}", err.message);
    // Line 3, just past the 10-char empty-element tag after 2 spaces.
    assert_eq!(
        (err.line, err.col),
        (3, 13),
        "position of second <Private/>"
    );
}

#[test]
fn private_inside_a_group_errors_not_child_of_graphic() {
    let body = "<Group><Private><Rect width=\"10\" height=\"10\"/></Private></Group>";
    let err = validate_fxg(doc(body).as_bytes()).expect_err("nested Private must fail");
    assert_eq!(err.message, NOT_CHILD, "got: {}", err.message);
}

#[test]
fn private_inside_private_errors_multiple_occurrences() {
    // The seen-check runs before the stack check (`:585` before
    // `:591`), so nesting inside the first Private reports multiple
    // occurrences, not not-child-of-Graphic.
    let body = "<Private><Private><Rect width=\"10\" height=\"10\"/></Private></Private>";
    let err = validate_fxg(doc(body).as_bytes()).expect_err("nested Private must fail");
    assert_eq!(err.message, MULTIPLE, "got: {}", err.message);
}

#[test]
fn private_as_root_errors_not_child_of_graphic() {
    // Validation runs before the root-node check in `startElement`
    // (`:157` before `:185-205`), and the empty node stack is not
    // `[Graphic]`.
    let text = format!("<Private xmlns=\"{NS}\" version=\"2.0\"/>");
    let err = validate_fxg(text.as_bytes()).expect_err("root Private must fail");
    assert_eq!(err.message, NOT_CHILD, "got: {}", err.message);
}

#[test]
fn element_after_private_errors_not_last() {
    let body = concat!(
        "<Private><Rect width=\"10\" height=\"10\"/></Private>",
        "<Rect width=\"60\" height=\"40\"/>"
    );
    let err = validate_fxg(doc(body).as_bytes()).expect_err("sibling after Private must fail");
    assert_eq!(err.message, NOT_LAST, "got: {}", err.message);
}

#[test]
fn empty_private_element_still_counts() {
    // SAX fires start+end for `<Private/>`; the seen flag is set.
    let ok = doc("<Rect width=\"5\" height=\"5\"/><Private/>");
    validate_fxg(ok.as_bytes()).expect("trailing empty Private is valid");
    let err = validate_fxg(doc("<Private/><Rect width=\"5\" height=\"5\"/>").as_bytes())
        .expect_err("element after empty Private must fail");
    assert_eq!(err.message, NOT_LAST, "got: {}", err.message);
}

#[test]
fn last_child_private_skips_its_contents() {
    // Contents of a valid Private are skipped wholesale: bogus
    // elements and attributes inside never validate (`:159-160`).
    let body = concat!(
        "<Rect width=\"5\" height=\"5\"/>",
        "<Private><Bogus anything=\"1\"><Deep/></Bogus></Private>"
    );
    let ok = validate_fxg(doc(body).as_bytes()).expect("Private contents skipped");
    assert!(ok.warnings.is_empty(), "warnings: {:?}", ok.warnings);
}

#[test]
fn mask_after_private_is_valid() {
    // `mf-fxg-private-mask` shape: Private, then mask with content.
    let body = concat!(
        "<Private><Rect x=\"0\" y=\"0\" width=\"10\" height=\"10\"/></Private>",
        "<mask><Rect x=\"0\" y=\"0\" width=\"100\" height=\"50\"/></mask>"
    );
    validate_fxg(doc(body).as_bytes()).expect("mask after Private is valid");
}

#[test]
fn element_after_the_mask_errors_not_last() {
    // The mask end clears `inMaskAfterPrivateElement` (`:578-580`),
    // so the next sibling is judged again.
    let body = concat!(
        "<Private><Rect width=\"10\" height=\"10\"/></Private>",
        "<mask><Rect width=\"100\" height=\"50\"/></mask>",
        "<Rect width=\"60\" height=\"40\"/>"
    );
    let err = validate_fxg(doc(body).as_bytes()).expect_err("sibling after mask must fail");
    assert_eq!(err.message, NOT_LAST, "got: {}", err.message);
}

#[test]
fn second_mask_after_private_is_valid() {
    // Each mask end clears the flag and each mask start sets it
    // again (`:601-604`), so consecutive masks pass.
    let body = concat!(
        "<Private><Rect width=\"10\" height=\"10\"/></Private>",
        "<mask><Rect width=\"100\" height=\"50\"/></mask>",
        "<mask><Rect width=\"10\" height=\"10\"/></mask>"
    );
    validate_fxg(doc(body).as_bytes()).expect("second mask after Private is valid");
}

#[test]
fn empty_mask_after_private_clears_the_flag() {
    // `<mask/>` is a start+end pair in SAX: the end clears the flag,
    // so a following sibling still errors not-last.
    let body = concat!(
        "<Private><Rect width=\"10\" height=\"10\"/></Private>",
        "<mask/>",
        "<Rect width=\"60\" height=\"40\"/>"
    );
    let err = validate_fxg(doc(body).as_bytes()).expect_err("sibling after empty mask must fail");
    assert_eq!(err.message, NOT_LAST, "got: {}", err.message);
}
