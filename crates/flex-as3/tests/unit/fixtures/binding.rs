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
                vis: Visibility::Public,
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
                    vis: Visibility::Public,
                    is_const: false,
                    metadata: vec![Metadata::plain("Bindable")],
                    initializer: None,
                    decl: String::new(),
                }),
                Member::Var(VarDef {
                    name: "internal".into(),
                    ty: "int".into(),
                    is_static: false,
                    vis: Visibility::Public,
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

/// Member-level `[Bindable]` on protected/internal/private vars:
/// Java `checkBindableVariable(..., publicOnly=false)` wraps any
/// visibility; generated accessors carry the same visibility.
#[must_use]
pub fn prop_bindable_nonpublic_vars() -> Program {
    Program {
        classes: vec![ClassDef {
            name: "Guarded".into(),
            package: "com.example".into(),
            attrs: vec![],
            super_class: None,
            metadata: vec![],
            interfaces: vec![],
            imports: vec![],
            members: vec![
                Member::Var(VarDef {
                    name: "title".into(),
                    ty: "String".into(),
                    is_static: false,
                    vis: Visibility::Protected,
                    is_const: false,
                    metadata: vec![Metadata::plain("Bindable")],
                    initializer: None,
                    decl: String::new(),
                }),
                Member::Var(VarDef {
                    name: "label".into(),
                    ty: "String".into(),
                    is_static: false,
                    vis: Visibility::Internal,
                    is_const: false,
                    metadata: vec![Metadata::plain("Bindable")],
                    initializer: None,
                    decl: String::new(),
                }),
                Member::Var(VarDef {
                    name: "secret".into(),
                    ty: "String".into(),
                    is_static: false,
                    vis: Visibility::Private,
                    is_const: false,
                    metadata: vec![Metadata::plain("Bindable")],
                    initializer: None,
                    decl: String::new(),
                }),
            ],
            bindings: vec![],
        }],
    }
}

/// Class-level `[Bindable]`: the var sweep is public-only (quiet),
/// but the getter/setter sweep registers any visibility.
#[must_use]
pub fn class_level_nonpublic_members() -> Program {
    Program {
        classes: vec![ClassDef {
            name: "Mixed".into(),
            package: "com.example".into(),
            attrs: vec![],
            super_class: None,
            metadata: vec![Metadata::plain("Bindable")],
            interfaces: vec![],
            imports: vec![],
            members: vec![
                Member::Var(VarDef {
                    name: "title".into(),
                    ty: "String".into(),
                    is_static: false,
                    vis: Visibility::Protected,
                    is_const: false,
                    metadata: vec![],
                    initializer: None,
                    decl: String::new(),
                }),
                Member::Getter(GetterDef {
                    name: "w".into(),
                    ty: "int".into(),
                    is_static: false,
                    vis: Visibility::Protected,
                    metadata: vec![],
                    decl: String::new(),
                }),
                Member::Setter(SetterDef {
                    name: "w".into(),
                    ty: "int".into(),
                    is_static: false,
                    vis: Visibility::Protected,
                    metadata: vec![],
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
                    vis: Visibility::Public,
                    metadata: vec![],
                    decl: String::new(),
                }),
                Member::Setter(SetterDef {
                    name: "label".into(),
                    ty: "String".into(),
                    is_static: false,
                    vis: Visibility::Public,
                    metadata: vec![],
                    decl: String::new(),
                }),
            ],
            bindings: vec![],
        }],
    }
}

fn iface_iedispatcher() -> ClassDef {
    ClassDef {
        name: "IDisp".into(),
        package: "com.example".into(),
        attrs: vec!["interface".into()],
        super_class: None,
        metadata: vec![],
        interfaces: vec!["flash.events.IEventDispatcher".into()],
        imports: vec![],
        members: vec![],
        bindings: vec![],
    }
}

fn bindable_doc(name: &str, super_class: Option<&str>, interfaces: &[&str]) -> ClassDef {
    ClassDef {
        name: name.into(),
        package: "com.example".into(),
        attrs: vec![],
        super_class: super_class.map(ToOwned::to_owned),
        metadata: vec![Metadata::plain("Bindable")],
        interfaces: interfaces.iter().map(|s| (*s).to_string()).collect(),
        imports: vec![],
        members: vec![Member::Var(VarDef {
            name: "title".into(),
            ty: "String".into(),
            is_static: false,
            vis: Visibility::Public,
            is_const: false,
            metadata: vec![],
            initializer: None,
            decl: String::new(),
        })],
        bindings: vec![],
    }
}

/// `Doc implements IDisp`, `IDisp extends IEventDispatcher` (in-program).
#[must_use]
pub fn doc_implements_iedispatcher_subinterface() -> Program {
    Program {
        classes: vec![iface_iedispatcher(), bindable_doc("Doc", None, &["IDisp"])],
    }
}

/// `Sub extends Base`, `Base implements IDisp` (in-program chain).
#[must_use]
pub fn sub_of_iedispatcher_subinterface_base() -> Program {
    Program {
        classes: vec![
            iface_iedispatcher(),
            bindable_doc("Base", None, &["IDisp"]),
            {
                let mut sub = bindable_doc("Sub", Some("Base"), &[]);
                sub.metadata.clear();
                sub.metadata.push(Metadata::plain("Bindable"));
                sub
            },
        ],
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
                vis: Visibility::Public,
                is_const: false,
                metadata: vec![],
                initializer: None,
                decl: String::new(),
            })],
            bindings: vec![],
        }],
    }
}
