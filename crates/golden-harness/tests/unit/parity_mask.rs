//! Synthetic tests for the Java-parity comparator rules: link-report
//! element-run ordering (JDK hash-backed iteration in
//! `DependencyWalker.dump`) and the trailing `_embed_css_` mangled-name
//! hash (`AtEmbed.createMangledName`). Digits below are invented; the
//! rules must key off the Java patterns, not measured values.

use golden_harness::normalize::{ALLOWED_DIFFS, NormRoots, canonicalize_link_report};
use golden_harness::swf::mask_embed_css_hash_segments;

fn canon(a: &str, b: &str) -> (String, String) {
    let roots = NormRoots::default();
    (
        canonicalize_link_report(a, &roots),
        canonicalize_link_report(b, &roots),
    )
}

#[test]
fn parity_mask_element_runs_compare_equal() {
    let a = "<report>\n  <scripts>\n    <script name=\"s\" mod=\"1\" size=\"10\" optimizedsize=\"9\">\n      <def id=\"b\" />\n      <def id=\"a\" />\n      <pre id=\"y\" />\n      <pre id=\"x\" />\n      <dep id=\"d\" />\n      <dep id=\"c\" />\n    </script>\n  </scripts>\n  <external-defs>\n    <ext id=\"m2\" />\n    <ext id=\"m1\" />\n    <missing id=\"z2\" />\n    <missing id=\"z1\" />\n  </external-defs>\n</report>\n";
    let b = "<report>\n  <scripts>\n    <script name=\"s\" mod=\"1\" size=\"10\" optimizedsize=\"9\">\n      <def id=\"a\" />\n      <def id=\"b\" />\n      <pre id=\"x\" />\n      <pre id=\"y\" />\n      <dep id=\"c\" />\n      <dep id=\"d\" />\n    </script>\n  </scripts>\n  <external-defs>\n    <ext id=\"m1\" />\n    <ext id=\"m2\" />\n    <missing id=\"z1\" />\n    <missing id=\"z2\" />\n  </external-defs>\n</report>\n";
    let (ca, cb) = canon(a, b);
    assert_eq!(
        ca, cb,
        "same-kind element runs must order-insensitively compare"
    );
}

#[test]
fn parity_mask_embed_trailing_hash_and_sizes_compare_equal() {
    // Trailing hash differs in value and digit count; the script sizes
    // knock on by the same digit delta and must mask with the name.
    let a = "<scripts>\n<script name=\"_class_embed_css_icons_png_424242_cursor_A_987654321.as\" size=\"412\" optimizedsize=\"375\">\n  <def id=\"_class_embed_css_icons_png_424242_cursor_A_987654321\" />\n</script>\n</scripts>\n";
    let b = "<scripts>\n<script name=\"_class_embed_css_icons_png_424242_cursor_A_123456.as\" size=\"409\" optimizedsize=\"372\">\n  <def id=\"_class_embed_css_icons_png_424242_cursor_A_123456\" />\n</script>\n</scripts>\n";
    let (ca, cb) = canon(a, b);
    assert_eq!(ca, cb);
    assert!(
        ca.contains("_class_embed_css_icons_png_424242_cursor_A_<HASH>"),
        "{ca}"
    );
    assert!(ca.contains("size=\"<SIZE>\""), "{ca}");
}

#[test]
fn parity_mask_unexplained_differences_still_diverge() {
    // Different embed symbol: content, not a Java hash segment.
    let sym_a = "<dep id=\"_class_embed_css_icons_png_424242_cursor_A_987654321\" />\n";
    let sym_b = "<dep id=\"_class_embed_css_icons_png_424242_cursor_B_987654321\" />\n";
    let (ca, cb) = canon(sym_a, sym_b);
    assert_ne!(ca, cb, "symbol difference must stay sensitive");
    // Trailing digits on a non-embed name are not a mangled hash.
    let plain_a = "<dep id=\"com.example.Foo_987654321\" />\n";
    let plain_b = "<dep id=\"com.example.Foo_123456\" />\n";
    let (cc, cd) = canon(plain_a, plain_b);
    assert_ne!(cc, cd, "non-embed trailing digits must stay sensitive");
    // Different def set inside a sorted run still diverges.
    let defs_a = "<def id=\"a\" />\n<def id=\"b\" />\n";
    let defs_b = "<def id=\"a\" />\n<def id=\"c\" />\n";
    let (ce, cf) = canon(defs_a, defs_b);
    assert_ne!(ce, cf, "different element content must stay sensitive");
}

#[test]
fn parity_mask_swf_embed_segments_compare_equal_after_masking() {
    // Trailing hashes over absolute resolved paths: whole-segment
    // replacement (§5.4) makes same- and different-width hashes
    // agree byte-for-byte, token form `_<HASH>` like link-report.
    let a: &[u8] = b"\x04name_class_embed_css_icons_png_424242_cursor_A_987654321\x00tail";
    let b: &[u8] = b"\x04name_class_embed_css_icons_png_424242_cursor_A_123456\x00tail";
    let (ma, mb) = (
        mask_embed_css_hash_segments(a),
        mask_embed_css_hash_segments(b),
    );
    assert_eq!(ma, mb);
    assert!(
        ma.windows(b"_<HASH>".len()).any(|w| w == b"_<HASH>"),
        "segment replaced whole: {:?}",
        String::from_utf8_lossy(&ma)
    );
    // A different symbol is content, not a hash segment.
    let c: &[u8] = b"\x04name_class_embed_css_icons_png_424242_cursor_B_987654321\x00tail";
    assert_ne!(
        mask_embed_css_hash_segments(a),
        mask_embed_css_hash_segments(c)
    );
    // Short digit runs and non-embed names stay untouched.
    let d: &[u8] = b"com.example.Foo_987654321 _embed_css_x_12345";
    assert_eq!(mask_embed_css_hash_segments(d), d);
}

#[test]
fn parity_mask_embed_mxml_hash_and_swf_digits_compare_equal() {
    // MXML `@Embed` attribute carriers (`AtEmbed.createMangledName`,
    // `AtEmbed.java:358,369,395`) hash the resolved asset's absolute
    // path, so their trailing digits vary by workdir.
    let a = "<scripts>\n<script name=\"LayoutDirectionTests__embed_mxml_______basicImage_jpg_987654321.as\" size=\"611\" optimizedsize=\"420\">\n  <dep id=\"LayoutDirectionTests__embed_mxml_______basicImage_jpg_987654321\" />\n</script>\n</scripts>\n";
    let b = "<scripts>\n<script name=\"LayoutDirectionTests__embed_mxml_______basicImage_jpg_123456.as\" size=\"609\" optimizedsize=\"418\">\n  <dep id=\"LayoutDirectionTests__embed_mxml_______basicImage_jpg_123456\" />\n</script>\n</scripts>\n";
    let (ca, cb) = canon(a, b);
    assert_eq!(ca, cb);
    assert!(
        ca.contains("LayoutDirectionTests__embed_mxml_______basicImage_jpg_<HASH>"),
        "{ca}"
    );
    let raw_a: &[u8] = b"LayoutDirectionTests__embed_mxml_______basicImage_jpg_987654321\0";
    let raw_b: &[u8] = b"LayoutDirectionTests__embed_mxml_______basicImage_jpg_123456789\0";
    assert_eq!(
        mask_embed_css_hash_segments(raw_a),
        mask_embed_css_hash_segments(raw_b)
    );
}

#[test]
fn parity_mask_allowed_diffs_carry_java_citations() {
    let dep = ALLOWED_DIFFS
        .iter()
        .find(|(id, _)| *id == "LINK-DEP-ORDER")
        .expect("LINK-DEP-ORDER documented");
    assert!(
        dep.1.contains("DependencyWalker.java:307"),
        "order rule must cite the dump iterators: {}",
        dep.1
    );
    let embed = ALLOWED_DIFFS
        .iter()
        .find(|(id, _)| *id == "EMBED-MANGLED-HASH")
        .expect("EMBED-MANGLED-HASH documented");
    assert!(
        embed.1.contains("AtEmbed.java:358") && embed.1.contains("AtEmbed.java:395"),
        "embed rule must cite the hash construction: {}",
        embed.1
    );
    let backing = ALLOWED_DIFFS
        .iter()
        .find(|(id, _)| *id == "BACKING-NAME-HASH")
        .expect("BACKING-NAME-HASH documented");
    assert!(
        backing.1.contains("GenerativeClassInfo.java:450"),
        "backing rule must cite the mangled prefix: {}",
        backing.1
    );
}
