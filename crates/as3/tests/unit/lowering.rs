//! `ash_as3::lowering` real-tree lowering (public API only).

use ash_as3::ast::{Member, Program};
use ash_as3::lowering::{MiniCatalog, build_class_infos, lower_typed, skin_part_type_assignable};
use ash_asc_semantics::typed::ClassCatalog;

const SRC: &str = r#"package com.example {
  import flash.display.Sprite;
  [Bindable]
  public class Card extends Sprite {
[Bindable]
public var title:String = "hi";
private var secret:int;
[Embed(source="assets/icon.png")]
public var icon:Class;
public function Card() { super(); }
public function get label():String { return title; }
public function set label(value:String):void { title = value; }
public function run(count:int = 3):void { trace(count); }
  }
}"#;

fn lowered() -> Program {
    let program = ash_asc_parser::parser::parse(SRC).expect("fixture parses");
    lower_typed(&program, SRC)
}

#[test]
fn lowers_class_shape_and_member_names() {
    let mini = lowered();
    assert_eq!(mini.classes.len(), 1);
    let class = &mini.classes[0];
    assert_eq!(class.name, "Card");
    assert_eq!(class.package, "com.example");
    assert_eq!(class.super_class.as_deref(), Some("Sprite"));
    assert!(class.has_metadata("Bindable"));
    let names = class.member_names();
    assert!(names.iter().any(|m| m == "var title"), "{names:?}");
    assert!(names.iter().any(|m| m == "var secret"), "{names:?}");
    assert!(names.iter().any(|m| m == "var icon"), "{names:?}");
    assert!(names.iter().any(|m| m == "get label"), "{names:?}");
    assert!(names.iter().any(|m| m == "set label"), "{names:?}");
    assert!(names.iter().any(|m| m == "fn run"), "{names:?}");
    assert!(names.iter().any(|m| m == "fn ctor"), "{names:?}");
}

#[test]
fn lowers_member_types_modifiers_and_metadata() {
    let mini = lowered();
    let class = &mini.classes[0];
    // Types, modifiers, initializers, metadata.
    let title = class
        .members
        .iter()
        .find_map(|m| match m {
            Member::Var(v) if v.name == "title" => Some(v),
            _ => None,
        })
        .expect("title");
    assert_eq!(title.ty, "String");
    assert!(title.is_public() && !title.is_static);
    assert_eq!(title.initializer.as_deref(), Some("\"hi\""));
    assert!(title.metadata.iter().any(|m| m.id == "Bindable"));
    let secret = class
        .members
        .iter()
        .find_map(|m| match m {
            Member::Var(v) if v.name == "secret" => Some(v),
            _ => None,
        })
        .expect("secret");
    assert!(!secret.is_public());
    let icon = class
        .members
        .iter()
        .find_map(|m| match m {
            Member::Var(v) if v.name == "icon" => Some(v),
            _ => None,
        })
        .expect("icon");
    assert_eq!(
        icon.metadata
            .iter()
            .find(|m| m.id == "Embed")
            .and_then(|m| m.value("source")),
        Some("assets/icon.png")
    );
}

#[test]
fn class_infos_include_inherited_members() {
    let src = "package { public class A { public var x:int; } public class B extends A { public var y:int; } }";
    let program = ash_asc_parser::parser::parse(src).expect("parses");
    let mini = lower_typed(&program, src);
    let infos = build_class_infos(&mini);
    let b = infos.get("B").expect("B info");
    assert!(b.methods.contains(&"y".to_string()));
    assert!(b.methods.contains(&"x".to_string()), "{b:?}");
}

#[test]
fn mini_catalog_serves_views_and_assignability() {
    let mini = lowered();
    let catalog = MiniCatalog::new(&mini);
    let view = catalog.class_view("Card").expect("view");
    assert!(view.members.contains(&"title".to_string()));
    assert_eq!(view.base.as_deref(), Some("Sprite"));
    // Unknown sides are dynamic: never a false error.
    assert!(skin_part_type_assignable(
        "SomeOffPath",
        "flash.display.Sprite",
        &catalog
    ));
    assert!(skin_part_type_assignable("Card", "SomeOffPath", &catalog));
}

#[test]
fn skin_part_host_check_is_subclass_not_notype() {
    // Java `HostComponentExtension` tests skin parts with
    // `isSubclassOf` (`HostComponentExtension.java:337`), whose NOTYPE
    // arm is false (`As3Class.java:410-420`): a `*` host type never
    // satisfies the check, unlike plain assignability to NOTYPE.
    let program = lowered();
    let catalog = MiniCatalog::new(&program);
    assert!(!skin_part_type_assignable("Card", "*", &catalog));
    assert!(skin_part_type_assignable("Card", "Object", &catalog));
}
