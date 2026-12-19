//! `CopyLocale.compileSWC` (`CopyLocale.java:240-274`):
//! prints the header, creates the output directory, and
//! runs an in-process `Compc.compc` over the copied
//! bundle sources. The Java call returns void and its
//! errors are only logged (the toolkit error count is
//! ignored by `CopyLocale`), so the result code is
//! dropped and the next project proceeds.

use crate::CompcRunner;
use crate::paths::{java_join, substring_from_utf16, utf16_len};

pub fn compile_swc(
    sdk_dir: &str,
    project: &str,
    dst_locale: &str,
    bundle_names: &[String],
    out: &mut dyn std::io::Write,
    err: &mut dyn std::io::Write,
    compile: CompcRunner<'_>,
) {
    let src_dir = java_join(
        &java_join(
            &java_join(&java_join(sdk_dir, "frameworks/projects"), project),
            "bundles",
        ),
        dst_locale,
    );
    let bundle_string = bundle_names.join(",");
    let output_dir = java_join(&java_join(sdk_dir, "frameworks/locale"), dst_locale);
    let output_swc = java_join(&output_dir, &format!("{project}_rb.swc"));

    let len = utf16_len(sdk_dir) + 1;
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "Compiling resource bundle SWC {}:",
        substring_from_utf16(&output_swc, len)
    );
    let _ = writeln!(out);

    let _ = std::fs::create_dir_all(&output_dir);
    // The Java flexlib token derives from application.home
    // (`{sdkDir}/frameworks`); compc-cli models it with its
    // `-flexlib` flag. Empty sdkDir mirrors the Java
    // `appHome + separator + "frameworks"` concatenation.
    let flexlib = if sdk_dir.is_empty() {
        "/frameworks".to_string()
    } else {
        format!("{sdk_dir}/frameworks")
    };
    let args: Vec<String> = vec![
        format!("-flexlib={flexlib}"),
        format!("-locale={dst_locale}"),
        "-source-path".to_string(),
        src_dir,
        format!("-include-resource-bundles={bundle_string}"),
        "-output".to_string(),
        output_swc,
    ];
    compile(&args, out, err);
}
