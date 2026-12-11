//! Test fixtures moved from `flex_as3::binding` (`#[cfg(test)] pub mod fixtures`).
//!
//! Hand-built ASTs standing in for parsed AS3; public-API only.

use flex_as3::ast::*;

#[must_use]
pub fn class_bindable_var() -> Program {
    Program {
        classes: vec![ClassDef {
            name: "Card".into(),
            package: "com.example".into(),
            attrs: vec![],
            super_class: None,
            metadata: vec![Metadata::plain("Bindable")],
            interfaces: vec![],
            imports: vec![],
            members: vec![Member::Var(VarDef {
                name: "title".into(),
                ty: "String".into(),
                is_static: false,
                is_public: true,
                is_const: false,
                metadata: vec![],
                initializer: None,
                decl: String::new(),
            })],
            bindings: vec![],
        }],
    }
}

#[must_use]
pub fn prop_bindable_var() -> Program {
    Program {
        classes: vec![ClassDef {
            name: "Item".into(),
            package: "com.example".into(),
            attrs: vec![],
            super_class: None,
            metadata: vec![],
            interfaces: vec![],
            imports: vec![],
            members: vec![
                Member::Var(VarDef {
                    name: "count".into(),
                    ty: "int".into(),
                    is_static: false,
                    is_public: true,
                    is_const: false,
                    metadata: vec![Metadata::plain("Bindable")],
                    initializer: None,
                    decl: String::new(),
                }),
                Member::Var(VarDef {
                    name: "internal".into(),
                    ty: "int".into(),
                    is_static: false,
                    is_public: true,
                    is_const: false,
                    metadata: vec![],
                    initializer: None,
                    decl: String::new(),
                }),
            ],
            bindings: vec![],
        }],
    }
}

#[must_use]
pub fn getter_setter_pair() -> Program {
    Program {
        classes: vec![ClassDef {
            name: "Pair".into(),
            package: "com.example".into(),
            attrs: vec![],
            super_class: None,
            metadata: vec![Metadata::plain("Bindable")],
            interfaces: vec![],
            imports: vec![],
            members: vec![
                Member::Getter(GetterDef {
                    name: "label".into(),
                    ty: "String".into(),
                    is_static: false,
                    is_public: true,
                    metadata: vec![],
                    decl: String::new(),
                }),
                Member::Setter(SetterDef {
                    name: "label".into(),
                    ty: "String".into(),
                    is_static: false,
                    is_public: true,
                    metadata: vec![],
                    decl: String::new(),
                }),
            ],
            bindings: vec![],
        }],
    }
}

#[must_use]
pub fn static_var() -> Program {
    Program {
        classes: vec![ClassDef {
            name: "Statics".into(),
            package: "com.example".into(),
            attrs: vec![],
            super_class: None,
            metadata: vec![Metadata::plain("Bindable")],
            interfaces: vec![],
            imports: vec![],
            members: vec![Member::Var(VarDef {
                name: "shared".into(),
                ty: "String".into(),
                is_static: true,
                is_public: true,
                is_const: false,
                metadata: vec![],
                initializer: None,
                decl: String::new(),
            })],
            bindings: vec![],
        }],
    }
}
