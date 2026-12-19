//! `flex_as3::rewrite` mini-to-real tree mirroring (public API only).

use asc_frontend::ast as A;
use flex_as3::ast::{Member, Program};
use flex_as3::lowering::{build_class_infos, lower_typed};
use flex_as3::rewrite::apply;

fn pipe(source: &str) -> (A::Program, Program) {
    let mut asc = asc_frontend::parser::parse(source).expect("fixture parses");
    let mut mini = lower_typed(&asc, source);
    let types = build_class_infos(&mini);
    let (state, diags) = flex_as3::run_all_phases(&mut mini, &types);
    let errors: Vec<_> = diags
        .iter()
        .filter(|d| d.level == flex_as3::passes::Level::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let plans = flex_as3::plans_of(&state);
    apply(&mut asc, &mini, &plans).expect("rewrite applies");
    (asc, mini)
}

fn class_named<'a>(program: &'a A::Program, name: &str) -> &'a A::ClassDef {
    program
        .packages
        .iter()
        .flat_map(|p| p.items.iter())
        .find_map(|i| match i {
            A::PackageItem::Stmt(s) => match &s.kind {
                A::StmtKind::Class(c) if c.name == name => Some(c),
                _ => None,
            },
            A::PackageItem::Import(_) => None,
        })
        .unwrap_or_else(|| panic!("class {name} present"))
}

fn member_names(class: &A::ClassDef) -> Vec<String> {
    class
        .members
        .iter()
        .filter_map(|m| match &m.kind {
            A::StmtKind::Var(v) => Some(format!(
                "var {}",
                v.bindings
                    .iter()
                    .map(|b| b.name.clone())
                    .collect::<Vec<_>>()
                    .join(",")
            )),
            A::StmtKind::Function(f) => Some(format!(
                "fn {}{}{}",
                if f.is_getter {
                    "get "
                } else if f.is_setter {
                    "set "
                } else {
                    ""
                },
                f.name.clone().unwrap_or_default(),
                if f.body.is_some() { "{body}" } else { "" }
            )),
            _ => None,
        })
        .collect()
}

#[test]
fn bindable_rewrites_real_tree() {
    let (asc, _mini) = pipe(
        "package { public class Card { [Bindable] public var title:String; public function Card() { super(); } public function run():void { title = \"x\"; } } }",
    );
    let card = class_named(&asc, "Card");
    let names = member_names(card);
    // Backing renamed private, getter/setter with real bodies added,
    // dispatcher infrastructure present, user method untouched.
    assert!(
        names.iter().any(|m| m == "var _2556802313title"),
        "{names:?}"
    );
    assert!(names.iter().any(|m| m == "fn get title{body}"), "{names:?}");
    assert!(names.iter().any(|m| m == "fn set title{body}"), "{names:?}");
    assert!(
        names.iter().any(|m| m == "var _bindingEventDispatcher"),
        "{names:?}"
    );
    assert!(names.iter().any(|m| m == "fn run{body}"), "{names:?}");
    // The untouched method kept its original body.
    let run = card
        .members
        .iter()
        .find_map(|m| match &m.kind {
            A::StmtKind::Function(f) if f.name.as_deref() == Some("run") => Some(f),
            _ => None,
        })
        .expect("run");
    assert_eq!(run.body.as_ref().map(std::vec::Vec::len), Some(1));
}

#[test]
fn embed_rewrites_initializer_and_merges_asset() {
    let (asc, _mini) = pipe(
        "package com.example { public class App { [Embed(source=\"assets/icon.png\")] public var icon:Class; } }",
    );
    let app = class_named(&asc, "App");
    let icon = app
        .members
        .iter()
        .find_map(|m| match &m.kind {
            A::StmtKind::Var(v) => v.bindings.iter().find(|b| b.name == "icon"),
            _ => None,
        })
        .expect("icon binding");
    assert!(icon.init.is_some(), "initializer rewritten");
    // Synthetic asset class merged with a real ctor body.
    let asset = class_named(&asc, "App_icon");
    let names = member_names(asset);
    assert!(names.iter().any(|m| m == "fn App_icon{body}"), "{names:?}");
}

#[test]
fn skin_part_materializes_accessor() {
    let (asc, _mini) = pipe(
        "package { public class Skin { [SkinPart(required=\"true\")] public var labelDisplay:String; } }",
    );
    let skin = class_named(&asc, "Skin");
    let names = member_names(skin);
    assert!(names.iter().any(|m| m == "var _skinParts"), "{names:?}");
    assert!(
        names.iter().any(|m| m == "fn get skinParts{body}"),
        "{names:?}"
    );
}

#[test]
fn host_component_injects_var() {
    let (asc, _mini) = pipe(
        "package com.example { [HostComponent(\"com.example.MyComp\")] public class MySkin { } public class MyComp { } }",
    );
    let skin = class_named(&asc, "MySkin");
    let names = member_names(skin);
    // Injected then Bindable-wrapped: backing + get/set + dispatcher.
    assert!(
        names.iter().any(|m| m == "var _3092168394hostComponent"),
        "{names:?}"
    );
    assert!(
        names.iter().any(|m| m == "fn get hostComponent{body}"),
        "{names:?}"
    );
    assert!(
        names.iter().any(|m| m == "fn set hostComponent{body}"),
        "{names:?}"
    );
}

#[test]
fn managed_wraps_with_bookkeeping() {
    let (asc, _mini) = pipe(
        "package { [Managed] public class Emp { public var name:String; public var uid:String; } }",
    );
    let emp = class_named(&asc, "Emp");
    let names = member_names(emp);
    assert!(
        names.iter().any(|m| m == "var _2369371622name"),
        "{names:?}"
    );
    assert!(names.iter().any(|m| m == "fn set name{body}"), "{names:?}");
    // IManaged section: renamed uid backing + generated pair,
    // internal vars, _eventDispatcher delegation.
    assert!(names.iter().any(|m| m == "var _1556604621uid"), "{names:?}");
    assert!(names.iter().any(|m| m == "fn get uid{body}"), "{names:?}");
    assert!(names.iter().any(|m| m == "var referencedIds"), "{names:?}");
    assert!(names.iter().any(|m| m == "var destination"), "{names:?}");
    assert!(
        names.iter().any(|m| m == "var _eventDispatcher"),
        "{names:?}"
    );
    assert!(
        emp.interfaces
            .iter()
            .any(|i| i.qualified() == "mx.data.IManaged"),
        "{emp:?}"
    );
    assert!(
        !emp.interfaces
            .iter()
            .any(|i| i.qualified() == "flash.events.IEventDispatcher"),
        "{emp:?}"
    );
}

#[test]
fn databinding_merges_setup_class() {
    // Bindings reach the mini program through fixtures here (the
    // driver fills them from real binding sites); exercise the
    // merge arm directly.
    let mut asc = asc_frontend::parser::parse("package { public class Doc { } }").unwrap();
    let mut mini = lower_typed(&asc, "package { public class Doc { } }");
    mini.classes[0].bindings.push(flex_as3::ast::BindingExpr {
        id: 0,
        source: "user.name".into(),
    });
    let types = build_class_infos(&mini);
    let (state, _diags) = flex_as3::run_all_phases(&mut mini, &types);
    assert!(
        mini.classes
            .iter()
            .any(|c| c.name == "Doc_watcherSetupUtil")
    );
    let setup = mini
        .classes
        .iter()
        .find(|c| c.name == "Doc_watcherSetupUtil")
        .unwrap();
    let decl = setup
        .members
        .iter()
        .find_map(|m| match m {
            Member::Method(d) => Some(d.decl.clone()),
            _ => None,
        })
        .expect("setup decl");
    assert!(decl.contains("watcher0"), "{decl}");
    let plans = flex_as3::plans_of(&state);
    apply(&mut asc, &mini, &plans).expect("rewrite applies");
    let names = member_names(class_named(&asc, "Doc_watcherSetupUtil"));
    assert!(names.iter().any(|m| m == "fn setup{body}"), "{names:?}");
}

#[test]
fn signature_and_style_leave_tree_untouched() {
    let (asc, mini) = pipe(
        "package { [Style(name=\"color\", type=\"uint\")] public class Btn { public var x:int; } }",
    );
    let btn = class_named(&asc, "Btn");
    // No generated members: style registers, never rewrites.
    assert_eq!(member_names(btn), vec!["var x".to_string()]);
    let _ = mini;
}
