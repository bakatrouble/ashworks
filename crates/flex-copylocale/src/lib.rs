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

use crate::copy::CopyFail;
use crate::paths::{exists, java_join, list_names, normalize};
use flex_cli_kit::{Env, ExitCode, Invocation};

/// The in-process `Compc.compc` runner the copy phase hands
/// each compiled bundle SWC to. The legacy binary wires it
/// to `flex-compiler`'s `compc` pipeline (its result is
/// dropped by the reference tool); modern callers can
/// substitute any argv-shaped compiler runner.
pub type CompcRunner<'a> =
    &'a mut dyn FnMut(&[String], &mut dyn std::io::Write, &mut dyn std::io::Write);

/// Run the tool over the invocation; returns the exit code
/// (success except on the reference's NPE paths).
pub fn run(inv: &mut Invocation<'_>, compile: CompcRunner<'_>) -> ExitCode {
    let args = inv.arg_strings();
    if args.len() != 2 {
        inv.reporter()
            .info("Usage: copylocale src_locale dst_locale");
        return ExitCode::Success;
    }
    let sdk_raw = application_home(inv.env());
    let mut rep = inv.reporter();
    let Some(sdk_raw) = sdk_raw else {
        let _ = write!(rep.stderr(), "{}", npe_file_init_trace());
        return ExitCode::Failure;
    };
    let sdk_dir = normalize(&sdk_raw);
    let src_locale = &args[0];
    let dst_locale = &args[1];

    let projects_dir = java_join(&sdk_dir, "frameworks/projects");
    let Some(project_entries) = list_names(&projects_dir) else {
        let _ = write!(rep.stderr(), "{}", npe_project_dirs_trace());
        return ExitCode::Failure;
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
            rep.error(&format!("Directory \"{src_locale_dir}\" does not exist"));
            success = false;
        }
    }
    if !success {
        return ExitCode::Success;
    }

    let _ = writeln!(rep.stdout(), "In Flex SDK at {sdk_dir} ...");
    let (out, err) = rep.split();
    for project in &projects {
        match copy::copy_properties_files(&sdk_dir, project, src_locale, dst_locale, out, err) {
            Ok(bundle_names) => {
                compile::compile_swc(
                    &sdk_dir,
                    project,
                    dst_locale,
                    &bundle_names,
                    out,
                    err,
                    compile,
                );
            }
            Err(CopyFail::PropertiesList) => {
                let _ = write!(err, "{}", npe_properties_trace());
                return ExitCode::Failure;
            }
            Err(CopyFail::ChildrenList(depth)) => {
                let _ = write!(err, "{}", npe_children_trace(depth));
                return ExitCode::Failure;
            }
            // Io is caught and reported inside
            // copy_properties_files; it never escapes.
            Err(CopyFail::Io) => return ExitCode::Success,
        }
    }
    ExitCode::Success
}

/// `System.getProperty("application.home")`: a `-D` on the
/// JVM command line (modeled from `JAVA_TOOL_OPTIONS` by
/// `flex-config`), else the launcher's `$FLEX_HOME`
/// equivalent. The Java tool NPEs when neither is present
/// (`new File(null)`, `CopyLocale.java:132`).
fn application_home(env: &Env) -> Option<String> {
    if let Some(v) = flex_config::system_property("application.home") {
        return Some(v);
    }
    env.var("FLEX_HOME")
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
