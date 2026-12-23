//! `SwcAPI.setupNamespaceComponents` / `setupClasses` equivalents
//! (`SwcAPI.java:83-208`) through the compc root resolver: manifest
//! components resolve their classes through the source path, the
//! same class reached via `-include-classes` and a namespace is one
//! root source, slash-form class names resolve, and an unregistered
//! namespace is the configuration-level unknown-namespace error
//! (`ConfigurationException.UnknownNamespace`).

use std::path::{Path, PathBuf};

use ash_compiler::compc::args::CompcInvocation;
use ash_compiler::compc::help::{HELP_SUFFIX, START_MESSAGE};
use ash_compiler::compc::roots::{self, RootError};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("compc-nsroots-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

fn parse(raw: &[String]) -> CompcInvocation {
    CompcInvocation::parse(raw).expect("parse")
}

fn write_class(dir: &Path, dotted: &str) {
    let rel = format!("{}.as", dotted.replace('.', "/"));
    let path = dir.join(&rel);
    std::fs::create_dir_all(path.parent().expect("pkg dir")).expect("pkg dir");
    let (pkg, leaf) = dotted.rsplit_once('.').expect("dotted name");
    std::fs::write(
        &path,
        format!("package {pkg} {{ public class {leaf} {{}} }}"),
    )
    .expect("source");
}

/// A manifest component whose class exists on the source path
/// becomes one catalog component (`className` in colon form, the
/// manifest `id`, the namespace URI) plus its root source —
/// `SwcAPI.setupNamespaceComponents` (`SwcAPI.java:83-153`). The
/// same class reached via `-include-classes` and via the namespace
/// is still one root source (Java keys the classes map by source
/// name, `SwcAPI.java:140`).
#[test]
fn namespace_manifest_success_yields_component_and_source() {
    let dir = scratch("ns-ok");
    write_class(&dir, "p.q.Def");
    std::fs::write(
        dir.join("ns-manifest.xml"),
        r#"<componentPackage><component id="MyComp" class="p.q.Def"/></componentPackage>"#,
    )
    .expect("manifest");
    let parsed = parse(&[
        format!("-source-path={}", dir.display()),
        format!(
            "-compiler.namespaces.namespace+=uri:test,{}",
            dir.join("ns-manifest.xml").display()
        ),
        "-include-namespaces+=uri:test".to_string(),
        "-include-classes=p.q.Def".to_string(),
    ]);
    let resolved = roots::resolve(&parsed).expect("resolved");
    assert_eq!(
        resolved.sources.len(),
        1,
        "Def deduped across classes+namespace"
    );
    assert_eq!(resolved.sources[0].path, dir.join("p/q/Def.as"));
    assert_eq!(
        resolved
            .components
            .iter()
            .map(|c| (c.class_name.clone(), c.id.clone(), c.uri.clone()))
            .collect::<Vec<_>>(),
        vec![(
            "p.q:Def".to_string(),
            "MyComp".to_string(),
            "uri:test".to_string()
        )]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Differential: a multi-component manifest yields every
/// component. The hand-rolled scan this replaced advanced its
/// cursor to the truncated first tag's end, so only the first
/// `<component>` was ever read.
#[test]
fn namespace_manifest_multiple_components_all_resolve() {
    let dir = scratch("ns-multi");
    write_class(&dir, "p.q.Def");
    write_class(&dir, "p.q.Other");
    std::fs::write(
        dir.join("ns-manifest.xml"),
        "<componentPackage>\
         <component id=\"MyComp\" class=\"p.q.Def\"/>\
         <component class=\"p.q.Other\" id=\"Other\"/>\
         </componentPackage>",
    )
    .expect("manifest");
    let parsed = parse(&[
        format!("-source-path={}", dir.display()),
        format!(
            "-compiler.namespaces.namespace+=uri:test,{}",
            dir.join("ns-manifest.xml").display()
        ),
        "-include-namespaces+=uri:test".to_string(),
    ]);
    let resolved = roots::resolve(&parsed).expect("resolved");
    assert_eq!(resolved.sources.len(), 2);
    assert_eq!(
        resolved
            .components
            .iter()
            .map(|c| (c.class_name.clone(), c.id.clone()))
            .collect::<Vec<_>>(),
        vec![
            ("p.q:Def".to_string(), "MyComp".to_string()),
            ("p.q:Other".to_string(), "Other".to_string()),
        ]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Java `setupClasses` accepts slash-form class names
/// (`SwcAPI.java:171`: `replace('/', '.')`) and resolves them
/// through the source path; the port resolves the same file with
/// the slash-relative source name.
#[test]
fn slash_form_include_class_resolves() {
    let dir = scratch("slash");
    write_class(&dir, "p.q.Def");
    let parsed = parse(&[
        format!("-source-path={}", dir.display()),
        "-include-classes=p/q/Def".to_string(),
    ]);
    let resolved = roots::resolve(&parsed).expect("slash form resolves");
    assert_eq!(resolved.sources.len(), 1);
    assert_eq!(resolved.sources[0].source_name, "p/q/Def");
    assert!(resolved.sources[0].path.ends_with("p/q/Def.as"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// An include-namespace with no manifest mapping is the
/// configuration-level `UnknownNamespace` error
/// (`SwcAPI.java:96-100`): the start message goes to stdout and the
/// error line plus help suffix to stderr (`roots.rs` emit shape,
/// mirroring `ConfigurationException.UnknownNamespace`:
/// `unknown namespace '${namespace}'`).
#[test]
fn unknown_namespace_emit_shape() {
    let dir = scratch("ns-unknown");
    let parsed = parse(&[
        format!("-source-path={}", dir.display()),
        "-include-namespaces+=uri:unknown".to_string(),
    ]);
    let error = roots::resolve(&parsed).expect_err("unknown namespace");
    assert_eq!(
        error,
        RootError::UnknownNamespace {
            uri: "uri:unknown".into()
        }
    );
    let mut out = String::new();
    let mut err = String::new();
    let code = error.emit(&mut out, &mut err);
    assert_eq!(code, std::process::ExitCode::from(1));
    assert_eq!(out, START_MESSAGE);
    assert_eq!(
        err,
        format!("Error: unknown namespace 'uri:unknown'\n{HELP_SUFFIX}")
    );
    let _ = std::fs::remove_dir_all(&dir);
}
