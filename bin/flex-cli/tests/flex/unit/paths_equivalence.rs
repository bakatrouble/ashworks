//! FLEX-2 paths-extras equivalence: `--external-library-path`,
//! `--locale`, `--theme` and `--namespace` on `flex build`/`check`
//! delegate byte-identically (modulo the SWF byte-count mask) to
//! the equivalent direct `mxmlc` invocation on the same hermetic
//! fixture. Translate-level rows (forms, empties, order) live in
//! `gnu_equivalence.rs`; surface rejections in `gnu_errors.rs`.

use super::{
    exit_n, flex_base, masked_tag_dump, mxmlc_base, run_flex, run_mxmlc, scratch,
    stdout_modulo_byte_counts, write_file,
};

fn to_owned(args: &[&str]) -> Vec<String> {
    args.iter().map(std::string::ToString::to_string).collect()
}

/// Fixture paths for the paths-extras flags: an `externs` dir, a
/// theme CSS file and a namespace manifest, all absolute.
struct PathsFixture {
    externs: String,
    theme: String,
    namespace: String,
}

fn fixture(dir: &std::path::Path) -> PathsFixture {
    std::fs::create_dir_all(dir.join("frameworks/libs")).expect("mkdir libs");
    write_file(dir, "theme.css", "global { font-family: Arial; }\n");
    write_file(
        dir,
        "manifest.xml",
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<componentPackage></componentPackage>\n",
    );
    PathsFixture {
        externs: dir.join("frameworks/libs").display().to_string(),
        theme: dir.join("theme.css").display().to_string(),
        namespace: format!(
            "http://example.com/m,{}",
            dir.join("manifest.xml").display()
        ),
    }
}

#[test]
fn build_with_paths_extras_matches_mxmlc() {
    let dir = scratch("paths-build");
    let paths = fixture(&dir);
    let src = write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let out = dir.join("Solo.swf");
    let out_arg = out.display().to_string();
    let src_arg = src.display().to_string();

    // Modern spellings on the flex side; the canonical mxmlc
    // spellings (--compiler.external-library-path) on the other.
    let mut flex_args = flex_base(&dir, "build");
    flex_args.extend(to_owned(&[
        "--output",
        &out_arg,
        "--external-library-path",
        &paths.externs,
        "--locale",
        "en_US",
        "--theme",
        &paths.theme,
        "--namespace",
        &paths.namespace,
        &src_arg,
    ]));
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);
    assert_eq!(exit_n(flex_code), 0, "flex stderr: {flex_err}");
    let flex_swf = std::fs::read(&out).expect("flex wrote the SWF");
    std::fs::remove_file(&out).expect("remove flex SWF");

    // The mxmlc side spells the paths extras in the canonical
    // `=` forms `flex` emits: the space form of a list variable
    // directly before a file-spec is the pipeline's ambiguous-
    // argument-list rejection (probed), which the `=` translation
    // exists to avoid.
    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(to_owned(&[
        "--output",
        &out_arg,
        &format!("--compiler.external-library-path={}", paths.externs),
        "--locale=en_US",
        &format!("--theme={}", paths.theme),
        &format!("--namespace={}", paths.namespace),
        &src_arg,
    ]));
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);
    assert_eq!(exit_n(mx_code), 0, "mxmlc stderr: {mx_err}");
    let mx_swf = std::fs::read(&out).expect("mxmlc wrote the SWF");

    assert_eq!(exit_n(flex_code), exit_n(mx_code), "exit parity");
    assert_eq!(flex_err, mx_err, "stderr parity");
    assert_eq!(
        stdout_modulo_byte_counts(&flex_out),
        stdout_modulo_byte_counts(&mx_out),
        "stdout parity modulo SWF byte-count (encoder length nondeterminism)"
    );
    assert_eq!(
        masked_tag_dump(&flex_swf),
        masked_tag_dump(&mx_swf),
        "masked SWF parity (modulo compilation_date/DebugId)"
    );
}

#[test]
fn check_with_paths_extras_matches_mxmlc() {
    let dir = scratch("paths-check");
    let paths = fixture(&dir);
    let src = write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let src_arg = src.display().to_string();

    let mut flex_args = flex_base(&dir, "check");
    flex_args.extend(to_owned(&[
        "--external-library-path",
        &paths.externs,
        "--locale",
        "en_US",
        "--theme",
        &paths.theme,
        "--namespace",
        &paths.namespace,
        &src_arg,
    ]));
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);
    assert_eq!(exit_n(flex_code), 0, "flex stderr: {flex_err}");

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(to_owned(&[
        "--compiler.external-library-path",
        &paths.externs,
        "--locale",
        "en_US",
        "--theme",
        &paths.theme,
        "--namespace",
        &paths.namespace,
        "--check",
        &src_arg,
    ]));
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);
    assert_eq!(exit_n(mx_code), 0, "mxmlc stderr: {mx_err}");

    assert_eq!(exit_n(flex_code), exit_n(mx_code), "exit parity");
    assert_eq!(flex_out, mx_out, "stdout parity");
    assert_eq!(flex_err, mx_err, "stderr parity");
    assert!(!dir.join("Solo.swf").exists(), "check wrote a SWF");
}

#[test]
fn missing_theme_delegates_pipeline_error() {
    // A theme file that cannot be opened is the pipeline's own
    // exit-1 diagnostic on both surfaces (forwarded verbatim,
    // not a flex-layer rejection).
    let dir = scratch("paths-missing-theme");
    let src = write_file(
        &dir,
        "Solo.as",
        "package { public class Solo { public function Solo() {} } }\n",
    );
    let missing = dir.join("nope.css").display().to_string();
    let src_arg = src.display().to_string();

    let mut flex_args = flex_base(&dir, "build");
    flex_args.push("--diagnostics-format=text".to_string());
    flex_args.extend(to_owned(&["--theme", &missing, &src_arg]));
    let (flex_code, flex_out, flex_err) = run_flex(&flex_args);

    let mut mxmlc_args = mxmlc_base(&dir);
    mxmlc_args.extend(to_owned(&[&format!("--theme={missing}"), &src_arg]));
    let (mx_code, mx_out, mx_err) = run_mxmlc(&mxmlc_args);

    assert_eq!(exit_n(flex_code), 1, "flex stderr: {flex_err}");
    assert_eq!(exit_n(flex_code), exit_n(mx_code), "exit parity");
    assert_eq!(flex_out, mx_out, "stdout parity");
    assert_eq!(flex_err, mx_err, "stderr parity");
    assert!(flex_err.contains("unable to open"), "stderr: {flex_err}");
    assert!(flex_err.contains("nope.css"), "stderr: {flex_err}");
    assert!(!dir.join("Solo.swf").exists(), "error build wrote a SWF");
}
