//! Resource-bundle directive validation (`PropertyText.load`):
//! `ClassReference(...)` / `Embed(...)` forms, error shapes,
//! and closure seeds.

use std::path::Path;

use compc_cli::library::bundle_props;

fn validate(text: &str) -> bundle_props::Directives {
    bundle_props::validate_directives(text, "bundles/en_US/controls.properties", Path::new("."))
}

#[test]
fn class_reference_valid_forms_seed_imports() {
    let d = validate("sample=ClassReference(\"mx.controls.Alert\")\n");
    assert!(d.errors.is_empty(), "{}", d.errors);
    assert_eq!(d.class_refs, vec!["mx.controls.Alert".to_string()]);
    assert_eq!(
        bundle_props::to_def("mx.controls.Alert"),
        "mx.controls:Alert"
    );

    let null = validate("sample=ClassReference(null)\n");
    assert!(null.errors.is_empty(), "{}", null.errors);
    assert!(null.class_refs.is_empty());

    let spaced = validate("sample=ClassReference( \"mx.controls.Button\" )\n");
    assert!(spaced.errors.is_empty(), "{}", spaced.errors);
    assert_eq!(spaced.class_refs, vec!["mx.controls.Button".to_string()]);
}

#[test]
fn class_reference_invalid_forms_error_with_source_line() {
    let single = validate("sample=ClassReference('mx.controls.Alert')\n");
    assert_eq!(
        single.errors,
        "bundles/en_US/controls.properties(1): Error: Invalid ClassReference directive in resource bundle.  It must contain a single String parameter.\n\nsample=ClassReference('mx.controls.Alert')\n\n"
    );
    assert!(single.class_refs.is_empty());

    let bare = validate("sample=ClassReference(mx.controls.Alert)\n");
    assert!(
        bare.errors.contains("Invalid ClassReference"),
        "{}",
        bare.errors
    );

    let empty = validate("sample=ClassReference()\n");
    assert_eq!(
        empty.errors,
        "Error: Index 0 out of bounds for length 0\n\n"
    );
}

#[test]
fn embed_unresolvable_errors_twice_and_missing_source_once() {
    let missing = validate("sample=Embed(\"assets/icon.png\")\n");
    let row = "bundles/en_US/controls.properties(1): Error: Invalid Embed directive in stylesheet - can't resolve source 'Embed(\"assets/icon.png\")'.\n\nsample=Embed(\"assets/icon.png\")\n\n";
    assert_eq!(missing.errors, format!("{row}{row}"));

    let no_source = validate("sample=Embed()\n");
    assert_eq!(
        no_source.errors.matches("Invalid Embed").count(),
        1,
        "{}",
        no_source.errors
    );

    // Resolvable source (relative to the bundle dir) is valid.
    let dir = std::env::temp_dir().join("compc-bundle-props-test");
    std::fs::create_dir_all(&dir).expect("scratch");
    std::fs::write(dir.join("icon.png"), b"x").expect("asset");
    let ok = bundle_props::validate_directives(
        "sample=Embed(\"icon.png\")\n",
        "bundles/en_US/controls.properties",
        &dir,
    );
    assert!(ok.errors.is_empty(), "{}", ok.errors);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn plain_values_and_escapes_are_not_directives() {
    let d = validate("greeting=Hello\\nWorld\ntitle: My App\n");
    assert!(d.errors.is_empty(), "{}", d.errors);
    assert!(d.class_refs.is_empty());
    let entries =
        bundle_props::parse_properties("a=one\nb: two\nc three\n# comment\nd=four\\\n  five\n");
    let values: Vec<&str> = entries.iter().map(|(_, e)| e.value.as_str()).collect();
    assert_eq!(values, vec!["one", "two", "three", "fourfive"]);
}
