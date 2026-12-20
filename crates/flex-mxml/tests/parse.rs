//! Golden tests: each `tests/fixtures/*.mxml` must dump to the exact
//! text in `tests/snapshots/*.dump`. Run with `BLESS=1` to regenerate
//! snapshots after an intentional grammar change, then review the diff.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::env;
use std::fs;
use std::path::PathBuf;

use flex_mxml::ParseError;
use flex_mxml::parse;

fn fixture_dir() -> PathBuf {
    manifest_dir().join("tests").join("fixtures")
}

fn snapshot_path(name: &str) -> PathBuf {
    manifest_dir()
        .join("tests")
        .join("snapshots")
        .join(format!("{name}.dump"))
}

fn check_fixture(name: &str) {
    let source =
        fs::read_to_string(fixture_dir().join(format!("{name}.mxml"))).expect("fixture must exist");
    let doc = parse(&source).expect("fixture must parse");
    let dump = doc.dump();
    let snap = snapshot_path(name);
    if env::var("BLESS").is_ok() {
        fs::create_dir_all(snap.parent().unwrap()).unwrap();
        fs::write(&snap, &dump).unwrap();
        return;
    }
    let blessed = fs::read_to_string(&snap).expect("snapshot must exist; run with BLESS=1");
    assert_eq!(dump, blessed, "dump mismatch for {name}");
}

#[test]
fn app_shell() {
    check_fixture("01_app_shell");
}

#[test]
fn script_style() {
    check_fixture("02_script_style");
}

#[test]
fn states() {
    check_fixture("04_states");
}

#[test]
fn declarations_array() {
    check_fixture("03_declarations_array");
}

#[test]
fn service_binding() {
    check_fixture("05_service_binding");
}

#[test]
fn bindings() {
    check_fixture("06_bindings");
}

#[test]
fn style() {
    check_fixture("07_style");
}

#[test]
fn module() {
    check_fixture("08_module");
}

#[test]
fn states_full() {
    check_fixture("09_states_full");
}

#[test]
fn declarations_edge() {
    check_fixture("10_declarations");
}

#[test]
fn malformed_xml_errors() {
    // quick-xml enforces well-formedness before parser tokens exist; a
    // mismatched end tag normalizes to `MismatchedEnd` with the Xerces
    // wording the reference reports (`The element type 'A' must be
    // terminated by the matching end-tag '</A>'.`), not a passthrough
    // `XML error:` (see `normalize_xml_error` in `parser/scan.rs`).
    let err = parse("<s:A xmlns:s=\"library://ns.adobe.com/flex/spark\"><s:B/></s:C>").unwrap_err();
    assert_eq!(
        err,
        ParseError::MismatchedEnd {
            expected: "s:A".to_string(),
            found: "s:C".to_string(),
            line: 1,
            col: 58,
        }
    );
    assert_eq!(
        err.to_string(),
        "The element type 's:A' must be terminated by the matching end-tag '</s:A>'."
    );
}

#[test]
fn trailing_content_errors() {
    let err = parse(
        "<s:A xmlns:s=\"library://ns.adobe.com/flex/spark\"/>\
         <s:B xmlns:s=\"library://ns.adobe.com/flex/spark\"/>",
    )
    .unwrap_err();
    assert!(matches!(err, ParseError::TrailingContent { .. }), "{err:?}");
}

#[test]
fn vector_element_parses() {
    // The supported subset used to reject `<fx:Vector>`; the MXML parity
    // work implements `parseVector`, so it now parses to a `Vector`
    // node (valid documents like `v08-primitives` depend on it).
    // `type` stays required (`VectorTypeRequired`), like the reference.
    let doc = parse(
        "<s:A xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:Vector type=\"String\"><fx:String>x</fx:String></fx:Vector></s:A>",
    )
    .expect("Vector must parse");
    let dump = doc.dump();
    assert!(dump.contains("Vector"), "{dump}");
    assert!(dump.contains("String"), "{dump}");
}

#[test]
fn language_root_errors() {
    let err = parse("<fx:Array xmlns:fx=\"http://ns.adobe.com/mxml/2009\"/>").unwrap_err();
    // `parseApplication` expects START_ELEMENT (`Grammar.jj:213-223`):
    // a language-tag root is InvalidToken after the empty token.
    assert_eq!(
        err.to_string(),
        "Parse error: '<fx:Array>' is not allowed to follow ''."
    );
}

/// Package dir at run time (`CARGO_MANIFEST_DIR` is set by cargo
/// test/nextest for the test binary; never bake it at compile time,
/// so reflink-copied target dirs reuse binaries without stale
/// checkout paths). Fallback for direct binary execution: nearest
/// cwd ancestor holding a `Cargo.toml`.
fn manifest_dir() -> std::path::PathBuf {
    if let Ok(dir) = std::env::var("CARGO_MANIFEST_DIR") {
        return std::path::PathBuf::from(dir);
    }
    let mut dir = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    loop {
        if dir.join("Cargo.toml").is_file() {
            return dir;
        }
        assert!(
            dir.pop(),
            "CARGO_MANIFEST_DIR unset and no Cargo.toml above cwd; run via cargo test/nextest"
        );
    }
}
