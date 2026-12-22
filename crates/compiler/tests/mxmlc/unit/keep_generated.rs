//! `-keep-generated-actionscript`: kept sources land in
//! `<output-dir>/generated` with the reference's file names; the flag
//! off writes nothing. SDK-guarded (real compiles need the built SDK
//! libpath, like `link_external_config`).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::cli_basic::run_to_string;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;

fn scratch(name: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("mxmlc-keepgen-{name}-{n}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

/// Built-SDK root (`$FLEX_HOME` with playerglobal present), or `None`
/// (with a notice) when absent.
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

/// Relative file names (forward slashes) under `root`, recursive.
fn file_names(root: &Path) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if let Ok(rel) = path.strip_prefix(root) {
                out.insert(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    out
}

const APP_MXML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark">
    <s:Button id="b1" label="hi"/>
</s:Application>
"#;

/// Core names the reference writes for a plain app (probed against
/// `$FLEX_HOME/bin/mxmlc -keep-generated-actionscript`).
const CORE_NAMES: &[&str] = &[
    "KeepApp-generated.as",
    "KeepApp-interface.as",
    "_KeepApp_FlexInit-generated.as",
    "_KeepApp_Styles.as",
    "_KeepApp_mx_managers_SystemManager-generated.as",
    "core_properties.as",
];

fn compile_app(name: &str, source: &str, kept: bool) -> Option<(PathBuf, PathBuf)> {
    let flex = flex_home()?;
    let dir = scratch(name);
    let target = dir.join("KeepApp.mxml");
    std::fs::write(&target, source).expect("write source");
    let out_dir = dir.join("out");
    std::fs::create_dir_all(&out_dir).expect("create out dir");
    let output = out_dir.join("output.swf");
    let flexlib = flex.join("frameworks");
    let mut args: Vec<String> = vec![
        "--flexlib".to_string(),
        flexlib.to_string_lossy().into_owned(),
    ];
    if kept {
        args.push("-keep-generated-actionscript".to_string());
    }
    args.push(format!("-output={}", output.display()));
    args.push(target.to_string_lossy().into_owned());
    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let (code, _, err) = run_to_string(&arg_refs);
    assert_eq!(code, 0, "compile failed: {err}");
    Some((dir, out_dir))
}

#[test]
fn keep_generated_writes_reference_names_next_to_output() {
    let Some((dir, out_dir)) = compile_app("on", APP_MXML, true) else {
        return;
    };
    let names = file_names(&out_dir.join("generated"));
    for core in CORE_NAMES {
        assert!(names.contains(*core), "missing {core} in {names:?}");
    }
    // Relative to the output directory, not the source/target dir.
    assert!(
        !dir.join("generated").exists(),
        "generated/ must sit next to the output, not the target"
    );

    // Oracle: the reference binary writes the same core names here.
    let Some(flex) = flex_home() else { return };
    let ref_dir = scratch("ref");
    std::fs::write(ref_dir.join("KeepApp.mxml"), APP_MXML).expect("write ref source");
    let ref_out = ref_dir.join("out");
    std::fs::create_dir_all(&ref_out).expect("create ref out dir");
    let status = std::process::Command::new(flex.join("bin/mxmlc"))
        .args([
            "-keep-generated-actionscript",
            "-output=out/output.swf",
            "KeepApp.mxml",
        ])
        .current_dir(&ref_dir)
        .env("FLEX_HOME", &flex)
        .env("PLAYERGLOBAL_HOME", flex.join("frameworks/libs/player"))
        .output()
        .expect("run reference mxmlc");
    assert!(
        status.status.success(),
        "reference failed: {}",
        String::from_utf8_lossy(&status.stderr)
    );
    let ref_names = file_names(&ref_out.join("generated"));
    for core in CORE_NAMES {
        assert!(ref_names.contains(*core), "reference missing {core}");
    }
}

#[test]
fn keep_generated_off_writes_nothing() {
    let Some((_dir, out_dir)) = compile_app("off", APP_MXML, false) else {
        return;
    };
    assert!(
        !out_dir.join("generated").exists(),
        "flag off must write no generated/"
    );
}

#[test]
fn keep_generated_css_root_writes_style_module() {
    let Some(flex) = flex_home() else { return };
    let dir = scratch("cssroot");
    std::fs::write(dir.join("main.css"), ".big { fontSize: 20; }\n").expect("write css");
    let out_dir = dir.join("out");
    std::fs::create_dir_all(&out_dir).expect("create out dir");
    let output = out_dir.join("output.swf");
    let flexlib = flex.join("frameworks");
    let target = dir.join("main.css");
    let (code, _, err) = run_to_string(&[
        "--flexlib",
        &flexlib.to_string_lossy(),
        "-keep-generated-actionscript",
        &format!("-output={}", output.display()),
        &target.to_string_lossy(),
    ]);
    assert_eq!(code, 0, "compile failed: {err}");
    assert!(
        out_dir.join("generated/main-generated.as").is_file(),
        "kept style module missing: {:?}",
        file_names(&out_dir.join("generated"))
    );
}
