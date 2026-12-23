// SPDX-License-Identifier: LGPL-3.0-or-later
//! MethodBody local register
//! names, invalid-operand marking, and the
//! `toSource` AS entry point.

use ffdec_lib::flash::abc::types::method_body::ConvertMethodBodyInputs;
use std::collections::HashMap;
use std::rc::Rc;

use ash_abc_core::constant_pool::{ConstantPool, Multiname};
use ash_abc_core::structured::{Abc, Method, MethodBody};
use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use ffdec_lib::flash::abc::types::method_body::{
    convert_method_body, decompile_method_to_as3, get_local_reg_names,
};

fn fixture_abc() -> Rc<Abc> {
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![b"".to_vec(), b"p1".to_vec()],
        namespaces: vec![(0, 0)],
        ns_sets: vec![vec![0]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 0, name: 1 },
        ],
    };
    Rc::new(Abc {
        minor: 16,
        major: 46,
        pool,
        methods: vec![
            Method {
                return_type: 0,
                params: vec![],
                name: 0,
                flags: 0,
                optional: vec![],
                param_names: vec![],
            },
            Method {
                return_type: 0,
                params: vec![1],
                name: 0,
                flags: 0x80,
                optional: vec![],
                param_names: vec![1],
            },
        ],
        metadata: vec![],
        instances: vec![],
        classes: vec![],
        scripts: vec![],
        bodies: vec![],
    })
}

fn body(method: u32, code: Vec<u8>) -> MethodBody {
    MethodBody {
        method,
        max_stack: 2,
        max_locals: 2,
        init_scope_depth: 0,
        max_scope_depth: 0,
        code,
        exceptions: vec![],
        traits: vec![],
    }
}

#[test]
fn local_reg_names_params_and_debug() {
    let abc = fixture_abc();
    let method_body = body(1, vec![0x47]);
    let code = Avm2Code::from_code_bytes(&method_body.code, Some(&method_body));
    let names = get_local_reg_names(&abc, &method_body, &code);
    assert_eq!(names.get(&1).map(String::as_str), Some("p1"));

    let plain = body(0, vec![0x47]);
    let code = Avm2Code::from_code_bytes(&plain.code, Some(&plain));
    let names = get_local_reg_names(&abc, &plain, &code);
    assert!(names.is_empty() || !names.contains_key(&1));
}

#[test]
fn invalid_multiname_operands_are_marked() {
    let abc = fixture_abc();
    // getproperty 99 (pool has 2 multinames), returnvoid
    let method_body = body(0, vec![0x66, 99, 0x47]);
    let (_converted, code, _warnings) = convert_method_body(&ConvertMethodBodyInputs {
        abc: &abc,
        body: &method_body,
        path: "",
        level: None,
        script_index: -1,
        class_index: -1,
        is_static: false,
        trait_: None,
    });
    let reason = code.code[0].invalid_reason.as_deref().unwrap_or("");
    assert!(reason.contains("Invalid multiname index 99"), "{reason}");
    assert!(code.code[0].definition.is_exit_instruction);
}

#[test]
fn to_source_pushbyte_returnvoid() {
    let abc = fixture_abc();
    let index = AbcIndexing::with_abcs(None, std::slice::from_ref(&abc));
    let method_body = body(0, vec![0x24, 5, 0x47]);
    let text = decompile_method_to_as3(&abc, &index, &method_body, 10, 0, -1, &[]);
    assert!(text.contains('5'), "expected literal in source: {text:?}");
    let _names: HashMap<i32, String> = HashMap::new();
}
