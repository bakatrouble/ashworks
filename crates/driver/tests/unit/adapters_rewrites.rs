//! Metadata-extension rewrites through the whole driver (public API only).
//!
//! Each `[Bindable]` / `[Embed]` / `[SkinPart]` / `[Managed]` /
//! `[HostComponent]` / `[Style]` case compiles a plain and an annotated
//! class and diffs the ABC section counts.

use ash_as3::adapters::{AscAdapter, CssAdapter, MxmlAdapter};
use ash_driver::{Driver, NullBenchmark, SwcAdapter};
use ash_resolve::{CompileConfig, NoPreLink, Source, SubCompiler, SymbolTable, mime};

/// The four real adapters in `WebTierAPI` dispatch order.
fn real_compilers() -> (AscAdapter, MxmlAdapter, CssAdapter, SwcAdapter) {
    (
        AscAdapter::new(),
        MxmlAdapter::new(),
        CssAdapter::new(),
        SwcAdapter::new(),
    )
}

/// Compile one inline AS3 source through the ASC adapter and return
/// the ABC section counts.
fn abc_counts_of(source: &str) -> ash_abc_core::SectionCounts {
    let (asc, mxml, css, swc) = real_compilers();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler, &mxml, &swc, &css],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![Source::inline("com/example/T.as", mime::AS, source)];
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    let bytes = link.units[0].generated.bytes().expect("ABC bytes");
    ash_abc_core::UnifiedAbc::round_trip(bytes)
        .expect("ABC round-trips")
        .counts()
}

/// Bindable fires through the whole driver: the patched tree carries
/// the backing var, getter/setter and dispatcher methods into ABC.
#[test]
fn bindable_rewrites_flow_into_abc() {
    let plain = "package com.example { public class T { public var title:String; public function T() { super(); } public function run():void { title = \"x\"; } } }";
    let bindable = "package com.example { public class T { [Bindable] public var title:String; public function T() { super(); } public function run():void { title = \"x\"; } } }";
    let before = abc_counts_of(plain);
    let after = abc_counts_of(bindable);
    assert_eq!(after.classes, before.classes, "no class added");
    // get + set + 5 dispatcher methods, each with a body.
    assert_eq!(after.methods, before.methods + 7, "{before:?} -> {after:?}");
    assert_eq!(after.bodies, before.bodies + 7, "{before:?} -> {after:?}");
}

/// Embed fires through the whole driver: the initializer is set on the
/// host class, but the synthetic asset class is NOT merged into the host
/// ABC image — Java compiles it as its own unit (the prelink loop over
/// `unit.embed_classes`), so the host counts stay put.
#[test]
fn embed_rewrites_flow_into_abc() {
    let plain = "package com.example { public class T { public var icon:Class; public function T() { super(); } } }";
    let embedded = "package com.example { public class T { [Embed(source=\"assets/icon.png\")] public var icon:Class; public function T() { super(); } } }";
    let before = abc_counts_of(plain);
    let after = abc_counts_of(embedded);
    // No synthetic class joins the host image; the initializer rewrites
    // the existing ctor body without adding methods or bodies.
    assert_eq!(after.classes, before.classes, "{before:?} -> {after:?}");
    assert_eq!(after.methods, before.methods, "{before:?} -> {after:?}");
    assert_eq!(after.bodies, before.bodies, "{before:?} -> {after:?}");
}

/// SkinPart fires through the whole driver: `_skinParts` plus the
/// `skinParts` getter join the ABC image.
#[test]
fn skin_part_rewrites_flow_into_abc() {
    let plain = "package { public class S { public var labelDisplay:String; } }";
    let skinned = "package { public class S { [SkinPart(required=\"true\")] public var labelDisplay:String; } }";
    let before = abc_counts_of(plain);
    let after = abc_counts_of(skinned);
    // Only the getter adds a method/body (the var is a trait).
    assert_eq!(after.methods, before.methods + 1, "{before:?} -> {after:?}");
    assert_eq!(after.bodies, before.bodies + 1, "{before:?} -> {after:?}");
}

/// Managed fires through the whole driver like Bindable.
#[test]
fn managed_rewrites_flow_into_abc() {
    // Note: `[Managed]` without member tags still wraps public vars.
    let before = abc_counts_of("package { public class E { public var name:String; } }");
    let after = abc_counts_of("package { [Managed] public class E { public var name:String; } }");
    assert!(after.methods > before.methods, "{before:?} -> {after:?}");
    assert!(after.bodies > before.bodies, "{before:?} -> {after:?}");
}

/// HostComponent fires through the whole driver: the injected var is
/// a trait, so method/body counts only grow via the Bindable wrap it
/// triggers (hostComponent is `[Bindable]`-marked on injection).
#[test]
fn host_component_rewrites_flow_into_abc() {
    let plain = "package com.example { public class MySkin { } public class MyComp { } }";
    let hosted = "package com.example { [HostComponent(\"com.example.MyComp\")] public class MySkin { } public class MyComp { } }";
    let before = abc_counts_of(plain);
    let after = abc_counts_of(hosted);
    assert_eq!(after.classes, before.classes, "{before:?} -> {after:?}");
    // Injected hostComponent is [Bindable]: backing + get/set + 5 dispatchers.
    assert_eq!(after.methods, before.methods + 7, "{before:?} -> {after:?}");
}

/// A `[HostComponent]` skin whose script reads `hostComponent`
/// compiles through the ASC analyze path: parse2 injects the var
/// before flow analysis (`HostComponentExtension.java`), so the
/// resolver scope declares it (`asc_lower::host_scope_program`).
#[test]
fn host_component_script_loads_resolve() {
    let hosted = "package com.example { [HostComponent(\"com.example.MyComp\")] public class MySkin { public function go():String { return hostComponent.label; } } public class MyComp { public var label:String; } }";
    let counts = abc_counts_of(hosted);
    assert!(counts.methods > 0, "{counts:?}");
}

/// Signature/Style register but never rewrite: identical structure
/// apart from the metadata entry the annotation itself contributes
/// (`[Style]` rides the class trait in the unit).
#[test]
fn signature_and_style_leave_abc_structure_untouched() {
    let plain = "package { public class B { public var x:int; } }";
    let styled =
        "package { [Style(name=\"color\", type=\"uint\")] public class B { public var x:int; } }";
    let shape = |c: &ash_abc_core::SectionCounts| (c.methods, c.classes, c.scripts, c.bodies);
    assert_eq!(shape(&abc_counts_of(plain)), shape(&abc_counts_of(styled)));
    assert_eq!(abc_counts_of(styled).metadata, 1);
}
