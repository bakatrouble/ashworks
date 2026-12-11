//! Test fixture moved from `flex_as3::databinding` (`#[cfg(test)] fixture_bindings`).

use flex_as3::ast::Program;

#[must_use]
pub fn fixture_bindings() -> Program {
    use flex_as3::ast::{BindingExpr, ClassDef};

    Program {
        classes: vec![ClassDef {
            name: "Doc".into(),
            package: "com.example".into(),
            attrs: vec![],
            super_class: None,
            metadata: vec![],
            interfaces: vec![],
            imports: vec![],
            members: vec![],
            bindings: vec![
                BindingExpr {
                    id: 0,
                    source: "user.addresses[0].city".into(),
                },
                BindingExpr {
                    id: 1,
                    source: "total()".into(),
                },
            ],
        }],
    }
}
