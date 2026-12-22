//! `_CompiledResourceBundleInfo` force-link: Java adds the generated class to
//! `configuration.getIncludes()` because no other code references it by name
//! (`PreLink.java:2667-2670`, "ResourceManager looks it up by name"). The
//! class must therefore appear in the link report even though the target
//! source has no dependency edge to it. SDK-guarded (needs the framework
//! bundles harvested through `-includes`).

use std::path::PathBuf;

use super::cli_basic::run_to_string;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;

fn scratch(name: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "mxmlc-bundleinfo-{name}-{n}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn flex_home() -> Option<PathBuf> {
    let Some(flex) = std::env::var_os("FLEX_HOME").map(PathBuf::from) else {
        eprintln!("skip: FLEX_HOME unset");
        return None;
    };
    if !flex
        .join("frameworks/libs/player/11.1/playerglobal.swc")
        .is_file()
    {
        eprintln!("skip: playerglobal 11.1 absent under FLEX_HOME");
        return None;
    }
    Some(flex)
}

// Synthetic AS root: no dependency on the generated bundle-info class.
const PLAIN_AS: &str =
    "package {\npublic class BareRoot {\n    public function BareRoot() {}\n}\n}\n";

#[test]
fn generated_bundle_info_is_forced_into_the_link() {
    let Some(flex) = flex_home() else { return };
    let dir: PathBuf = scratch("forced");
    let target = dir.join("BareRoot.as");
    std::fs::write(&target, PLAIN_AS).expect("write synthetic source");
    let report = dir.join("link-report.xml");
    let output = dir.join("output.swf");
    let flexlib = flex.join("frameworks");
    let args: Vec<String> = vec![
        "--flexlib".to_string(),
        flexlib.to_string_lossy().into_owned(),
        format!("-link-report={}", report.display()),
        format!("-output={}", output.display()),
        "-includes=mx.controls.Button".to_string(),
        target.to_string_lossy().into_owned(),
    ];
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let (code, _, err) = run_to_string(&refs);
    assert_eq!(code, 0, "compile failed: {err}");

    let text = std::fs::read_to_string(&report).expect("read link report");
    assert!(
        text.contains("<def id=\"_CompiledResourceBundleInfo\" />"),
        "generated bundle-info class was not linked in: {text:?}"
    );
}
