//! `copylocale-cli`: `bin/copylocale` equivalent — port of
//! `flex2.tools.CopyLocale` (FLEX-36 slice 3).
//!
//! Copies a source locale's `.properties` trees under
//! `{application.home}/frameworks/projects/<project>/bundles/`
//! to a destination locale and compiles each project's
//! resource-bundle SWC in-process via `Compc.compc` (the
//! workspace `compc-cli`). The tool has no configuration
//! buffer: exactly two positional arguments, no help or
//! version handling, and exit 0 on every handled path —
//! only the reference's uncaught NPEs exit 1 (their JVM
//! stack traces are reproduced verbatim; see
//! `docs/workflow/small-tools.md`).

pub mod compile;
pub mod copy;
pub mod paths;

use crate::copylocale::copy::CopyFail;
use crate::copylocale::paths::{exists, java_join, list_names, normalize};

/// Run the tool over `args` (without argv[0]); returns the
/// exit code (0 except on the reference's NPE paths).
pub fn run(args: &[String], out: &mut dyn std::fmt::Write, err: &mut dyn std::fmt::Write) -> i32 {
    if args.len() != 2 {
        let _ = writeln!(out, "Usage: copylocale src_locale dst_locale");
        return 0;
    }
    let Some(sdk_raw) = application_home() else {
        let _ = write!(err, "{}", npe_file_init_trace());
        return 1;
    };
    let sdk_dir = normalize(&sdk_raw);
    let src_locale = &args[0];
    let dst_locale = &args[1];

    let projects_dir = java_join(&sdk_dir, "frameworks/projects");
    let Some(project_entries) = list_names(&projects_dir) else {
        let _ = write!(err, "{}", npe_project_dirs_trace());
        return 1;
    };
    let mut projects: Vec<String> = Vec::new();
    let mut success = true;
    for entry in &project_entries {
        let bundles_dir = java_join(&java_join(&projects_dir, entry), "bundles");
        if !exists(&bundles_dir) {
            continue;
        }
        projects.push(entry.clone());
        let src_locale_dir = java_join(&bundles_dir, src_locale);
        if !exists(&src_locale_dir) {
            let _ = writeln!(err, "Error: Directory \"{src_locale_dir}\" does not exist");
            success = false;
        }
    }
    if !success {
        return 0;
    }

    let _ = writeln!(out, "In Flex SDK at {sdk_dir} ...");
    for project in &projects {
        match copy::copy_properties_files(&sdk_dir, project, src_locale, dst_locale, out, err) {
            Ok(bundle_names) => {
                compile::compile_swc(&sdk_dir, project, dst_locale, &bundle_names, out, err);
            }
            Err(CopyFail::PropertiesList) => {
                let _ = write!(err, "{}", npe_properties_trace());
                return 1;
            }
            Err(CopyFail::ChildrenList(depth)) => {
                let _ = write!(err, "{}", npe_children_trace(depth));
                return 1;
            }
            // Io is caught and reported inside
            // copy_properties_files; it never escapes.
            Err(CopyFail::Io) => return 0,
        }
    }
    0
}

/// `System.getProperty("application.home")`: a `-D` on the
/// JVM command line (modeled from `JAVA_TOOL_OPTIONS` by
/// `flex-config`), else the launcher's `$FLEX_HOME`
/// equivalent. The Java tool NPEs when neither is present
/// (`new File(null)`, `CopyLocale.java:132`).
fn application_home() -> Option<String> {
    if let Some(v) = flex_config::system_property("application.home") {
        return Some(v);
    }
    std::env::var("FLEX_HOME").ok()
}

// ---------------------------------------------------------------------------
// Uncaught-NPE stack traces (OpenJDK 27 output, as produced by
// the reference on this host; the frames are the CopyLocale
// call sites in CopyLocale.java).
// ---------------------------------------------------------------------------

fn npe_file_init_trace() -> &'static str {
    "Exception in thread \"main\" java.lang.NullPointerException\n\tat java.base/java.io.File.<init>(File.java:288)\n\tat flex2.tools.CopyLocale.checkArguments(CopyLocale.java:132)\n\tat flex2.tools.CopyLocale.run(CopyLocale.java:100)\n\tat flex2.tools.CopyLocale.main(CopyLocale.java:52)\n"
}

fn npe_project_dirs_trace() -> &'static str {
    "Exception in thread \"main\" java.lang.NullPointerException: Cannot read the array length because \"projectDirs\" is null\n\tat flex2.tools.CopyLocale.checkArguments(CopyLocale.java:142)\n\tat flex2.tools.CopyLocale.run(CopyLocale.java:100)\n\tat flex2.tools.CopyLocale.main(CopyLocale.java:52)\n"
}

fn npe_properties_trace() -> &'static str {
    "Exception in thread \"main\" java.lang.NullPointerException: Cannot read the array length because \"propertiesFiles\" is null\n\tat flex2.tools.CopyLocale.copyPropertiesFiles(CopyLocale.java:175)\n\tat flex2.tools.CopyLocale.run(CopyLocale.java:108)\n\tat flex2.tools.CopyLocale.main(CopyLocale.java:52)\n"
}

fn npe_children_trace(depth: usize) -> String {
    let mut out = String::from(
        "Exception in thread \"main\" java.lang.NullPointerException: Cannot read the array length because \"children\" is null\n\tat flex2.tools.CopyLocale.copyDirectory(CopyLocale.java:214)\n",
    );
    for _ in 0..depth {
        out.push_str("\tat flex2.tools.CopyLocale.copyDirectory(CopyLocale.java:217)\n");
    }
    out.push_str(
        "\tat flex2.tools.CopyLocale.copyPropertiesFiles(CopyLocale.java:199)\n\tat flex2.tools.CopyLocale.run(CopyLocale.java:108)\n\tat flex2.tools.CopyLocale.main(CopyLocale.java:52)\n",
    );
    out
}
