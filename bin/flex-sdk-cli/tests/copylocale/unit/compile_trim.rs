//! End-to-end port behavior against a fixture SDK tree (requires the
//! reference SDK for `flex-config.xml` + `libs/`).

use std::path::Path;

use flex_swc::{LIBRARY_SWF, SwcArchive, library_script_payloads};

use crate::common::{
    add_project, build_fixture, normalize_output, run_port, run_port_env, standard_project,
};

fn sdk_or_skip() -> Option<std::path::PathBuf> {
    // Canonical visible skip (FLEX-268): common::reference_sdk_or_skip
    // logs `SKIP reference SDK absent` when the SDK is not located.
    crate::common::reference_sdk_or_skip()
}

fn swc_entries(path: &Path) -> Vec<(String, Vec<u8>)> {
    use std::io::Read as _;
    let file = std::fs::File::open(path).expect("open swc");
    let mut zip = zip::ZipArchive::new(file).expect("zip");
    let mut out = Vec::new();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).expect("entry");
        let name = entry.name().expect("name").into_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).expect("read entry");
        out.push((name, bytes));
    }
    out
}

fn check_full_stdout(stdout: &str, root: &str) {
    assert!(stdout.contains(&format!("In Flex SDK at {root} ...")));
    assert!(stdout.contains("Copying files from frameworks/projects/projA/bundles/en_US"));
    assert!(stdout.contains("                to frameworks/projects/projA/bundles/fr_FR:"));
    for name in [
        "core.properties",
        "other.properties",
        "notes.txt",
        "deep.properties",
    ] {
        assert!(stdout.contains(name), "missing {name} in {stdout}");
    }
    assert!(stdout.contains("Compiling resource bundle SWC frameworks/locale/fr_FR/projA_rb.swc:"));
    let normalized = normalize_output(stdout);
    assert!(
        normalized.contains(&format!(
            "{root}/frameworks/locale/fr_FR/projA_rb.swc (N bytes)"
        )),
        "stdout={normalized}"
    );
}

fn check_full_swc(swc: &Path) {
    let archive = SwcArchive::open(swc).expect("open archive");
    let catalog = archive.parse_catalog().expect("catalog");
    let scripts: Vec<_> = catalog
        .libraries
        .values()
        .flat_map(|l| l.scripts.iter())
        .collect();
    let names: Vec<&str> = scripts.iter().map(|s| s.name.as_str()).collect();
    for expected in [
        "mx/resources/ResourceBundle",
        "mx/resources/IResourceBundle",
        "mx/core/mx_internal",
    ] {
        assert!(names.contains(&expected), "{names:?}");
    }
    assert!(
        names.iter().any(|n| n.ends_with("_flash_display_Sprite")),
        "{names:?}"
    );
    assert!(
        !names.iter().any(|n| n.contains("core_properties")),
        "bundle classes are externs: {names:?}"
    );
    let root_script = scripts
        .iter()
        .find(|s| s.name.ends_with("_flash_display_Sprite"))
        .expect("root script");
    assert_eq!(root_script.signature_checksum, Some(480_278_969));
    let mut files: Vec<&str> = catalog.files.keys().map(String::as_str).collect();
    files.sort_unstable();
    assert_eq!(
        files,
        vec![
            "locale/fr_FR/core.properties",
            "locale/fr_FR/other.properties"
        ]
    );
    let payloads = archive
        .library_bytes(LIBRARY_SWF)
        .map(library_script_payloads)
        .expect("library swf");
    let mut payload_names: Vec<&str> = payloads.iter().map(|(n, _)| n.as_str()).collect();
    payload_names.sort_unstable();
    let mut expected_names: Vec<&str> = names.clone();
    expected_names.sort_unstable();
    assert_eq!(payload_names, expected_names);
    assert!(payloads.iter().all(|(_, bytes)| !bytes.is_empty()));
    let entries = swc_entries(swc);
    let props: std::collections::HashMap<&str, &[u8]> = entries
        .iter()
        .map(|(n, b)| (n.as_str(), b.as_slice()))
        .collect();
    assert_eq!(
        props.get("locale/fr_FR/core.properties").copied(),
        Some(&b"hello=Hello\n"[..])
    );
    assert_eq!(
        props.get("locale/fr_FR/other.properties").copied(),
        Some(&b"bye=Bye\n"[..])
    );
}

#[test]
fn full_run_copies_and_compiles_valid_bundle_swc() {
    let Some(sdk) = sdk_or_skip() else { return };
    let temp = build_fixture(&sdk, "full");
    standard_project(&temp.path, "projA", "en_US");
    let root = temp.path.to_string_lossy().into_owned();
    let res = run_port(&temp.path, &["en_US", "fr_FR"]);
    assert_eq!(res.code, 0, "stderr={}", res.stderr);
    assert!(res.stderr.is_empty(), "stderr={}", res.stderr);
    check_full_stdout(&res.stdout, &root);
    let copied = temp.path.join("frameworks/projects/projA/bundles/fr_FR");
    assert_eq!(
        std::fs::read(copied.join("core.properties")).expect("core"),
        b"hello=Hello\n"
    );
    assert_eq!(
        std::fs::read(copied.join("sub/deep.properties")).expect("deep"),
        b"deep=Deep\n"
    );
    assert_eq!(
        std::fs::read(copied.join("notes.txt")).expect("notes"),
        b"plain text\n"
    );
    let swc = temp.path.join("frameworks/locale/fr_FR/projA_rb.swc");
    check_full_swc(&swc);
}

#[test]
fn same_locale_truncates_sources_and_compiles() {
    let Some(sdk) = sdk_or_skip() else { return };
    let temp = build_fixture(&sdk, "same");
    standard_project(&temp.path, "projA", "en_US");
    let res = run_port(&temp.path, &["en_US", "en_US"]);
    assert_eq!(res.code, 0, "stderr={}", res.stderr);
    assert!(res.stderr.is_empty(), "stderr={}", res.stderr);
    let en = temp.path.join("frameworks/projects/projA/bundles/en_US");
    assert_eq!(
        std::fs::metadata(en.join("core.properties"))
            .expect("meta")
            .len(),
        0
    );
    let swc = temp.path.join("frameworks/locale/en_US/projA_rb.swc");
    let archive = SwcArchive::open(&swc).expect("archive");
    let catalog = archive.parse_catalog().expect("catalog");
    assert!(catalog.files.contains_key("locale/en_US/core.properties"));
    let entries = swc_entries(&swc);
    assert!(
        entries
            .iter()
            .any(|(n, b)| { n == "locale/en_US/core.properties" && b.is_empty() })
    );
}

#[test]
fn empty_bundle_list_hits_compc_no_swc_inputs_and_continues() {
    let Some(sdk) = sdk_or_skip() else { return };
    let temp = build_fixture(&sdk, "twoproj");
    let en_a = add_project(&temp.path, "projA", "en_US");
    std::fs::write(en_a.join("notes.txt"), "plain\n").expect("notes");
    let en_z = add_project(&temp.path, "projZ", "en_US");
    std::fs::write(en_z.join("z.properties"), "hi=Hi\n").expect("z");
    let res = run_port(&temp.path, &["en_US", "fr_FR"]);
    assert_eq!(res.code, 0);
    assert!(
        res.stderr
            .contains("Error: nothing was specified to be included in the library"),
        "stderr={}",
        res.stderr
    );
    assert!(res.stderr.contains("Use 'compc -help'"));
    assert!(
        res.stdout
            .contains("Compiling resource bundle SWC frameworks/locale/fr_FR/projA_rb.swc:")
    );
    assert!(
        res.stdout
            .contains("Compiling resource bundle SWC frameworks/locale/fr_FR/projZ_rb.swc:")
    );
    assert!(
        !temp
            .path
            .join("frameworks/locale/fr_FR/projA_rb.swc")
            .exists()
    );
    let z_swc = temp.path.join("frameworks/locale/fr_FR/projZ_rb.swc");
    let archive = SwcArchive::open(&z_swc).expect("z archive");
    let catalog = archive.parse_catalog().expect("catalog");
    assert!(catalog.files.contains_key("locale/fr_FR/z.properties"));
}

#[test]
fn dotted_bundle_name_reports_colon_qname_and_no_swc() {
    let Some(sdk) = sdk_or_skip() else { return };
    let temp = build_fixture(&sdk, "dotted");
    let en = add_project(&temp.path, "projA", "en_US");
    std::fs::write(en.join("foo.bar.properties"), "x=X\n").expect("foo.bar");
    let res = run_port(&temp.path, &["en_US", "fr_FR"]);
    assert_eq!(res.code, 0);
    assert_eq!(
        res.stderr,
        "Error: could not find source for resource bundle foo:bar.\n\n"
    );
    assert!(
        res.stdout
            .contains("Compiling resource bundle SWC frameworks/locale/fr_FR/projA_rb.swc:")
    );
    assert!(
        !temp
            .path
            .join("frameworks/locale/fr_FR/projA_rb.swc")
            .exists()
    );
}

#[test]
fn trailing_slash_and_java_tool_options_application_home() {
    let Some(sdk) = sdk_or_skip() else { return };
    let temp = build_fixture(&sdk, "slash");
    standard_project(&temp.path, "projA", "en_US");
    let root = temp.path.to_string_lossy().into_owned();
    let with_slash = format!("{root}/");
    let res = run_port_env(Some(Path::new(&with_slash)), &[], &["en_US", "fr_FR"]);
    assert_eq!(res.code, 0, "err={}", res.stderr);
    assert!(
        res.stdout
            .starts_with(&format!("In Flex SDK at {root} ...")),
        "out={}",
        res.stdout
    );
    // `-Dapplication.home` from JVM options wins over FLEX_HOME.
    let temp2 = build_fixture(&sdk, "javaopt");
    let en = add_project(&temp2.path, "projA", "en_US");
    std::fs::write(en.join("core.properties"), "a=b\n").expect("core");
    let root2 = temp2.path.to_string_lossy().into_owned();
    let options = format!("-Dapplication.home={root2}");
    let res2 = run_port_env(
        None,
        &[("JAVA_TOOL_OPTIONS", Some(&options))],
        &["en_US", "fr_FR"],
    );
    assert_eq!(res2.code, 0, "err={}", res2.stderr);
    assert!(
        res2.stdout
            .starts_with(&format!("In Flex SDK at {root2} ..."))
    );
}

#[test]
fn unreadable_subdir_exits_one_with_children_npe_trace() {
    let Some(sdk) = sdk_or_skip() else { return };
    let temp = build_fixture(&sdk, "unreadable");
    standard_project(&temp.path, "projA", "en_US");
    let sub = temp
        .path
        .join("frameworks/projects/projA/bundles/en_US/sub");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&sub, std::fs::Permissions::from_mode(0o000)).expect("chmod");
        let unreadable = std::fs::read_dir(&sub).is_err();
        if !unreadable {
            std::fs::set_permissions(&sub, std::fs::Permissions::from_mode(0o755))
                .expect("restore");
            return;
        }
        let res = run_port(&temp.path, &["en_US", "fr_FR"]);
        std::fs::set_permissions(&sub, std::fs::Permissions::from_mode(0o755)).expect("restore");
        assert_eq!(res.code, 1);
        assert!(res.stdout.contains("In Flex SDK at "));
        assert_eq!(
            res.stderr,
            "Exception in thread \"main\" java.lang.NullPointerException: Cannot read the array length because \"children\" is null\n\
             \tat flex2.tools.CopyLocale.copyDirectory(CopyLocale.java:214)\n\
             \tat flex2.tools.CopyLocale.copyDirectory(CopyLocale.java:217)\n\
             \tat flex2.tools.CopyLocale.copyPropertiesFiles(CopyLocale.java:199)\n\
             \tat flex2.tools.CopyLocale.run(CopyLocale.java:108)\n\
             \tat flex2.tools.CopyLocale.main(CopyLocale.java:52)\n"
        );
        assert!(
            !temp
                .path
                .join("frameworks/locale/fr_FR/projA_rb.swc")
                .exists()
        );
    }
}
