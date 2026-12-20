//! Metadata type-name dependencies (`SyntaxTreeEvaluator`
//! `processEventMetaData` / `processArrayElementTypeMetaData` /
//! `processInstanceTypeMetaData` and `StyleEvaluator.processStyle`:
//! the named type enters `unit.expressions`).

use flex_as3::adapters::{AscAdapter, CssAdapter, MxmlAdapter};
use flex_driver::{Driver, LinkInput, NullBenchmark, SwcAdapter};
use flex_prelink::prelink::DependencyPreLink;
use flex_resolve::{CompileConfig, Source, SourcePath, SubCompiler, SymbolTable, mime};

fn scratch_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("flex_core_{}_{}", std::process::id(), name));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

/// Compile every `(file, text)` root in one scratch directory.
fn compile_roots(dir_name: &str, files: &[(&str, &str, &str)]) -> LinkInput {
    let dir = scratch_dir(dir_name);
    let mut roots = Vec::new();
    for (name, text, kind) in files {
        let path = dir.join(name);
        std::fs::write(&path, text).expect("write fixture");
        let mime = if *kind == "mxml" {
            mime::MXML
        } else {
            mime::AS
        };
        roots.push(Source::file(&path, mime));
    }
    let source_path = SourcePath::from_directories(vec![dir.to_string_lossy().into_owned()], false);
    let (asc, css, swc) = (AscAdapter::new(), CssAdapter::new(), SwcAdapter::new());
    let mxml = MxmlAdapter::with_source_path(source_path.clone());
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler, &mxml, &swc, &css],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = DependencyPreLink::new(source_path);
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    std::fs::remove_dir_all(&dir).ok();
    link
}

fn deps_of(link: &LinkInput, source_name: &str) -> Vec<String> {
    let unit = link
        .units
        .iter()
        .find(|u| u.source_name.ends_with(source_name))
        .expect("unit present");
    unit.deps.names().map(|q| q.to_string()).collect()
}

const EV: &str = "package {\n\
[Event(name=\"ready\", type=\"flash.events.Event\")]\n\
public class Ev { public function Ev() {} }\n}\n";
const EV2: &str = "package {\n\
[Event(name=\"custom\", type=\"mx.events.FlexEvent\")]\n\
public class Ev2 { public function Ev2() {} }\n}\n";
const EV3: &str = "package {\n\
[Event(name=\"plain\")]\n\
public class Ev3 { public function Ev3() {} }\n}\n";
const AT: &str = "package {\n\
public class AT {\n\
[ArrayElementType(\"mx.events.FlexEvent\")]\n\
public var items:Array;\n\
public function AT() {}\n}\n}\n";
const IT: &str = "package {\n\
public class IT {\n\
[InstanceType(\"mx.events.FlexEvent\")]\n\
public var thing:Object;\n\
public function IT() {}\n}\n}\n";

#[test]
fn event_and_typed_metadata_register_type_deps() {
    let link = compile_roots(
        "metadata_deps_as",
        &[
            ("Ev.as", EV, "as"),
            ("Ev2.as", EV2, "as"),
            ("Ev3.as", EV3, "as"),
            ("AT.as", AT, "as"),
            ("IT.as", IT, "as"),
        ],
    );
    assert!(
        deps_of(&link, "Ev.as")
            .iter()
            .any(|d| d == "flash.events.Event"),
        "Ev deps: {:?}",
        deps_of(&link, "Ev.as")
    );
    assert!(
        deps_of(&link, "Ev2.as")
            .iter()
            .any(|d| d == "mx.events.FlexEvent"),
        "Ev2 deps: {:?}",
        deps_of(&link, "Ev2.as")
    );
    assert!(
        !deps_of(&link, "Ev3.as")
            .iter()
            .any(|d| d == "flash.events.Event"),
        "Ev3 (no type item) deps: {:?}",
        deps_of(&link, "Ev3.as")
    );
    assert!(
        deps_of(&link, "AT.as")
            .iter()
            .any(|d| d == "mx.events.FlexEvent"),
        "AT deps: {:?}",
        deps_of(&link, "AT.as")
    );
    assert!(
        deps_of(&link, "IT.as")
            .iter()
            .any(|d| d == "mx.events.FlexEvent"),
        "IT deps: {:?}",
        deps_of(&link, "IT.as")
    );
}

const META_MXML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark" xmlns:mx="library://ns.adobe.com/flex/mx">
<fx:Metadata>
[Event(name="ready", type="flash.events.Event")]
</fx:Metadata>
</s:Application>"#;

const STYLED: &str = "package {\n\
[Style(name=\"s1\", type=\"String\", inherit=\"no\")]\n\
[Style(name=\"s2\", type=\"Number\", inherit=\"no\")]\n\
[Style(name=\"s3\", type=\"uint\", inherit=\"yes\")]\n\
public class Styled { public function Styled() {} }\n}\n";

#[test]
fn style_metadata_registers_primitive_type_deps() {
    // `StyleEvaluator.processStyle` adds each `[Style(type=…)]`
    // value to `unit.expressions` (`StyleEvaluator.java:75-78`);
    // primitive names resolve through the `TypeTable` primitives
    // (`TypeTable.java:87-103`) with no catalog definition.
    let link = compile_roots("metadata_deps_style", &[("Styled.as", STYLED, "as")]);
    for ty in ["String", "Number", "uint"] {
        assert!(
            deps_of(&link, "Styled.as").iter().any(|d| d == ty),
            "Styled deps must include {ty}: {:?}",
            deps_of(&link, "Styled.as")
        );
    }
}

#[test]
fn mxml_metadata_event_registers_type_dep() {
    let link = compile_roots("metadata_deps_mxml", &[("MetaApp.mxml", META_MXML, "mxml")]);
    assert!(
        deps_of(&link, "MetaApp.mxml")
            .iter()
            .any(|d| d == "flash.events.Event"),
        "MetaApp deps: {:?}",
        deps_of(&link, "MetaApp.mxml")
    );
}
