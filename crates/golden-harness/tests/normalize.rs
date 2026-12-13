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
fn allowed_diffs_are_documented() {
    assert!(
        ALLOWED_DIFFS.len() >= 5,
        "allow-list must document every normalization"
    );
    for (id, desc) in ALLOWED_DIFFS {
        assert!(!id.is_empty() && !desc.is_empty(), "empty allow-list entry");
    }
}
