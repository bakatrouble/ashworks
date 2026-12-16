//! Normalizer tests: path/size/date masking, dep and block
//! canonicalization, and the allow-list documentation.

use golden_harness::corpus::read_blessed;
use golden_harness::normalize::{ALLOWED_DIFFS, NormRoots, canonicalize_link_report, normalize};

#[test]
fn normalize_replaces_workspace_path() {
    let roots = NormRoots {
        flex_home: "/sdk".into(),
        workdir: "/tmp/w".into(),
        workspace: "/work/here".into(),
    };
    assert_eq!(
        normalize("/work/here/tests/blessed", &roots),
        "<WORKSPACE>/tests/blessed\n"
    );
    assert_eq!(
        normalize(
            "Loading configuration file /sdk/frameworks/flex-config.xml",
            &roots
        ),
        "Loading configuration file <FLEX_HOME>/frameworks/flex-config.xml\n"
    );
    assert_eq!(
        normalize("mod=\"1510610797727\" size=\"1171\"", &roots),
        "mod=\"<MOD>\" size=\"1171\"\n"
    );
    // No-mtime sentinel (virtual embed units in the reference report).
    assert_eq!(
        normalize("mod=\"-1\" size=\"1171\"", &roots),
        "mod=\"<MOD>\" size=\"1171\"\n"
    );
    assert_eq!(
        normalize("/tmp/w/out.swf (285643 bytes)", &roots),
        "<WORKDIR>/out.swf (SIZE bytes)\n"
    );
}

#[test]
fn normalize_handles_crlf_and_trailing_space() {
    let roots = NormRoots::default();
    assert_eq!(normalize("a  \r\nb\t\r\n", &roots), "a\nb\n");
}

#[test]
fn link_report_dep_order_is_insignificant() {
    let roots = NormRoots::default();
    let a = "<script>\n  <dep id=\"b\" />\n  <dep id=\"a\" />\n</script>\n";
    let b = "<script>\n  <dep id=\"a\" />\n  <dep id=\"b\" />\n</script>\n";
    assert_eq!(
        canonicalize_link_report(a, &roots),
        canonicalize_link_report(b, &roots)
    );
    // Non-dep lines keep their order and content.
    let c = "<script>\n  <dep id=\"a\" />\n  <def id=\"x\" />\n</script>\n";
    assert!(canonicalize_link_report(c, &roots).contains("<def id=\"x\" />"));
}

#[test]
fn link_report_script_block_order_is_insignificant() {
    let roots = NormRoots::default();
    let a = "<scripts>\n<script name=\"b\">\n  <dep id=\"x\" />\n</script>\n<script name=\"a\">\n</script>\n</scripts>\n";
    let b = "<scripts>\n<script name=\"a\">\n</script>\n<script name=\"b\">\n  <dep id=\"x\" />\n</script>\n</scripts>\n";
    let (ca, cb) = (
        canonicalize_link_report(a, &roots),
        canonicalize_link_report(b, &roots),
    );
    assert_eq!(ca, cb);
    // Block contents survive the sort.
    assert!(ca.contains("<script name=\"b\">") && ca.contains("<script name=\"a\">"));
    // Fewer than two blocks: passthrough.
    assert_eq!(
        canonicalize_link_report("<report/>\n", &roots),
        "<report/>\n"
    );
}

#[test]
fn compare_bytes_passes_when_unblessed() {
    // Kept from the Phase-0 skeleton: unknown blessed paths stay green so
    // new cases fail loudly only once they are blessed.
    assert!(read_blessed("cases/__nonexistent__.stdout").is_none());
}

#[test]
fn link_report_fxg_text_draws_are_masked() {
    let roots = NormRoots::default();
    // Spec vectors (fxg-text-canon-spec.md): positive/negative/8-digit draws
    // on dep-id and .as unit-name surfaces.
    for (raw, want) in [
        ("x14_Text906181468", "x14_Text<HASH>"),
        ("fxg.views:x14_Text_628801229", "fxg.views:x14_Text<HASH>"),
        ("v0_Text41855605", "v0_Text<HASH>"),
        (
            "fxg/views/x14_Text_1493542420.as",
            "fxg/views/x14_Text<HASH>.as",
        ),
    ] {
        let text = format!("<dep id=\"{raw}\" />\n");
        let canon = canonicalize_link_report(&text, &roots);
        assert!(canon.contains(want), "{raw}: {canon}");
        assert!(!canon.contains(raw), "{raw} leaked unmasked: {canon}");
    }
    // Counter suffixes (live port, `_Text0`…) mask like blessed draws;
    // `]` boundaries and double underscores stay unmasked.
    for (raw, want) in [
        ("v0_Text41855\"", "v0_Text<HASH>"),
        ("x14_Text0\"", "x14_Text<HASH>"),
    ] {
        let text = format!("<dep id=\"{raw}\" />\n");
        let canon = canonicalize_link_report(&text, &roots);
        assert!(canon.contains(want), "{raw}: {canon}");
        assert!(!canon.contains(raw), "{raw} leaked unmasked: {canon}");
    }
    for raw in ["_Text1234567]", "_Text__1234567\""] {
        let text = format!("<dep id=\"{raw}\" />\n");
        let canon = canonicalize_link_report(&text, &roots);
        assert!(canon.contains(raw), "{raw} must stay unmasked: {canon}");
    }
}

#[test]
fn link_report_fxg_text_hash_masks_script_sizes() {
    let roots = NormRoots::default();
    // Two draws differing in digit count: generated sizes differ by the
    // digit knock-on, so HASH blocks mask sizes; other scripts stay exact.
    let a = "<scripts>\n<script name=\"fxg/views/x14_Text_1218676175.as\" size=\"1741\" optimizedsize=\"1681\">\n</script>\n<script name=\"b\" size=\"1171\" optimizedsize=\"900\">\n</script>\n</scripts>\n";
    let b = "<scripts>\n<script name=\"fxg/views/x14_Text_896668138.as\" size=\"1740\" optimizedsize=\"1680\">\n</script>\n<script name=\"b\" size=\"1171\" optimizedsize=\"900\">\n</script>\n</scripts>\n";
    assert_eq!(
        canonicalize_link_report(a, &roots),
        canonicalize_link_report(b, &roots)
    );
    let canon = canonicalize_link_report(a, &roots);
    assert!(canon.contains("size=\"<SIZE>\"") && canon.contains("optimizedsize=\"<SIZE>\""));
    assert!(canon.contains("<script name=\"b\" size=\"1171\" optimizedsize=\"900\">"));
}

#[test]
fn link_report_fxg_mask_leaves_embed_font_hashes_alone() {
    let roots = NormRoots::default();
    // Scope guard: deterministic embed/font content hashes stay sensitive —
    // only the literal _Text token is masked, and a font script block (no
    // _Text draw) keeps its exact sizes.
    let a = "<scripts>\n<script name=\"__embed__font_Foo_1234567.as\" size=\"1171\">\n</script>\n</scripts>\n";
    let canon = canonicalize_link_report(a, &roots);
    assert!(canon.contains("__embed__font_Foo_1234567.as"), "{canon}");
    assert!(canon.contains("size=\"1171\""), "{canon}");
    let b = "<dep id=\"_class_embed_x_1234567\" />\n";
    let canon_b = canonicalize_link_report(b, &roots);
    assert!(canon_b.contains("_class_embed_x_1234567"), "{canon_b}");
}

#[test]
fn allowed_diffs_are_documented() {
    assert!(
        ALLOWED_DIFFS.len() >= 5,
        "allow-list must document every normalization"
    );
    for (id, desc) in ALLOWED_DIFFS {
        assert!(!id.is_empty() && !desc.is_empty(), "empty allow-list entry");
    }
}
