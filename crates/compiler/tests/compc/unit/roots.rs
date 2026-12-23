//! Root resolution and reference error shapes.

use std::path::{Path, PathBuf};

use ash_compiler::compc::args::CompcInvocation;
use ash_compiler::compc::roots::{self, RootError};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("compc-roots-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

fn parse(raw: &[String]) -> CompcInvocation {
    CompcInvocation::parse(raw).expect("parse")
}

fn args_for(dir: &Path, include: &str) -> CompcInvocation {
    parse(&[
        format!("-source-path={}", dir.display()),
        include.to_string(),
    ])
}

#[test]
fn missing_class_reports_colon_qname() {
    let dir = scratch("missing");
    let parsed = args_for(&dir, "-include-classes=com.nope.Missing");
    let error = roots::resolve(&parsed).expect_err("missing");
    assert_eq!(
        error,
        RootError::MissingClass {
            qname: "com.nope:Missing".into()
        }
    );
    let mut out = String::new();
    let mut err = String::new();
    let _ = error.emit(&mut out, &mut err);
    assert_eq!(
        err,
        "Error: could not find source for class com.nope:Missing.\n"
    );
    assert!(out.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn class_resolves_through_source_path() {
    let dir = scratch("found");
    std::fs::create_dir_all(dir.join("com/acme")).expect("pkg dir");
    std::fs::write(
        dir.join("com/acme/Foo.as"),
        "package com.acme { public class Foo {} }",
    )
    .expect("source");
    let parsed = args_for(&dir, "-include-classes=com.acme.Foo");
    let resolved = roots::resolve(&parsed).expect("resolved");
    assert_eq!(resolved.sources.len(), 1);
    assert_eq!(resolved.sources[0].qname, "com.acme:Foo");
    assert_eq!(resolved.sources[0].source_name, "com/acme/Foo");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn namespace_manifest_components_and_missing_source() {
    let dir = scratch("ns");
    std::fs::write(
        dir.join("ns-manifest.xml"),
        r#"<componentPackage><component id="Missing" class="com.nope.Missing"/></componentPackage>"#,
    )
    .expect("manifest");
    let parsed = parse(&[
        format!("-source-path={}", dir.display()),
        format!(
            "-compiler.namespaces.namespace+=http://x.example.com/ns,{}",
            dir.join("ns-manifest.xml").display()
        ),
        "-include-namespaces+=http://x.example.com/ns".to_string(),
    ]);
    let error = roots::resolve(&parsed).expect_err("missing source");
    assert_eq!(
        error,
        RootError::MissingClassInNamespace {
            qname: "com.nope:Missing".into(),
            uri: "http://x.example.com/ns".into()
        }
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn empty_manifest_is_unknown_namespace() {
    let dir = scratch("empty-ns");
    std::fs::write(dir.join("ns-manifest.xml"), "<componentPackage/>").expect("manifest");
    let parsed = parse(&[
        format!("-source-path={}", dir.display()),
        format!(
            "-compiler.namespaces.namespace+=http://acme.example.com/ns,{}",
            dir.join("ns-manifest.xml").display()
        ),
        "-include-namespaces+=http://acme.example.com/ns".to_string(),
    ]);
    let error = roots::resolve(&parsed).expect_err("unknown");
    assert_eq!(
        error,
        RootError::UnknownNamespace {
            uri: "http://acme.example.com/ns".into()
        }
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn missing_icon_file_is_reported() {
    let dir = scratch("icon");
    std::fs::create_dir_all(dir.join("com/ico")).expect("pkg dir");
    std::fs::write(
        dir.join("com/ico/Iconed2.as"),
        "package com.ico {\n [IconFile(\"nope.png\")]\n public class Iconed2 {}\n}",
    )
    .expect("source");
    let parsed = args_for(&dir, "-include-classes=com.ico.Iconed2");
    let resolved = roots::resolve(&parsed).expect("resolved");
    let error = roots::check_icons(&resolved).expect_err("icon");
    assert_eq!(
        error,
        RootError::MissingIconFile {
            icon: "nope.png".into(),
            source_name: "com/ico/Iconed2".into()
        }
    );
    let _ = std::fs::remove_dir_all(&dir);
}
