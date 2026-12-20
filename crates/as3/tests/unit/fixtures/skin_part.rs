//! Test fixtures moved from `flex_as3::skin_part` (`#[cfg(test)] pub mod fixtures`).
//!
//! Hand-built ASTs standing in for parsed AS3; public-API only.

use flex_as3::ast::*;

#[must_use]
pub fn skinnable() -> Program {
    Program {
        classes: vec![ClassDef {
            name: "MyComponent".into(),
            package: "com.example".into(),
            attrs: vec![],
            super_class: None,
            metadata: vec![],
            interfaces: vec![],
            imports: vec![],
            members: vec![
                Member::Var(VarDef {
                    name: "labelDisplay".into(),
                    ty: "String".into(),
                    is_static: false,
                    vis: Visibility::Public,
                    is_const: false,
                    metadata: vec![Metadata {
                        id: "SkinPart".into(),
                        args: vec![("required".into(), "true".into())],
                        positional: vec![],
                    }],
                    initializer: None,
                    decl: String::new(),
                }),
                Member::Getter(GetterDef {
                    name: "iconDisplay".into(),
                    ty: "String".into(),
                    is_static: false,
                    vis: Visibility::Public,
                    metadata: vec![Metadata {
                        id: "SkinPart".into(),
                        args: vec![("required".into(), "false".into())],
                        positional: vec![],
                    }],
                    decl: String::new(),
                }),
            ],
            bindings: vec![],
        }],
    }
}

#[must_use]
pub fn plain() -> Program {
    Program {
        classes: vec![ClassDef {
            name: "Plain".into(),
            package: "com.example".into(),
            attrs: vec![],
            super_class: None,
            metadata: vec![],
            interfaces: vec![],
            imports: vec![],
            members: vec![],
            bindings: vec![],
        }],
    }
}
