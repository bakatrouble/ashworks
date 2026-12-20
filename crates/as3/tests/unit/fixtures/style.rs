//! Test fixtures moved from `flex_as3::style` (`#[cfg(test)] pub mod fixtures`).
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

fn style_meta(name: Option<&str>, ty: Option<&str>) -> Metadata {
    let mut args = vec![];
    if let Some(n) = name {
        args.push(("name".into(), n.into()));
    }
    if let Some(t) = ty {
        args.push(("type".into(), t.into()));
    }
    Metadata {
        id: "Style".into(),
        args,
        positional: vec![],
    }
}

#[must_use]
pub fn styled_button() -> Program {
    Program {
        classes: vec![class(
            "StyledButton",
            vec![style_meta(Some("color"), Some("uint"))],
            vec![],
        )],
    }
}

#[must_use]
pub fn member_style() -> Program {
    Program {
        classes: vec![class(
            "Bad",
            vec![],
            vec![Member::Var(VarDef {
                name: "x".into(),
                ty: "int".into(),
                is_static: false,
                vis: Visibility::Public,
                is_const: false,
                metadata: vec![style_meta(Some("color"), None)],
                initializer: None,
                decl: String::new(),
            })],
        )],
    }
}

#[must_use]
pub fn missing_name() -> Program {
    Program {
        classes: vec![class("Nameless", vec![style_meta(None, None)], vec![])],
    }
}

#[must_use]
pub fn conflicting() -> Program {
    Program {
        classes: vec![
            class("A", vec![style_meta(Some("color"), None)], vec![]),
            class("B", vec![style_meta(Some("color"), None)], vec![]),
        ],
    }
}
