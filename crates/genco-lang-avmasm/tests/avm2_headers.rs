//! AVM2 header items: method/body/trait/class headers.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use genco_lang_avmasm::{
    BodyHeaderItem, ClassInfo, MethodHeaderItem, Tokens, TraitHeaderItem, TraitKind, TraitMetadata,
};

fn format(tokens: &Tokens) -> String {
    genco_lang_avmasm::FormatOptions::default()
        .format_file(tokens)
        .expect("format")
}

fn trimmed_lines(text: &str) -> Vec<&str> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect()
}

#[test]
fn method_header_lines() {
    let header = MethodHeaderItem {
        name: Some("myMethod".to_owned()),
        flags: vec!["NATIVE".to_owned(), "NEED_ARGUMENTS".to_owned()],
        params: vec![
            "QName(PackageNamespace(\"\"),\"int\")".to_owned(),
            "null".to_owned(),
        ],
        param_names: vec![Some("arg1".to_owned()), None],
        optional: vec!["Integer(3)".to_owned()],
        returns: "QName(PackageNamespace(\"\"),\"void\")".to_owned(),
    };
    let mut tokens = Tokens::new();
    tokens.append(header);
    let out = format(&tokens);
    assert_eq!(
        trimmed_lines(&out),
        [
            "name \"myMethod\"",
            "flag NATIVE",
            "flag NEED_ARGUMENTS",
            "param QName(PackageNamespace(\"\"),\"int\")",
            "param null",
            "paramname \"arg1\"",
            "paramname null",
            "optional Integer(3)",
            "returns QName(PackageNamespace(\"\"),\"void\")",
        ]
    );
}

#[test]
fn body_header_lines() {
    let mut tokens = Tokens::new();
    tokens.append(BodyHeaderItem {
        max_stack: 11,
        local_count: 11,
        init_scope_depth: 10,
        max_scope_depth: 11,
    });
    let out = format(&tokens);
    assert_eq!(
        trimmed_lines(&out),
        [
            "maxstack 11",
            "localcount 11",
            "initscopedepth 10",
            "maxscopedepth 11",
        ]
    );
}

#[test]
fn trait_header_slot_with_metadata_and_value() {
    let trait_ = TraitHeaderItem {
        kind: TraitKind::Slot,
        name: "QName(PackageNamespace(\"com.example\"),\"myProp\")".to_owned(),
        flags: vec![
            "FINAL".to_owned(),
            "OVERRIDE".to_owned(),
            "METADATA".to_owned(),
        ],
        metadata: vec![TraitMetadata {
            name: "bar".to_owned(),
            items: vec![
                (Some("bar".to_owned()), Some("Foo".to_owned())),
                (None, None),
            ],
        }],
        slot_or_disp: 7,
        ty: Some("QName(PackageNamespace(\"com.example\"),\"Foo\")".to_owned()),
        value: Some("Integer(0)".to_owned()),
        class: None,
    };
    let mut tokens = Tokens::new();
    tokens.append(trait_);
    let out = format(&tokens);
    assert_eq!(
        trimmed_lines(&out),
        [
            "trait slot QName(PackageNamespace(\"com.example\"),\"myProp\")",
            "flag FINAL",
            "flag OVERRIDE",
            "flag METADATA",
            "metadata \"bar\"",
            "item \"bar\" \"Foo\"",
            "item null null",
            "end ; metadata",
            "slotid 7",
            "type QName(PackageNamespace(\"com.example\"),\"Foo\")",
            "value Integer(0)",
        ]
    );
}

#[test]
fn trait_header_method_uses_dispid() {
    let trait_ = TraitHeaderItem {
        kind: TraitKind::Method,
        name: "QName(Namespace(null),\"bar\")".to_owned(),
        flags: vec!["FINAL".to_owned()],
        metadata: vec![],
        slot_or_disp: 9,
        ty: None,
        value: None,
        class: None,
    };
    let mut tokens = Tokens::new();
    tokens.append(trait_);
    let out = format(&tokens);
    assert_eq!(
        trimmed_lines(&out),
        [
            "trait method QName(Namespace(null),\"bar\")",
            "flag FINAL",
            "dispid 9",
        ]
    );
}

#[test]
fn trait_header_class_block() {
    let trait_ = TraitHeaderItem {
        kind: TraitKind::Class,
        name: "QName(PackageNamespace(\"com.example\"),\"myProp\")".to_owned(),
        flags: vec![],
        metadata: vec![],
        slot_or_disp: 3,
        ty: None,
        value: None,
        class: Some(ClassInfo {
            instance: "QName(PackageNamespace(\"com.example\"),\"Foo\")".to_owned(),
            super_name: "QName(PackageNamespace(\"com.example\"),\"myProp\")".to_owned(),
            implements: vec!["QName(Namespace(null),\"bar\")".to_owned()],
            flags: vec![
                "SEALED".to_owned(),
                "FINAL".to_owned(),
                "INTERFACE".to_owned(),
                "PROTECTEDNS".to_owned(),
                "NON_NULLABLE".to_owned(),
            ],
            protected_ns: Some("PackageNamespace(\"com.example\")".to_owned()),
        }),
    };
    let mut tokens = Tokens::new();
    tokens.append(trait_);
    let out = format(&tokens);
    assert_eq!(
        trimmed_lines(&out),
        [
            "trait class QName(PackageNamespace(\"com.example\"),\"myProp\")",
            "slotid 3",
            "class",
            "instance QName(PackageNamespace(\"com.example\"),\"Foo\")",
            "extends QName(PackageNamespace(\"com.example\"),\"myProp\")",
            "implements QName(Namespace(null),\"bar\")",
            "flag SEALED",
            "flag FINAL",
            "flag INTERFACE",
            "flag PROTECTEDNS",
            "flag NON_NULLABLE",
            "protectedns PackageNamespace(\"com.example\")",
            "end ; instance",
            "end ; class",
        ]
    );
}
