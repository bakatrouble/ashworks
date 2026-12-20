//! Test fixtures moved from `flex_as3::host_component` (`#[cfg(test)] pub mod fixtures`).
//!
//! Hand-built ASTs standing in for parsed AS3; public-API only.

use flex_as3::ast::*;

fn class(name: &str, meta: Vec<Metadata>, members: Vec<Member>) -> ClassDef {
    ClassDef {
        name: name.into(),
        package: "com.example".into(),
        attrs: vec![],
        super_class: None,
        metadata: meta,
        interfaces: vec![],
        imports: vec![],
        members,
        bindings: vec![],
    }
}

fn skin_part_meta(required: bool) -> Metadata {
    Metadata {
        id: "SkinPart".into(),
        args: vec![("required".into(), required.to_string())],
        positional: vec![],
    }
}

/// Skin class with `[HostComponent("...")]`, plus the host class it
/// names (one required + one optional skin part, two skin states).
#[must_use]
pub fn skin_and_host() -> Program {
    Program {
        classes: vec![
            class(
                "MySkin",
                vec![
                    Metadata {
                        id: "HostComponent".into(),
                        args: vec![],
                        positional: vec!["com.example.MyComponent".into()],
                    },
                    Metadata {
                        id: "States".into(),
                        args: vec![],
                        positional: vec!["up".into(), "down".into()],
                    },
                ],
                vec![Member::Var(VarDef {
                    name: "labelDisplay".into(),
                    ty: "String".into(),
                    is_static: false,
                    vis: Visibility::Public,
                    is_const: false,
                    metadata: vec![],
                    initializer: None,
                    decl: String::new(),
                })],
            ),
            class(
                "MyComponent",
                vec![Metadata {
                    id: "SkinState".into(),
                    args: vec![],
                    positional: vec!["up".into(), "down".into()],
                }],
                vec![
                    Member::Var(VarDef {
                        name: "labelDisplay".into(),
                        ty: "String".into(),
                        is_static: false,
                        vis: Visibility::Public,
                        is_const: false,
                        metadata: vec![skin_part_meta(true)],
                        initializer: None,
                        decl: String::new(),
                    }),
                    Member::Var(VarDef {
                        name: "iconDisplay".into(),
                        ty: "String".into(),
                        is_static: false,
                        vis: Visibility::Public,
                        is_const: false,
                        metadata: vec![skin_part_meta(false)],
                        initializer: None,
                        decl: String::new(),
                    }),
                ],
            ),
        ],
    }
}

/// Skin missing the required `labelDisplay` part.
#[must_use]
pub fn skin_missing_part() -> Program {
    let mut p = skin_and_host();
    p.classes[0].members.clear();
    p
}

/// Skin whose class already declares `hostComponent`.
#[must_use]
pub fn skin_declares_host() -> Program {
    let mut p = skin_and_host();
    p.classes[0].members.push(Member::Var(VarDef {
        name: "hostComponent".into(),
        ty: "com.example.MyComponent".into(),
        is_static: false,
        vis: Visibility::Public,
        is_const: false,
        metadata: vec![],
        initializer: None,
        decl: String::new(),
    }));
    p
}
