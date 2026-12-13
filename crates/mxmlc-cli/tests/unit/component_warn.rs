//! `CompiledAsAComponent` decision on resolved class facts.
//!
//! Mirrors `PreLink.checkForModuleOrApplication` (PreLink.java:281-305):
//! `mx.modules:IModule` / `mx.core:Application` / `spark.components:Application`
//! on the class or anywhere up its base chain (ClassInfo.java:217-239).
//! Synthetic QNames only; no source text or corpus fixtures.

use std::collections::HashMap;

use mxmlc_cli::cli::component_warn::{ResolvedClass, is_module_or_application};

fn facts(name: &str, bases: &[&str], interfaces: &[&str]) -> ResolvedClass {
    ResolvedClass {
        name: name.to_string(),
        bases: bases.iter().map(|s| (*s).to_string()).collect(),
        interfaces: interfaces.iter().map(|s| (*s).to_string()).collect(),
    }
}

fn classes(entries: Vec<ResolvedClass>) -> HashMap<String, ResolvedClass> {
    entries.into_iter().map(|c| (c.name.clone(), c)).collect()
}

fn warns(class: &ResolvedClass, classes: &HashMap<String, ResolvedClass>) -> bool {
    is_module_or_application(class, classes)
}

#[test]
fn spark_application_base_warns() {
    let classes = classes(vec![facts(
        "demo:SubApp",
        &["spark.components:Application"],
        &[],
    )]);
    assert!(warns(&classes["demo:SubApp"], &classes));
}

#[test]
fn mx_application_base_warns() {
    let classes = classes(vec![facts("demo:SubApp", &["mx.core:Application"], &[])]);
    assert!(warns(&classes["demo:SubApp"], &classes));
}

#[test]
fn mx_imodule_warns() {
    let classes = classes(vec![facts("demo:SubMod", &[], &["mx.modules:IModule"])]);
    assert!(warns(&classes["demo:SubMod"], &classes));
}

#[test]
fn same_package_imodule_warns() {
    // NameFormatter.toColon form of a same-package `IModule` binding.
    let classes = classes(vec![facts(
        "mx.modules:SubMod",
        &[],
        &["mx.modules:IModule"],
    )]);
    assert!(warns(&classes["mx.modules:SubMod"], &classes));
}

#[test]
fn unrelated_imodule_does_not_warn() {
    // The old text test matched any bare `IModule`, whatever its package.
    let classes = classes(vec![facts("demo:Plain", &[], &["com.acme:IModule"])]);
    assert!(!warns(&classes["demo:Plain"], &classes));
}

#[test]
fn unrelated_application_does_not_warn() {
    // The old text test matched any `Application` when spark/mx text appeared
    // elsewhere in the file; a resolved third-party base must not warn.
    let classes = classes(vec![facts("demo:Plain", &["com.acme:Application"], &[])]);
    assert!(!warns(&classes["demo:Plain"], &classes));
}

#[test]
fn transitive_application_base_warns() {
    // `ClassInfo.extendsClass` follows baseClassInfo recursively.
    let classes = classes(vec![
        facts("demo:SubApp", &["demo:Mid"], &[]),
        facts("demo:Mid", &["spark.components:Application"], &[]),
    ]);
    assert!(warns(&classes["demo:SubApp"], &classes));
}

#[test]
fn transitive_imodule_base_warns() {
    // `ClassInfo.implementsInterface` follows baseClassInfo recursively.
    let classes = classes(vec![
        facts("demo:SubMod", &["demo:Mid"], &[]),
        facts("demo:Mid", &[], &["mx.modules:IModule"]),
    ]);
    assert!(warns(&classes["demo:SubMod"], &classes));
}

#[test]
fn plain_class_does_not_warn() {
    let classes = classes(vec![facts("demo:Plain", &[], &[])]);
    assert!(!warns(&classes["demo:Plain"], &classes));
}

#[test]
fn unknown_base_does_not_warn() {
    // A base outside the parsed source set ends the chain, like a `null`
    // baseClassInfo in the reference.
    let classes = classes(vec![facts("demo:Plain", &["flash.display:Sprite"], &[])]);
    assert!(!warns(&classes["demo:Plain"], &classes));
}
