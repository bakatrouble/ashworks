//! Unit tests for `flex_media::name_hash` (public API only).
use flex_media::name_hash::*;
#[test]
fn name_hash_is_fnv1a() {
    // FNV-1a 32 over UTF-8 bytes (offset basis for the empty
    // string); identical twin vectors live in `flex-css` tests.
    assert_eq!(name_hash(""), 2_166_136_261);
    assert_eq!(name_hash("Assets.swf"), 3_599_498_798);
    assert_eq!(name_hash("source"), 466_561_496);
    assert_eq!(name_hash("symbol"), 4_093_333_969);
    assert_eq!(name_hash("original"), 2_838_203_250);
    assert_eq!(name_hash("_resolvedSource"), 3_214_502_355);
    // Non-BMP input hashes its UTF-8 bytes (deterministic).
    assert_eq!(name_hash("A\u{1F600}"), 2_493_593_489);
}

/// Resolved `Assets.swf` source at the bless flexlib: the
/// `VirtualZipFile` name `<framework.swc path>$Assets.swf`, after
/// `'\'` -> `'/'`. Its FNV-1a segment is `2556646802`. This is a
/// hash test vector (the expected digest is computed over this
/// exact string), not a filesystem lookup -- kept verbatim.
const BLESSED_RESOLVED_SOURCE: &str =
    "/home/user/Applications/apache-flex-sdk-4.16.1-bin/frameworks/libs/framework.swc$Assets.swf";

#[test]
fn resolved_source_hash_matches_fnv1a() {
    for (resolved, expected) in [
        (BLESSED_RESOLVED_SOURCE, 2_556_646_802),
        ("framework.swc$Assets.swf", 1_204_108_557),
        ("/j/framework.swc$Assets.swf", 1_206_821_481),
        ("frameworks/libs/framework.swc$Assets.swf", 2_054_568_178),
        (
            "C:/sdk/frameworks/libs/framework.swc$Assets.swf",
            1_426_897_539,
        ),
        ("/sdk/libs/framework.swc$icons.swf", 1_263_243_489),
    ] {
        assert_eq!(name_hash(resolved), expected, "{resolved}");
    }
}

#[test]
fn css_names_match_stable_hash() {
    // The five `spark-hello-world` cursor embed names under the
    // stable naming hash (same-compile generated bindings; the
    // comparator masks the digit segments against Java output).
    assert_eq!(name_hash(BLESSED_RESOLVED_SOURCE), 2_556_646_802);
    for (symbol, expected) in [
        (
            "mx.skins.cursor.BusyCursor",
            "_class_embed_css_Assets_swf_2556646802_mx_skins_cursor_BusyCursor_2413959879",
        ),
        (
            "mx.skins.cursor.DragCopy",
            "_class_embed_css_Assets_swf_2556646802_mx_skins_cursor_DragCopy_665165075",
        ),
        (
            "mx.skins.cursor.DragLink",
            "_class_embed_css_Assets_swf_2556646802_mx_skins_cursor_DragLink_3871604520",
        ),
        (
            "mx.skins.cursor.DragMove",
            "_class_embed_css_Assets_swf_2556646802_mx_skins_cursor_DragMove_2231079331",
        ),
        (
            "mx.skins.cursor.DragReject",
            "_class_embed_css_Assets_swf_2556646802_mx_skins_cursor_DragReject_4216356905",
        ),
    ] {
        assert_eq!(
            class_embed_css_name("Assets.swf", symbol, BLESSED_RESOLVED_SOURCE),
            expected,
            "{symbol}"
        );
    }
}

#[test]
fn css_name_derives_resolved_hash_segment() {
    // `sourceValue += "_" + name_hash(resolved)`; expected names
    // hand-computed from the pinned resolved hashes above
    // (attribute map `{source, symbol, original, _resolvedSource}`).
    for (resolved, expected) in [
        (
            "framework.swc$Assets.swf",
            "_class_embed_css_Assets_swf_1204108557_mx_skins_cursor_BusyCursor_950127599",
        ),
        (
            "/j/framework.swc$Assets.swf",
            "_class_embed_css_Assets_swf_1206821481_mx_skins_cursor_BusyCursor_953465255",
        ),
        (
            "frameworks/libs/framework.swc$Assets.swf",
            "_class_embed_css_Assets_swf_2054568178_mx_skins_cursor_BusyCursor_199476359",
        ),
    ] {
        assert_eq!(
            class_embed_css_name("Assets.swf", "mx.skins.cursor.BusyCursor", resolved),
            expected,
            "{resolved}"
        );
    }
    // Windows separators in the resolved name are normalised to `/`
    // before hashing, so the backslash form hashes like its slash
    // form (1426897539, pinned above).
    assert_eq!(
        class_embed_css_name(
            "Assets.swf",
            "mx.skins.cursor.BusyCursor",
            "C:\\sdk\\frameworks\\libs\\framework.swc$Assets.swf",
        ),
        "_class_embed_css_Assets_swf_1426897539_mx_skins_cursor_BusyCursor_496290023"
    );
    // A non-Assets source flows through `original` and the base.
    assert_eq!(
        class_embed_css_name(
            "icons.swf",
            "com.example.Icon",
            "/sdk/libs/framework.swc$icons.swf",
        ),
        "_class_embed_css_icons_swf_1263243489_com_example_Icon_2808601188"
    );
}
