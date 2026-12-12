//! Test fixtures moved from `flex_as3::embed` (`#[cfg(test)] pub mod fixtures`).
//!
//! Hand-built ASTs standing in for parsed AS3; public-API only.

use flex_as3::ast::*;

fn embed_meta(source: &str) -> Metadata {
    Metadata {
        id: "Embed".into(),
        args: vec![("source".into(), source.into())],
        positional: vec![],
    }
}

#[must_use]
pub fn icon_class() -> Program {
    Program {
        classes: vec![ClassDef {
            name: "App".into(),
            package: "com.example".into(),
            attrs: vec![],
            super_class: None,
            metadata: vec![],
            interfaces: vec![],
            imports: vec![],
            members: vec![Member::Var(VarDef {
                name: "icon".into(),
                ty: "Class".into(),
                is_static: false,
                vis: Visibility::Public,
                is_const: false,
                metadata: vec![embed_meta("assets/icon.png")],
                initializer: None,
                decl: String::new(),
            })],
            bindings: vec![],
        }],
    }
}

#[must_use]
pub fn string_embed_with_symbol() -> Program {
    Program {
        classes: vec![ClassDef {
            name: "Lib".into(),
            package: String::new(),
            attrs: vec![],
            super_class: None,
            metadata: vec![],
            interfaces: vec![],
            imports: vec![],
            members: vec![Member::Var(VarDef {
                name: "theme".into(),
                ty: "String".into(),
                is_static: false,
                vis: Visibility::Public,
                is_const: false,
                metadata: vec![embed_meta("assets/lib.swf#Theme")],
                initializer: None,
                decl: String::new(),
            })],
            bindings: vec![],
        }],
    }
}

#[must_use]
pub fn bad_type_embed() -> Program {
    let mut p = icon_class();
    if let Member::Var(v) = &mut p.classes[0].members[0] {
        v.ty = "int".into();
    }
    p
}
