//! Copy phase (`CopyLocale.copyPropertiesFiles` / `copyDirectory`) and
//! the checkArguments paths that stop before compilation.

use flex_copylocale::copy::{CopyFail, copy_properties_files};

use crate::common::{TempDir, run_port};

fn capture_copy(
    root: &std::path::Path,
    project: &str,
    src: &str,
    dst: &str,
) -> (Result<Vec<String>, CopyFail>, String, String) {
    let sdk = root.to_string_lossy().into_owned();
    let mut out: Vec<u8> = Vec::new();
    let mut err: Vec<u8> = Vec::new();
    let res = copy_properties_files(&sdk, project, src, dst, &mut out, &mut err);
    (
        res,
        String::from_utf8(out).expect("copy stdout is utf8"),
        String::from_utf8(err).expect("copy stderr is utf8"),
    )
}

#[test]
fn missing_src_locale_errors_for_every_project_and_copies_nothing() {
    let temp = TempDir::new("missingsrc");
    let a = temp.path.join("frameworks/projects/projA/bundles/de_DE");
    let b = temp.path.join("frameworks/projects/projB/bundles/da_DK");
    std::fs::create_dir_all(&a).expect("a");
    std::fs::create_dir_all(&b).expect("b");
    std::fs::write(a.join("x.properties"), "x=X\n").expect("x");
    let res = run_port(&temp.path, &["en_US", "fr_FR"]);
    assert_eq!(res.code, 0);
    assert!(res.stdout.is_empty());
    let mut lines: Vec<&str> = res.stderr.lines().collect();
    lines.sort_unstable();
    let root = temp.path.to_string_lossy();
    let mut expected = vec![
        format!(
            "Error: Directory \"{root}/frameworks/projects/projA/bundles/en_US\" does not exist"
        ),
        format!(
            "Error: Directory \"{root}/frameworks/projects/projB/bundles/en_US\" does not exist"
        ),
    ];
    expected.sort();
    assert_eq!(lines, expected);
    assert!(
        !temp
            .path
            .join("frameworks/projects/projA/bundles/fr_FR")
            .exists()
    );
    assert!(
        !temp
            .path
            .join("frameworks/projects/projB/bundles/fr_FR")
            .exists()
    );
}

#[test]
fn src_locale_is_a_file_reproduces_properties_list_npe() {
    let temp = TempDir::new("srcfile");
    let bundles = temp.path.join("frameworks/projects/projA/bundles");
    std::fs::create_dir_all(&bundles).expect("bundles");
    std::fs::write(bundles.join("en_US"), "x").expect("file");
    let res = run_port(&temp.path, &["en_US", "fr_FR"]);
    let root = temp.path.to_string_lossy();
    assert_eq!(res.code, 1);
    assert_eq!(res.stdout, format!("In Flex SDK at {root} ...\n"));
    assert_eq!(
        res.stderr,
        "Exception in thread \"main\" java.lang.NullPointerException: Cannot read the array length because \"propertiesFiles\" is null\n\
         \tat flex2.tools.CopyLocale.copyPropertiesFiles(CopyLocale.java:175)\n\
         \tat flex2.tools.CopyLocale.run(CopyLocale.java:108)\n\
         \tat flex2.tools.CopyLocale.main(CopyLocale.java:52)\n"
    );
}

#[test]
fn copy_tree_bundles_and_stdout_shape() {
    let temp = TempDir::new("copytree");
    let en = temp.path.join("frameworks/projects/projA/bundles/en_US");
    std::fs::create_dir_all(en.join("sub/empty")).expect("dirs");
    std::fs::write(en.join("core.properties"), "hello=Hello\n").expect("core");
    std::fs::write(en.join("other.properties"), "bye=Bye\n").expect("other");
    std::fs::write(en.join("notes.txt"), "plain\n").expect("notes");
    std::fs::write(en.join("sub/deep.properties"), "deep=Deep\n").expect("deep");
    std::fs::create_dir_all(en.join("dirbundle.properties")).expect("dirbundle");
    std::fs::write(en.join("dirbundle.properties/inner.properties"), "in=In\n").expect("inner");

    let (res, out, err) = capture_copy(&temp.path, "projA", "en_US", "fr_FR");
    let mut bundles = res.expect("copy ok");
    bundles.sort();
    assert_eq!(bundles, vec!["core", "dirbundle", "other"]);
    assert!(err.is_empty());
    // Direct copy_properties_files starts with the blank separator line.
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], "");
    assert_eq!(
        lines[1],
        "Copying files from frameworks/projects/projA/bundles/en_US"
    );
    assert_eq!(
        lines[2],
        "                to frameworks/projects/projA/bundles/fr_FR:"
    );
    assert_eq!(lines[3], "");
    for name in [
        "core.properties",
        "other.properties",
        "notes.txt",
        "deep.properties",
        "inner.properties",
    ] {
        assert!(lines.contains(&name), "missing {name} in {lines:?}");
    }
    let fr = temp.path.join("frameworks/projects/projA/bundles/fr_FR");
    assert_eq!(
        std::fs::read(fr.join("core.properties")).expect("core copy"),
        b"hello=Hello\n"
    );
    assert_eq!(
        std::fs::read(fr.join("sub/deep.properties")).expect("deep copy"),
        b"deep=Deep\n"
    );
    assert!(fr.join("sub/empty").is_dir());
    assert!(fr.join("dirbundle.properties").is_dir());
}

#[test]
fn same_locale_copy_truncates_files_to_zero_bytes() {
    let temp = TempDir::new("samelocale");
    let en = temp.path.join("frameworks/projects/projA/bundles/en_US");
    std::fs::create_dir_all(&en).expect("dir");
    std::fs::write(en.join("core.properties"), "hello=Hello\n").expect("core");
    std::fs::write(en.join("notes.txt"), "plain\n").expect("notes");
    let (res, out, err) = capture_copy(&temp.path, "projA", "en_US", "en_US");
    assert_eq!(res.expect("copy ok"), vec!["core"]);
    assert!(err.is_empty());
    assert!(out.contains("core.properties"));
    assert_eq!(
        std::fs::metadata(en.join("core.properties"))
            .expect("meta")
            .len(),
        0
    );
    assert_eq!(
        std::fs::metadata(en.join("notes.txt")).expect("meta").len(),
        0
    );
}

#[test]
fn copy_io_failure_reports_error_but_returns_bundles() {
    let temp = TempDir::new("copyio");
    let en = temp.path.join("frameworks/projects/projA/bundles/en_US");
    std::fs::create_dir_all(&en).expect("dir");
    std::fs::write(en.join("core.properties"), "hello=Hello\n").expect("core");
    // Destination path is a regular file: mkdirs fails silently, the
    // first file open throws IOException (caught, reported, run continues).
    std::fs::write(
        temp.path.join("frameworks/projects/projA/bundles/fr_FR"),
        "block",
    )
    .expect("block");
    let (res, out, err) = capture_copy(&temp.path, "projA", "en_US", "fr_FR");
    assert_eq!(res.expect("bundles still returned"), vec!["core"]);
    assert!(out.contains("core.properties"));
    assert_eq!(err, "Error: Can't copy .properties files\n");
}

#[test]
fn unreadable_child_dir_reports_children_list_failure() {
    let temp = TempDir::new("unreadable");
    let en = temp.path.join("frameworks/projects/projA/bundles/en_US");
    std::fs::create_dir_all(en.join("sub")).expect("dir");
    std::fs::write(en.join("core.properties"), "hello=Hello\n").expect("core");
    std::fs::write(en.join("sub/deep.properties"), "deep=Deep\n").expect("deep");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(en.join("sub"), std::fs::Permissions::from_mode(0o000))
            .expect("chmod");
        let unreadable = std::fs::read_dir(en.join("sub")).is_err();
        let (res, _out, err) = capture_copy(&temp.path, "projA", "en_US", "fr_FR");
        std::fs::set_permissions(en.join("sub"), std::fs::Permissions::from_mode(0o755))
            .expect("restore chmod");
        if !unreadable {
            return; // privileged user: permission bits do not block reads
        }
        assert_eq!(res, Err(CopyFail::ChildrenList(1)));
        assert!(err.is_empty());
    }
}
