//! Slice 30/31/32: jobs=unset / 1 / 8 / 32 identity for multi-root
//! compc library builds — font-present roots ([Embed] font metadata)
//! plus plain roots, and a failing-root build's first-error
//! order. Exercises the prelink SWC metadata harvest path
//! (parallel per-file reads at jobs > 1) end to end: masked
//! catalog, ABC payloads, stdout/stderr and exit are identical
//! at every jobs value.

use std::process::ExitCode;

use super::jobs::{build_projection, flexlib_fixture, scratch, write_sources};

#[test]
fn multiroot_font_present_and_plain_jobs_identical() {
    let dir = scratch("mr-fonts");
    let src = dir.join("src");
    write_sources(
        &src,
        &[
            ("f.ttf", "not-a-real-font-payload"),
            (
                "Font0.as",
                "package { public class Font0 { [Embed(source=\"f.ttf\", fontName=\"F0\", mimeType=\"application/x-font-truetype\")] public static var C:Class; public function Font0() {} } }\n",
            ),
            (
                "Font1.as",
                "package { public class Font1 { [Embed(source=\"f.ttf\", fontName=\"F1\", mimeType=\"application/x-font-truetype\")] public static var C:Class; public function Font1() {} } }\n",
            ),
            (
                "Plain0.as",
                "package { public class Plain0 { public function Plain0() {} public function v():int { return 1; } } }\n",
            ),
            (
                "Plain1.as",
                "package { public class Plain1 { public var p:Plain0; public function Plain1() {} public function w():int { return 2; } } }\n",
            ),
        ],
    );
    let flexlib = flexlib_fixture(&dir, 6);
    let classes = "Font0,Font1,Plain0,Plain1";

    let unset = build_projection(&flexlib, &src, &dir.join("out-unset"), None, classes);
    let serial = build_projection(&flexlib, &src, &dir.join("out-1"), Some("-jobs=1"), classes);
    let parallel = build_projection(&flexlib, &src, &dir.join("out-8"), Some("-jobs=8"), classes);
    let parallel32 = build_projection(
        &flexlib,
        &src,
        &dir.join("out-32"),
        Some("-jobs=32"),
        classes,
    );

    assert_eq!(
        unset.0,
        ExitCode::SUCCESS,
        "unset build failed: {}",
        unset.2
    );
    assert!(!unset.4.is_empty(), "library must carry ABC payloads");
    assert!(
        unset.3.contains("FlexModuleFactory"),
        "font roots must pick the FlexModuleFactory variant: {}",
        unset.3
    );
    assert_eq!(unset, serial, "jobs unset vs jobs=1 projections differ");
    assert_eq!(serial, parallel, "jobs=1 vs jobs=8 projections differ");
    assert_eq!(serial, parallel32, "jobs=1 vs jobs=32 projections differ");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn multiroot_failing_build_first_error_identical_across_jobs() {
    let dir = scratch("mr-broken");
    let src = dir.join("src");
    write_sources(
        &src,
        &[
            (
                "Font0.as",
                "package { public class Font0 { [Embed(source=\"f.ttf\", fontName=\"F0\", mimeType=\"application/x-font-truetype\")] public static var C:Class; public function Font0() {} } }\n",
            ),
            (
                "Broken1.as",
                "package { public class Broken1 { public function Broken1( { } }\n",
            ),
            (
                "Broken2.as",
                "package { public class Broken2 { public function Broken2( { } }\n",
            ),
        ],
    );
    let flexlib = flexlib_fixture(&dir, 3);
    let classes = "Font0,Broken1,Broken2";

    let unset = build_projection(&flexlib, &src, &dir.join("out-unset"), None, classes);
    let serial = build_projection(&flexlib, &src, &dir.join("out-1"), Some("-jobs=1"), classes);
    let parallel = build_projection(&flexlib, &src, &dir.join("out-8"), Some("-jobs=8"), classes);
    let parallel32 = build_projection(
        &flexlib,
        &src,
        &dir.join("out-32"),
        Some("-jobs=32"),
        classes,
    );

    assert_eq!(unset.0, ExitCode::from(1), "broken build must fail");
    assert!(unset.2.contains("Broken1.as"), "stderr was: {}", unset.2);
    assert!(!unset.2.contains("Broken2.as"), "stderr was: {}", unset.2);
    assert_eq!(unset, serial, "jobs unset vs jobs=1 failure differs");
    assert_eq!(serial, parallel, "jobs=1 vs jobs=8 failure differs");
    assert_eq!(serial, parallel32, "jobs=1 vs jobs=32 failure differs");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[allow(
    clippy::cognitive_complexity,
    reason = "flat per-field identity assertions over the same projections"
)]
fn duplicate_def_roots_jobs_identical() {
    let dir = scratch("mr-dups");
    let src_a = dir.join("src-a");
    let src_b = dir.join("src-b");
    write_sources(
        &src_a,
        &[(
            "com/acme/Dup.as",
            "package com.acme { public class Dup { public function Dup() {} public function a():int { return 1; } } }\n",
        )],
    );
    write_sources(
        &src_b,
        &[(
            "com/acme/Dup.as",
            "package com.acme { public class Dup { public function Dup() {} public function b():int { return 2; } } }\n",
        )],
    );
    let flexlib = flexlib_fixture(&dir, 3);
    let build = |out_dir: &std::path::Path, flag: Option<&str>| {
        let mut args = vec![
            format!("--flexlib={}", flexlib.display()),
            format!("-output={}", out_dir.display()),
            "-directory=true".to_string(),
            format!("-source-path={}", src_a.display()),
            format!("-source-path={}", src_b.display()),
            "-include-classes=com.acme.Dup".to_string(),
        ];
        if let Some(flag) = flag {
            args.push(flag.to_string());
        }
        let (code, out, err) = super::jobs::run_cli(&args);
        let catalog = std::fs::read_to_string(out_dir.join("catalog.xml"))
            .map_or_default(|text| super::jobs::mask_catalog(&text));
        let swf = std::fs::read(out_dir.join("library.swf")).unwrap_or_default();
        let mut payloads = flex_swc::library_script_payloads(&swf);
        payloads.sort();
        (code, out, err, catalog, payloads)
    };
    let unset = build(&dir.join("out-unset"), None);
    let serial = build(&dir.join("out-1"), Some("-jobs=1"));
    let parallel = build(&dir.join("out-8"), Some("-jobs=8"));
    let parallel32 = build(&dir.join("out-32"), Some("-jobs=32"));
    assert_eq!(unset.0, serial.0, "exit differs unset vs jobs=1");
    assert_eq!(serial.0, parallel.0, "exit differs jobs=1 vs jobs=8");
    assert_eq!(unset.1, serial.1, "stdout differs unset vs jobs=1");
    assert_eq!(serial.1, parallel.1, "stdout differs jobs=1 vs jobs=8");
    assert_eq!(unset.2, serial.2, "stderr differs unset vs jobs=1");
    assert_eq!(serial.2, parallel.2, "stderr differs jobs=1 vs jobs=8");
    assert_eq!(unset.3, serial.3, "catalog differs unset vs jobs=1");
    assert_eq!(serial.3, parallel.3, "catalog differs jobs=1 vs jobs=8");
    assert_eq!(unset.4, serial.4, "payloads differ unset vs jobs=1");
    assert_eq!(serial.4, parallel.4, "payloads differ jobs=1 vs jobs=8");
    assert_eq!(serial.4, parallel32.4, "payloads differ jobs=1 vs jobs=32");
    assert_eq!(serial.3, parallel32.3, "catalog differs jobs=1 vs jobs=32");
    assert_eq!(serial.0, parallel32.0, "exit differs jobs=1 vs jobs=32");
    assert_eq!(serial.1, parallel32.1, "stdout differs jobs=1 vs jobs=32");
    assert_eq!(serial.2, parallel32.2, "stderr differs jobs=1 vs jobs=32");
    let _ = std::fs::remove_dir_all(&dir);
}
