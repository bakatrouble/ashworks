//! Synthetic tests for the Assets.swf source-hash mask. Digits below are
//! made-up values: the mask must key off the pattern, not a measured hash.

use golden_harness::normalize::{
    NormRoots, canonicalize_link_report, mask_assets_swf_source_hash, normalize,
};

const BASE: &str = "_class_embed_css_Assets_swf_111111111_mx_skins_cursor_BusyCursor_555555555";
const OTHER_HASH: &str =
    "_class_embed_css_Assets_swf_999999999_mx_skins_cursor_BusyCursor_555555555";
const OTHER_SYMBOL: &str =
    "_class_embed_css_Assets_swf_111111111_mx_skins_cursor_DragCopy_555555555";

#[test]
fn names_differing_only_in_source_hash_compare_equal() {
    let a = mask_assets_swf_source_hash(BASE);
    let b = mask_assets_swf_source_hash(OTHER_HASH);
    assert_eq!(a, b);
    assert_eq!(
        a,
        "_class_embed_css_Assets_swf_<HASH>_mx_skins_cursor_BusyCursor_555555555"
    );
}

#[test]
fn names_differing_in_symbol_do_not_compare_equal() {
    let a = mask_assets_swf_source_hash(BASE);
    let b = mask_assets_swf_source_hash(OTHER_SYMBOL);
    assert_ne!(a, b);
    assert!(a.contains("BusyCursor"));
    assert!(b.contains("DragCopy"));
}

#[test]
fn only_the_source_hash_segment_is_masked() {
    // The symbol and the deterministic trailing attribute hash stay exact.
    let out = mask_assets_swf_source_hash(BASE);
    assert!(out.ends_with("_mx_skins_cursor_BusyCursor_555555555"));
    assert!(!out.contains("111111111"));
}

#[test]
fn mask_is_pattern_scoped_and_idempotent() {
    let roots = NormRoots::default();
    // No mask for other embeds or for names lacking the exact prefix.
    let other = "_class_embed_css_other_png_123456789_Foo_42";
    assert_eq!(mask_assets_swf_source_hash(other), other);
    let already = mask_assets_swf_source_hash(BASE);
    assert_eq!(mask_assets_swf_source_hash(&already), already);
    // Reachable from both normalization entry points.
    let from_norm = normalize(BASE, &roots);
    assert_eq!(from_norm, format!("{already}\n"));
    let link = format!("<def id=\"{BASE}\" />\n");
    let canon = canonicalize_link_report(&link, &roots);
    assert!(
        canon.contains("_class_embed_css_Assets_swf_<HASH>_"),
        "{canon}"
    );
}
