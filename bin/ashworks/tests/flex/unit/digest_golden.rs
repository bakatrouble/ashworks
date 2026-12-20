//! Golden parity tests against the reference `bin/digest`
//! (harness in `fixtures`): identical fixtures at identical
//! paths through both tools; exit/stdout/stderr and the
//! rewritten SWC must match exactly modulo the reference's
//! own nondeterminism (see `fixtures::mask_catalog`).

use std::path::Path;

use super::digest_golden_fixtures::{
    CATALOG, basic_setup, catalog_setup, cleanup, compare, reference_tool, run_ours, run_tool,
    scratch, write_exploded, write_rsl, write_swc, write_swc_entries,
};

#[test]
fn golden_named_and_signed() {
    assert!(compare(
        "named",
        &basic_setup,
        &["-rsl-file", "{DIR}/rsl.bin", "-swc-path", "{DIR}/a.swc"],
        Some("a.swc"),
    ));
    assert!(compare(
        "signed",
        &basic_setup,
        &[
            "-rsl-file",
            "{DIR}/rsl.bin",
            "-swc-path",
            "{DIR}/a.swc",
            "-signed"
        ],
        Some("a.swc"),
    ));
}

#[test]
fn golden_argument_forms() {
    for (tag, args) in [
        (
            "positional",
            vec!["{DIR}/rsl.bin", "-swc-path", "{DIR}/a.swc"],
        ),
        (
            "gnu-eq",
            vec!["--rsl-file={DIR}/rsl.bin", "--swc-path={DIR}/a.swc"],
        ),
        (
            "compat-eq",
            vec!["-rsl-file={DIR}/rsl.bin", "-swc-path={DIR}/a.swc"],
        ),
        (
            "dotted",
            vec![
                "-digest.rsl-file",
                "{DIR}/rsl.bin",
                "-digest.swc-path",
                "{DIR}/a.swc",
            ],
        ),
        (
            "signed-eq",
            vec![
                "-rsl-file",
                "{DIR}/rsl.bin",
                "-swc-path",
                "{DIR}/a.swc",
                "-signed=true",
            ],
        ),
    ] {
        assert!(
            compare(tag, &basic_setup, &args, Some("a.swc")),
            "form {tag}"
        );
    }
}

#[test]
fn golden_errors_and_silences() {
    assert!(compare(
        "missing-swc",
        &basic_setup,
        &["-rsl-file", "{DIR}/rsl.bin", "-swc-path", "{DIR}/nope.swc"],
        None,
    ));
    assert!(compare(
        "notzip",
        &|dir: &Path| {
            std::fs::write(
                dir.join("bad.swc"),
                b"this is not a zip file at all, really not",
            )
            .unwrap();
            write_rsl(dir);
        },
        &["-rsl-file", "{DIR}/rsl.bin", "-swc-path", "{DIR}/bad.swc"],
        Some("bad.swc"),
    ));
    assert!(compare(
        "nocat",
        &|dir: &Path| {
            write_swc_entries(
                &dir.join("bad.swc"),
                &[("library.swf", b"x".to_vec(), (2024, 1, 1, 0, 0, 0))],
            );
            write_rsl(dir);
        },
        &["-rsl-file", "{DIR}/rsl.bin", "-swc-path", "{DIR}/bad.swc"],
        Some("bad.swc"),
    ));
    assert!(compare(
        "unknown-element",
        &catalog_setup("<swc><bogus/></swc>".to_string()),
        &["-rsl-file", "{DIR}/rsl.bin", "-swc-path", "{DIR}/a.swc"],
        Some("a.swc"),
    ));
    assert!(compare(
        "required-feature",
        &catalog_setup(CATALOG.replace(
            "<feature-files />",
            "<feature-files /><feature-bogus required=\"true\" />",
        )),
        &["-rsl-file", "{DIR}/rsl.bin", "-swc-path", "{DIR}/a.swc"],
        Some("a.swc"),
    ));
    assert!(compare(
        "dup-script",
        &catalog_setup(CATALOG.replace("com/example/Gadget", "com/example/Widget",)),
        &["-rsl-file", "{DIR}/rsl.bin", "-swc-path", "{DIR}/a.swc"],
        Some("a.swc"),
    ));
}

#[test]
fn golden_directories() {
    assert!(compare(
        "many",
        &|dir: &Path| {
            std::fs::create_dir_all(dir.join("many")).unwrap();
            write_swc(&dir.join("many/one.swc"), CATALOG);
            write_swc(&dir.join("many/two.swc"), CATALOG);
            write_rsl(dir);
        },
        &["-rsl-file", "{DIR}/rsl.bin", "-swc-path", "{DIR}/many"],
        Some("many/one.swc"),
    ));
    assert!(compare(
        "emptydir",
        &|dir: &Path| {
            std::fs::create_dir_all(dir.join("empty")).unwrap();
            write_rsl(dir);
        },
        &["-rsl-file", "{DIR}/rsl.bin", "-swc-path", "{DIR}/empty"],
        None,
    ));
    assert!(compare(
        "single-generated-skipped",
        &|dir: &Path| {
            std::fs::create_dir_all(dir.join("single")).unwrap();
            write_swc(&dir.join("single/only.swc"), CATALOG);
            write_swc(&dir.join("single/x-generated.swc"), CATALOG);
            write_rsl(dir);
        },
        &["-rsl-file", "{DIR}/rsl.bin", "-swc-path", "{DIR}/single"],
        Some("single/only.swc"),
    ));
    assert!(compare(
        "exploded",
        &|dir: &Path| {
            write_exploded(&dir.join("exploded"), CATALOG);
            write_rsl(dir);
        },
        &["-rsl-file", "{DIR}/rsl.bin", "-swc-path", "{DIR}/exploded"],
        Some("exploded"),
    ));
}

#[test]
fn golden_catalog_variants() {
    let unsorted = CATALOG.replace(
        "<def id=\"com.example.Widget\" /> \n        <def id=\"com.example.Widget:widgetFactory\" /> ",
        "<def id=\"zeta.Last\" /> \n        <def id=\"alpha.First\" /> \n        <def id=\"com.example.Widget\" /> \n        <def id=\"alpha.First\" /> ",
    );
    assert!(compare(
        "unsorted-defs",
        &catalog_setup(unsorted),
        &["-rsl-file", "{DIR}/rsl.bin", "-swc-path", "{DIR}/a.swc"],
        Some("a.swc"),
    ));
    assert!(compare(
        "lib20-warning",
        &catalog_setup(CATALOG.replace("<swc version=\"1.2\" />", "<swc version=\"2.0\" />")),
        &["-rsl-file", "{DIR}/rsl.bin", "-swc-path", "{DIR}/a.swc"],
        Some("a.swc"),
    ));
    assert!(compare(
        "no-minimum-version",
        &catalog_setup(CATALOG.replace(" minimumSupportedVersion=\"3.0.0\"", "")),
        &["-rsl-file", "{DIR}/rsl.bin", "-swc-path", "{DIR}/a.swc"],
        Some("a.swc"),
    ));
    assert!(compare(
        "dirent-stored",
        &|dir: &Path| {
            write_swc_entries(
                &dir.join("a.swc"),
                &[
                    (
                        "catalog.xml",
                        CATALOG.as_bytes().to_vec(),
                        (2024, 1, 2, 3, 4, 6),
                    ),
                    (
                        "library.swf",
                        b"FAKE-LIBRARY-SWF-BYTES".to_vec(),
                        (2024, 1, 2, 3, 4, 8),
                    ),
                    ("icons/", Vec::new(), (2024, 1, 2, 3, 4, 10)),
                    (
                        "icons/widget.png",
                        b"\x89PNG-fake".to_vec(),
                        (2024, 1, 2, 3, 4, 12),
                    ),
                ],
            );
            write_rsl(dir);
        },
        &["-rsl-file", "{DIR}/rsl.bin", "-swc-path", "{DIR}/a.swc"],
        Some("a.swc"),
    ));
}

#[test]
fn golden_readonly_zip_clean_diagnostic() {
    use std::os::unix::fs::PermissionsExt as _;

    // Wrapper: the compare harness rebuilds fixtures per tool;
    // chmod is applied inside a custom two-pass flow here by
    // pre-setting the dir read-only in setup and restoring in
    // the assertion path via cleanup.
    let Some(reference) = reference_tool() else {
        return;
    };
    let dir = scratch("readonly");
    let ro = dir.join("ro");
    let mut outcomes = Vec::new();
    for which in 0..2 {
        let _ = std::fs::remove_dir_all(&ro);
        std::fs::create_dir_all(&ro).unwrap();
        write_swc(&ro.join("a.swc"), CATALOG);
        write_rsl(&dir);
        std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o555)).unwrap();
        let legacy_args = [
            "-rsl-file".to_string(),
            dir.join("rsl.bin").to_string_lossy().into_owned(),
            "-swc-path".to_string(),
            ro.join("a.swc").to_string_lossy().into_owned(),
        ];
        let outcome = if which == 0 {
            run_tool(&reference, &legacy_args, &dir)
        } else {
            run_ours(&legacy_args, &dir)
        };
        std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o755)).unwrap();
        outcomes.push(outcome);
    }
    assert_eq!(outcomes[0].code, outcomes[1].code);
    assert_eq!(outcomes[0].stdout, outcomes[1].stdout);
    // Intentional divergence: the reference prints a
    // JDK stack trace for the tmp-open failure; ours prints one
    // clean line naming the tmp path. Exit code and stdout stay
    // identical; only the stderr text shape changed.
    assert!(
        outcomes[0].stderr.contains("java.io.FileNotFoundException"),
        "reference trace expected: {}",
        outcomes[0].stderr
    );
    let tmp = ro.join("a.swc.tmp");
    assert_eq!(
        outcomes[1].stderr,
        format!(
            "error: cannot create output '{}': Permission denied\n",
            tmp.display()
        )
    );
    for forbidden in ["java.", "FileNotFoundException", "\tat ", ".java:"] {
        assert!(
            !outcomes[1].stderr.contains(forbidden),
            "diagnostic must not contain Java frame text {forbidden:?}: {}",
            outcomes[1].stderr
        );
    }
    cleanup(&dir);
}

#[test]
fn golden_framework_swc_scale() {
    let Some(reference) = reference_tool() else {
        return;
    };
    // reference is <sdk>/bin/digest; framework.swc sits beside bin/.
    let Some(sdk_root) = reference.parent().and_then(Path::parent) else {
        return;
    };
    let src = sdk_root.join("frameworks/libs/framework.swc");
    if !src.exists() {
        return;
    }
    assert!(compare(
        "framework",
        &|dir: &Path| {
            std::fs::copy(&src, dir.join("framework.swc")).unwrap();
            write_rsl(dir);
        },
        &[
            "-rsl-file",
            "{DIR}/rsl.bin",
            "-swc-path",
            "{DIR}/framework.swc"
        ],
        Some("framework.swc"),
    ));
}
