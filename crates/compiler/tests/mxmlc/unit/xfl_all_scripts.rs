//! `<IncludeAllScripts>`: every exported script class compiles, not
//! only the closure reachable from the document and linkage classes.

use std::path::PathBuf;

use super::cli_basic::run_to_string;

fn package(include_all: bool) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!(
        "mxmlc-xfl-all-{}-{include_all}",
        std::process::id()
    ));
    let package = dir.join("AllPkg.xfl");
    std::fs::create_dir_all(package.join("scripts")).expect("package dir");
    let doc = r#"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008">
 <timelines><DOMTimeline name="Main Timeline"><layers>
  <DOMLayer name="L"><frames><DOMFrame index="0" duration="1"><elements/></DOMFrame></frames></DOMLayer>
 </layers></DOMTimeline></timelines>
</DOMDocument>"#;
    std::fs::write(package.join("DOMDocument.xml"), doc).expect("DOMDocument.xml");
    let flag = if include_all {
        "<IncludeAllScripts>1</IncludeAllScripts>"
    } else {
        ""
    };
    let publish = format!(
        "<flash_profiles><flash_profile name=\"Default\" current=\"true\">\
         <PublishFlashProperties enabled=\"true\">{flag}\
         <DocumentClass>App</DocumentClass></PublishFlashProperties>\
         </flash_profile></flash_profiles>"
    );
    std::fs::write(package.join("PublishSettings.xml"), publish).expect("PublishSettings.xml");
    std::fs::write(
        package.join("scripts/App.as"),
        "package { public class App { } }",
    )
    .expect("App.as");
    std::fs::write(
        package.join("scripts/Hidden.as"),
        "package { public class Hidden { } }",
    )
    .expect("Hidden.as");
    (dir, package)
}

fn build_contains_hidden(include_all: bool) -> bool {
    let (dir, package) = package(include_all);
    let output = dir.join("output.swf");
    let fixture = golden_harness::corpus::manifest_dir()
        .join("tests/mxmlc")
        .join("fixtures")
        .join("minimal-flex-config.xml");
    let args = [
        "--flexlib".to_string(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "--load-config".to_string(),
        fixture.to_string_lossy().into_owned(),
        "-output".to_string(),
        output.to_string_lossy().into_owned(),
        package.to_string_lossy().into_owned(),
    ];
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let (code, _, err) = run_to_string(&refs);
    assert_eq!(code, 0, "stderr was: {err}");
    let bytes = std::fs::read(&output).expect("output.swf");
    let buf = swf::decompress_swf(&bytes[..]).expect("decompress");
    buf.data.windows(6).any(|w| w == b"Hidden")
}

#[test]
fn include_all_scripts_compiles_unreferenced_classes() {
    assert!(!build_contains_hidden(false));
    assert!(build_contains_hidden(true));
}
