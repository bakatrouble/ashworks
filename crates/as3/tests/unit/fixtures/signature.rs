//! Test fixtures moved from `flex_as3::signature` (`#[cfg(test)] pub mod fixtures`).
//!
//! Hand-built ASTs standing in for parsed AS3; public-API only.

use flex_as3::ast::*;

#[must_use]
pub fn card() -> Program {
    Program {
        classes: vec![ClassDef {
            name: "Card".into(),
            package: "com.example".into(),
            attrs: vec![],
            super_class: Some("mx.core.UIComponent".into()),
            metadata: vec![Metadata::plain("Bindable")],
            interfaces: vec![
                "mx.core.IUIComponent".into(),
                "flash.events.IEventDispatcher".into(),
            ],
            imports: vec![
                "mx.events.PropertyChangeEvent".into(),
                "flash.events.Event".into(),
            ],
            members: vec![
                Member::Var(VarDef {
                    name: "title".into(),
                    ty: "String".into(),
                    is_static: false,
                    vis: Visibility::Public,
                    is_const: false,
                    metadata: vec![],
                    initializer: Some("\"hi\"".into()),
                    decl: String::new(),
                }),
                Member::Var(VarDef {
                    name: "_secret".into(),
                    ty: "int".into(),
                    is_static: false,
                    vis: Visibility::Private,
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
