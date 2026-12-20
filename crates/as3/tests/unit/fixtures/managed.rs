//! Test fixtures moved from `flex_as3::managed` (`#[cfg(test)] pub mod fixtures`).
//!
//! Hand-built ASTs standing in for parsed AS3; public-API only.

use flex_as3::ast::*;

fn managed_meta() -> Metadata {
    Metadata::plain("Managed")
}

#[must_use]
pub fn employee() -> Program {
    Program {
        classes: vec![ClassDef {
            name: "Employee".into(),
            package: "com.example".into(),
            attrs: vec![],
            super_class: None,
            metadata: vec![managed_meta()],
            interfaces: vec![],
            imports: vec![],
            members: vec![
                Member::Var(VarDef {
                    name: "name".into(),
                    ty: "String".into(),
                    is_static: false,
                    vis: Visibility::Public,
                    is_const: false,
                    metadata: vec![],
                    initializer: None,
                    decl: String::new(),
                }),
                Member::Var(VarDef {
                    name: "uid".into(),
                    ty: "String".into(),
                    is_static: false,
                    vis: Visibility::Public,
                    is_const: false,
                    metadata: vec![],
                    initializer: None,
                    decl: String::new(),
                }),
                Member::Var(VarDef {
                    name: "manager".into(),
                    ty: "Employee".into(),
                    is_static: false,
                    vis: Visibility::Public,
                    is_const: false,
                    metadata: vec![Metadata {
                        id: "Managed".into(),
                        args: vec![("mode".into(), "association".into())],
                        positional: vec![],
                    }],
                    initializer: None,
                    decl: String::new(),
                }),
                Member::Var(VarDef {
                    name: "scratch".into(),
                    ty: "int".into(),
                    is_static: false,
                    vis: Visibility::Public,
                    is_const: false,
                    metadata: vec![Metadata {
                        id: "Managed".into(),
                        args: vec![("mode".into(), "manual".into())],
                        positional: vec![],
                    }],
                    initializer: None,
                    decl: String::new(),
                }),
            ],
            bindings: vec![],
        }],
    }
}

#[must_use]
pub fn bad_uid() -> Program {
    let mut p = employee();
    if let Member::Var(v) = &mut p.classes[0].members[1] {
        v.ty = "int".into();
    }
    p
}
