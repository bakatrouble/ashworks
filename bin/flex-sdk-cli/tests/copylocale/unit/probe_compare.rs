//! Probe-compare against the Java reference tool when the SDK + JVM
//! are present: exit code, stdout/stderr (SWC byte count masked),
//! copied project trees and semantic SWC contents match.

use std::path::Path;
use std::process::Command;

use crate::common::{
    add_project, build_fixture, normalize_output, reference_sdk_or_skip, run_port,
    standard_project, swc_summary, tree_snapshot,
};

fn java_available(sdk: &Path) -> bool {
    sdk.join("lib/copylocale.jar").is_file()
        && Command::new("java")
            .arg("-version")
            .output()
            .is_ok_and(|o| o.status.success())
}

fn run_reference(sdk: &Path, fixture: &Path, src: &str, dst: &str) -> (i32, String, String) {
    let output = Command::new("java")
        .arg("-Xmx384m")
        .arg(format!("-Dapplication.home={}", fixture.display()))
        .arg("-jar")
        .arg(sdk.join("lib/copylocale.jar"))
        .arg(src)
        .arg(dst)
        .env("PLAYERGLOBAL_HOME", sdk.join("frameworks/libs/player"))
        .output()
        .expect("spawn reference java");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn locale_swc_summaries(root: &Path, dst: &str) -> Vec<(String, String)> {
    let dir = root.join("frameworks/locale").join(dst);
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut out: Vec<(String, String)> = entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "swc"))
        .map(|e| {
            (
                e.file_name().to_string_lossy().into_owned(),
                swc_summary(&e.path()),
            )
        })
        .collect();
    out.sort();
    out
}

fn compare_case(sdk: &Path, tag: &str, args: (&str, &str), setup: impl Fn(&Path)) {
    if !java_available(sdk) {
        eprintln!("SKIP probe-compare: java/copylocale.jar unavailable");
        return;
    }
    let ref_fixture = build_fixture(sdk, &format!("ref-{tag}"));
    setup(&ref_fixture.path);
    let port_fixture = build_fixture(sdk, &format!("port-{tag}"));
    setup(&port_fixture.path);

    // Reference (JVM) and port runs use disjoint fixtures, so they
    // run concurrently instead of back-to-back (FLEX-311).
    let ((ref_code, ref_out, ref_err), port) = std::thread::scope(|scope| {
        let reference = scope.spawn(|| run_reference(sdk, &ref_fixture.path, args.0, args.1));
        let port = run_port(&port_fixture.path, &[args.0, args.1]);
        (reference.join().expect("reference run panicked"), port)
    });
    let ref_root = ref_fixture.path.to_string_lossy().into_owned();
    let port_root = port_fixture.path.to_string_lossy().into_owned();
    let norm = |text: &str, root: &str| normalize_output(text).replace(root, "<ROOT>");
    assert_eq!(port.code, ref_code, "[{tag}] exit");
    assert_eq!(
        norm(&port.stdout, &port_root),
        norm(&ref_out, &ref_root),
        "[{tag}] stdout"
    );
    assert_eq!(
        port.stderr.replace(&port_root, "<ROOT>"),
        ref_err.replace(&ref_root, "<ROOT>"),
        "[{tag}] stderr"
    );
    let ref_projects = tree_snapshot(&ref_fixture.path.join("frameworks/projects"));
    let port_projects = tree_snapshot(&port_fixture.path.join("frameworks/projects"));
    assert_eq!(port_projects, ref_projects, "[{tag}] copied tree");
    assert_eq!(
        locale_swc_summaries(&port_fixture.path, args.1),
        locale_swc_summaries(&ref_fixture.path, args.1),
        "[{tag}] compiled SWC semantics"
    );
}

#[test]
fn probe_compare_basic_copy_compile() {
    let Some(sdk) = reference_sdk_or_skip() else {
        return;
    };
    compare_case(&sdk, "basic", ("en_US", "fr_FR"), |root| {
        standard_project(root, "projA", "en_US");
    });
}

#[test]
fn probe_compare_same_locale_quirk() {
    let Some(sdk) = reference_sdk_or_skip() else {
        return;
    };
    compare_case(&sdk, "same", ("en_US", "en_US"), |root| {
        standard_project(root, "projA", "en_US");
    });
}

#[test]
fn probe_compare_multi_project_and_empty_bundle_compile_error() {
    let Some(sdk) = reference_sdk_or_skip() else {
        return;
    };
    compare_case(&sdk, "twoproj", ("en_US", "fr_FR"), |root| {
        let en_a = add_project(root, "projA", "en_US");
        std::fs::write(en_a.join("notes.txt"), "plain\n").expect("notes");
        let en_z = add_project(root, "projZ", "en_US");
        std::fs::write(en_z.join("z.properties"), "hi=Hi\n").expect("z");
    });
}

#[test]
fn probe_compare_dotted_bundle_error() {
    let Some(sdk) = reference_sdk_or_skip() else {
        return;
    };
    compare_case(&sdk, "dotted", ("en_US", "fr_FR"), |root| {
        let en = add_project(root, "projA", "en_US");
        std::fs::write(en.join("foo.bar.properties"), "x=X\n").expect("foo.bar");
    });
}
