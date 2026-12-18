//! Argument handling and reference NPE traces (`CopyLocale.java`).

use flex_sdk_cli::copylocale::paths::{
    file_name, java_join, normalize, substring_from_utf16, utf16_len,
};

use crate::common::{TempDir, run_port, run_port_env};

fn run_hermetic(args: &[&str]) -> (i32, String, String) {
    let res = run_port_env(None, &[], args);
    (res.code, res.stdout, res.stderr)
}

#[test]
fn wrong_arg_count_prints_usage_for_any_other_count() {
    for args in [
        vec![],
        vec!["en_US"],
        vec!["a", "b", "c"],
        vec!["-help"],
        vec!["-version"],
    ] {
        let (code, out, err) = run_hermetic(&args);
        assert_eq!(code, 0, "args={args:?}");
        assert_eq!(out, "Usage: copylocale src_locale dst_locale\n");
        assert!(err.is_empty(), "args={args:?} err={err:?}");
    }
}

#[test]
fn missing_application_home_reproduces_file_init_npe() {
    let (code, out, err) = run_hermetic(&["en_US", "fr_FR"]);
    assert_eq!(code, 1);
    assert!(out.is_empty());
    assert_eq!(
        err,
        "Exception in thread \"main\" java.lang.NullPointerException\n\
         \tat java.base/java.io.File.<init>(File.java:288)\n\
         \tat flex2.tools.CopyLocale.checkArguments(CopyLocale.java:132)\n\
         \tat flex2.tools.CopyLocale.run(CopyLocale.java:100)\n\
         \tat flex2.tools.CopyLocale.main(CopyLocale.java:52)\n"
    );
}

#[test]
fn dash_args_are_locale_names_when_count_is_two() {
    let temp = TempDir::new("dashargs");
    std::fs::create_dir_all(temp.path.join("frameworks/projects")).expect("projects");
    let res = run_port(&temp.path, &["-help", "fr_FR"]);
    assert_eq!(res.code, 0);
    assert!(res.stdout.starts_with("In Flex SDK at "));
    assert!(res.stderr.is_empty());
}

#[test]
fn missing_projects_dir_with_trace() {
    let temp = TempDir::new("noproj");
    std::fs::create_dir_all(temp.path.join("frameworks")).expect("frameworks");
    let res = run_port(&temp.path, &["en_US", "fr_FR"]);
    assert_eq!(res.code, 1);
    assert!(res.stdout.is_empty());
    assert_eq!(
        res.stderr,
        "Exception in thread \"main\" java.lang.NullPointerException: Cannot read the array length because \"projectDirs\" is null\n\
         \tat flex2.tools.CopyLocale.checkArguments(CopyLocale.java:142)\n\
         \tat flex2.tools.CopyLocale.run(CopyLocale.java:100)\n\
         \tat flex2.tools.CopyLocale.main(CopyLocale.java:52)\n"
    );
}

#[test]
fn java_file_path_helpers() {
    assert_eq!(normalize("/a//b/./c/"), "/a/b/c");
    assert_eq!(normalize("."), ".");
    assert_eq!(normalize("a/../b"), "a/../b");
    assert_eq!(normalize("/"), "/");
    assert_eq!(java_join("/root/", "x"), "/root/x");
    assert_eq!(java_join("/root", "/abs"), "/abs");
    assert_eq!(java_join(".", "frameworks/projects"), "frameworks/projects");
    assert_eq!(file_name("/a/b/c.txt"), "c.txt");
    assert_eq!(substring_from_utf16("/sdk/frameworks/x", 5), "frameworks/x");
    assert_eq!(utf16_len("a😀b"), 4);
}
