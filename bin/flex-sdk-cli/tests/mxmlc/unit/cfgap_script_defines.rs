//! FLEX-38 cfgaps e2e pins through the public `cli::run`: MXML
//! `<Script>` bodies parse under the compile's `-define` set
//! (item 5), and non-`CONFIG` namespaces work end to end
//! (item 3). Reference behavior probed against mxmlc 4.16.1.

use std::path::{Path, PathBuf};

use super::cli_basic::run_to_string;

fn scratch(name: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir =
        std::env::temp_dir().join(format!("mxmlc-cli-unit-{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/mxmlc")
        .join("fixtures")
        .join("minimal-flex-config.xml")
}

/// Compile `file` in `dir` with the fixture config and no SDK
/// flexlib, mirroring `cli_diagnostics::compile`.
fn compile(dir: &Path, file: &str, extra: &[&str]) -> (u8, String, String) {
    let target = dir.join(file).to_string_lossy().into_owned();
    let mut args: Vec<String> = vec![
        "--flexlib".to_string(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "--load-config".to_string(),
        fixture().to_string_lossy().into_owned(),
    ];
    args.extend(extra.iter().map(std::string::ToString::to_string));
    args.push(target);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run_to_string(&refs)
}

#[test]
fn cfgap5_mxml_script_body_reads_splice_with_defines() {
    let dir = scratch("cfgap5-script");
    std::fs::write(
        dir.join("App.mxml"),
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\n\
         <fx:Script><![CDATA[\n\
         public var hexVal:* = CONFIG::HEX;\n\
         CONFIG::DEBUG { public var dbgVal:* = CONFIG::DEBUG; }\n\
         ]]></fx:Script>\n\
         </s:Application>",
    )
    .expect("write App.mxml");
    // With defines, no config diagnostic surfaces from the
    // script body (hex folds, the DEBUG block compiles).
    let (_, _, err) = compile(
        &dir,
        "App.mxml",
        &["-define=CONFIG::HEX,0x10", "-define=CONFIG::DEBUG,true"],
    );
    assert!(
        !err.contains("Access of undefined property DEBUG"),
        "stderr was: {err}"
    );
    assert!(
        !err.contains("Access of undefined property HEX"),
        "stderr was: {err}"
    );
    assert!(!err.contains("compile time constant"), "stderr was: {err}");
    // Without defines, the same reads are undefined-property
    // errors inside the script body.
    let (_, _, err) = compile(&dir, "App.mxml", &[]);
    assert!(
        err.contains("Access of undefined property DEBUG"),
        "stderr was: {err}"
    );
}

#[test]
fn cfgap3_mxmlc_define_non_config_namespace() {
    let dir = scratch("cfgap3-appns");
    std::fs::write(
        dir.join("C.as"),
        "package { public class C { public var v:* = APP::version; } }",
    )
    .expect("write C.as");
    let (_, _, err) = compile(&dir, "C.as", &["-define=APP::version,42"]);
    assert!(
        !err.contains("undefined property version"),
        "stderr was: {err}"
    );
    assert!(!err.contains("compile time constant"), "stderr was: {err}");
}

#[test]
fn cfgap1_mxmlc_nonliteral_define_e2e() {
    let dir = scratch("cfgap1-hex");
    std::fs::write(
        dir.join("C.as"),
        "package { public class C { public var v:* = CONFIG::HEX; } }",
    )
    .expect("write C.as");
    let (_, _, err) = compile(&dir, "C.as", &["-define=CONFIG::HEX,0x10"]);
    assert!(
        !err.contains("Access of undefined property HEX"),
        "stderr was: {err}"
    );
    assert!(!err.contains("compile time constant"), "stderr was: {err}");
    // A null define is rejected at the generated const (1:1)
    // plus Access at the read, like the reference.
    let (_, _, err) = compile(&dir, "C.as", &["-define=CONFIG::HEX,null"]);
    assert!(
        err.contains("The initializer for a configuration value must be a compile time constant."),
        "stderr was: {err}"
    );
}
