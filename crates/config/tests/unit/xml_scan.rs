//! Differential fixtures for the quick-xml `xml_scan` helper
//! replacing the hand-rolled `str::find` scanners. Valid-input
//! cases keep the old behavior byte-for-byte (raw value slices);
//! malformed cases assert the new, documented deltas (each named
//! `delta_*` with the old outcome in its comment).

use ash_config::compat::wire::resolve_frames;
use ash_config::xml_scan::{section_block, single_tag, tag_values};

#[test]
fn valid_values_are_preserved_raw() {
    // Trimmed, empty dropped, attributes tolerated: unchanged.
    let text = "<r><uri> a </uri><uri></uri><uri x=\"1\">b</uri></r>";
    assert_eq!(tag_values(text, "uri"), ["a", "b"]);
    assert_eq!(single_tag(text, "uri").as_deref(), Some("a"));
    // Entities, CDATA and nested markup stay verbatim (no decode).
    assert_eq!(tag_values("<t>a &amp; b</t>", "t"), ["a &amp; b"]);
    assert_eq!(
        tag_values("<t><![CDATA[x & y]]></t>", "t"),
        ["<![CDATA[x & y]]>"]
    );
    assert_eq!(tag_values("<t>a<b>c</b>d</t>", "t"), ["a<b>c</b>d"]);
    // First-close wins for nested same-name tags (unchanged).
    assert_eq!(
        tag_values("<a>outer<a>inner</a>tail</a>", "a"),
        ["outer<a>inner"]
    );
    // Mismatched end tag does not close the block (unchanged:
    // the next literal </uri> supplied the old close).
    assert_eq!(
        tag_values("<uri>good</wrong><uri>two</uri>", "uri"),
        ["good</wrong><uri>two"]
    );
    // Unclosed trailing block is discarded, collected kept.
    assert_eq!(tag_values("<u>good</u><u>bad", "u"), ["good"]);
    // section_block returns the first raw body only (unchanged).
    let sections = "<frames><frame>1</frame></frames><frames><frame>2</frame></frames>";
    assert_eq!(
        section_block(sections, "frames").as_deref(),
        Some("<frame>1</frame>")
    );
}

#[test]
fn delta_prefix_tag_names_no_longer_match() {
    // Old: ['bad</framefoo><frame>good'] (prefix match).
    let text = "<framefoo>bad</framefoo><frame>good</frame>";
    assert_eq!(tag_values(text, "frame"), ["good"]);
}

#[test]
fn delta_quoted_gt_in_attribute() {
    // Old: ['b">v'] (naive find('>') ended the tag inside quotes).
    let text = "<path-element data-x=\"a>b\">v</path-element>";
    assert_eq!(tag_values(text, "path-element"), ["v"]);
}

#[test]
fn delta_commented_and_cdata_tags_no_longer_match() {
    // Old (unstripped wire path): ['bad', 'good'] for both.
    assert_eq!(
        tag_values("<!-- <uri>bad</uri> --><uri>good</uri>", "uri"),
        ["good"]
    );
    assert_eq!(
        tag_values("<x><![CDATA[<uri>bad</uri>]]></x><uri>good</uri>", "uri"),
        ["good"]
    );
}

#[test]
fn delta_self_closing_target_no_longer_captures_across() {
    // Old: ['<uri>good'] (captured to the next close tag).
    assert_eq!(tag_values("<uri/><uri>good</uri>", "uri"), ["good"]);
}

#[test]
fn delta_syntax_garbage_ends_the_scan() {
    // Old: ['good'] (find-based scan resumed after the garbage).
    assert!(tag_values("a < b <uri>good</uri>", "uri").is_empty());
    // Old: ['bad', 'good']; an unterminated comment is a syntax
    // error for quick-xml and ends the scan.
    assert!(tag_values("<!-- <uri>bad</uri> <uri>good</uri>", "uri").is_empty());
}

#[test]
fn wire_error_shapes_survive_malformed_blocks() {
    // Self-closing frame: old loop broke silently (no later
    // </frame>); still no BadFrameParameters error.
    let config = "<flex-config><frames><frame/></frames></flex-config>";
    let (_, errors) = resolve_frames(&[config], &[]);
    assert!(errors.is_empty(), "{errors:?}");
    // Empty (but closed) frame still errors like before.
    let config = "<flex-config><frames><frame></frame></frames></flex-config>";
    let (_, errors) = resolve_frames(&[config], &[]);
    assert_eq!(errors.len(), 1);
}

#[test]
fn locale_scan_keeps_append_self_closing_and_bare_text() {
    use ash_config::{CliOverrides, FlexConfig, TokenContext};
    let ctx = TokenContext::new("/sdk/frameworks", "flex");
    let resolve = |xml: &str| {
        FlexConfig::resolve(&[(xml, &ctx)], &CliOverrides::default())
            .unwrap()
            .compiler
            .locale
            .value
    };
    // Commented locale example does not count (stripped before,
    // with quick-xml events now).
    let commented = "<flex-config><compiler>\
        <!-- <locale><locale-element>zz_ZZ</locale-element></locale> -->\
        <locale><locale-element>fr_FR</locale-element></locale>\
        </compiler></flex-config>";
    assert_eq!(resolve(commented), ["fr_FR"]);
    // Self-closing locale is a reset occurrence (clears the
    // defaults layer), then a bare-text locale supplies a value:
    // old scanner outcomes, preserved.
    let reset = "<flex-config><compiler><locale/>\
        <locale>bare_VALUE</locale></compiler></flex-config>";
    assert_eq!(resolve(reset), ["bare_VALUE"]);
}
