// SPDX-License-Identifier: LGPL-3.0-or-later
//! `Trait.convertTraitHeader`
//! family (slot/const, method/getter/setter,
//! function, class) and its wiring into
//! `AVM2Code.toASMSource` body traits.

use ffdec_lib::flash::abc::avm2::avm2_code::asm_source::ToAsmSourceIntoInputs;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, Instance, Metadata, MethodBody, Trait};

use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::avm2::avm2_code::asm_source::ScriptExportMode;
use ffdec_lib::flash::abc::avm2::avm2_code::trait_asm::convert_trait_header;
use ffdec_lib::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;

use crate::avm2_property_fixture::make_abc;

fn trait_rec(
    name: u32,
    kind: u8,
    slot_or_disp: u32,
    type_or_target: u32,
    value: u32,
    value_kind: u8,
    metadata: Option<Vec<u32>>,
) -> Trait {
    Trait {
        name,
        kind,
        slot_or_disp,
        type_or_target,
        value,
        value_kind,
        metadata,
    }
}

fn render(trait_: &Trait, abc: &Abc) -> String {
    let constants = Avm2ConstantPool::new(Rc::new(abc.clone()));
    let item = convert_trait_header(trait_, abc, &constants);
    let mut tokens = genco_lang_avmasm::Tokens::new();
    if let Some(item) = item {
        tokens.append(item);
    }
    genco_lang_avmasm::FormatOptions::default()
        .format(&tokens)
        .unwrap_or_default()
}

#[test]
fn slot_trait_with_flags_metadata_and_value() {
    let mut abc = make_abc();
    abc.metadata = vec![Metadata {
        name: 5,
        keys: vec![5, 0],
        values: vec![4, 0],
    }];
    // slot | final(0x10) | override(0x20) | metadata(0x40)
    let trait_ = trait_rec(1, 0x70, 7, 3, 1, 0x03, Some(vec![0]));
    let expected = concat!(
        "trait slot QName(PackageNamespace(\"com.example\"),\"myProp\")",
        "\n    flag FINAL",
        "\n    flag OVERRIDE",
        "\n    flag METADATA",
        "\n    metadata \"bar\"",
        "\n        item \"bar\" \"Foo\"",
        "\n        item null null",
        // Formatting-only diff (token migration): genco
        // indent tokens place `end` at the unindented level;
        // the old writer kept the deeper eager indent.
        "\n    end ; metadata",
        "\n    slotid 7",
        "\n    type QName(PackageNamespace(\"com.example\"),\"Foo\")",
        "\n    value Integer(0)",
    );
    assert_eq!(render(&trait_, &abc), expected);
}

#[test]
fn method_getter_setter_function_headers() {
    let abc = make_abc();
    // method | final
    let method = trait_rec(5, 0x11, 9, 0, 0, 0, None);
    assert_eq!(
        render(&method, &abc),
        concat!(
            "trait method QName(Namespace(null),\"bar\")",
            "\n    flag FINAL",
            "\n    dispid 9",
        )
    );

    let getter = trait_rec(1, 2, 4, 0, 0, 0, None);
    let rendered = render(&getter, &abc);
    assert!(
        rendered.starts_with("trait getter QName(PackageNamespace(\"com.example\"),\"myProp\")")
    );
    assert!(rendered.contains("\n    dispid 4"));

    let setter = trait_rec(1, 3, 6, 0, 0, 0, None);
    let rendered = render(&setter, &abc);
    assert!(rendered.starts_with("trait setter "));
    assert!(rendered.contains("\n    dispid 6"));

    let function = trait_rec(1, 5, 2, 0, 0, 0, None);
    let rendered = render(&function, &abc);
    assert!(rendered.starts_with("trait function "));
    assert!(rendered.contains("\n    slotid 2"));
}

#[test]
fn const_trait_without_value_omits_value_line() {
    let abc = make_abc();
    let trait_ = trait_rec(5, 6, 1, 0, 0, 0, None);
    let rendered = render(&trait_, &abc);
    assert_eq!(
        rendered,
        concat!(
            "trait const QName(Namespace(null),\"bar\")",
            "\n    slotid 1",
            "\n    type null",
        )
    );
    assert!(!rendered.contains("value"));
}

#[test]
fn class_trait_renders_instance_block() {
    let mut abc = make_abc();
    abc.instances.push(Instance {
        name: 3,
        super_name: 1,
        flags: 0x1f,
        protected_ns: 1,
        has_protected_ns: true,
        interfaces: vec![5],
        init_method: 0,
        traits: Vec::new(),
    });
    // class trait targeting instance index 1.
    let trait_ = trait_rec(1, 4, 3, 1, 0, 0, None);
    let expected = concat!(
        "trait class QName(PackageNamespace(\"com.example\"),\"myProp\")",
        "\n    slotid 3",
        "\n    class",
        // Formatting-only diff (token migration): genco
        // indent levels nest instance/extends one deeper and
        // close blocks at the outer level, and the trailing
        // push is dropped.
        "\n        instance QName(PackageNamespace(\"com.example\"),\"Foo\")",
        "\n            extends QName(PackageNamespace(\"com.example\"),\"myProp\")",
        "\n            implements QName(Namespace(null),\"bar\")",
        "\n            flag SEALED",
        "\n            flag FINAL",
        "\n            flag INTERFACE",
        "\n            flag PROTECTEDNS",
        "\n            flag NON_NULLABLE",
        "\n            protectedns PackageNamespace(\"com.example\")",
        "\n        end ; instance",
        "\n    end ; class",
    );
    assert_eq!(render(&trait_, &abc), expected);
}

#[test]
fn asm_source_emits_body_trait_headers() {
    let abc = make_abc();
    let abc_rc = Rc::new(abc);
    let constants = Avm2ConstantPool::new(abc_rc.clone());
    let code = Avm2Code::new();
    let body = MethodBody {
        method: 0,
        max_stack: 2,
        max_locals: 3,
        init_scope_depth: 0,
        max_scope_depth: 0,
        code: Vec::new(),
        exceptions: Vec::new(),
        traits: vec![trait_rec(1, 0, 7, 3, 0, 0, None)],
    };
    let mut tokens = genco_lang_avmasm::Tokens::new();
    code.to_asm_source_into(ToAsmSourceIntoInputs {
        abc: &abc_rc,
        constants: &constants,
        info: None,
        body: Some(&body),
        output_map: &mut Vec::new(),
        export_mode: ScriptExportMode::Pcode,
        out: &mut tokens,
    });
    let rendered = genco_lang_avmasm::FormatOptions::default()
        .format(&tokens)
        .unwrap_or_default();
    assert!(rendered.contains("trait slot QName(PackageNamespace(\"com.example\"),\"myProp\")"));
    assert!(rendered.contains("slotid 7"));
    assert!(rendered.contains("end ; trait"));
    let trait_pos = rendered.find("end ; trait").unwrap_or(usize::MAX);
    let code_pos = rendered.find("\ncode").unwrap_or(usize::MAX);
    assert!(trait_pos < code_pos);
}
