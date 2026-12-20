// SPDX-License-Identifier: LGPL-3.0-or-later
//! Method/function trait AS
//! conversion (headers, bodies, params).

use std::rc::Rc;

use ash_abc_core::constant_pool::{ConstantPool, Multiname};
use ash_abc_core::structured::{Abc, Class, Instance, Method, MethodBody, Trait};
use ffdec_lib::flash::abc::avm2::avm2_code::method_asm::param_str_tokens;
use ffdec_lib::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use ffdec_lib::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use ffdec_lib::flash::abc::types::convert_data::ConvertData;
use ffdec_lib::flash::abc::types::traits::trait_convert::method_trait_to_string;

/// Strings: 1=pack 2=Foo 3=bar 4=Object 5=void
/// 6=p1. Multinames: 1=pack::Foo 2=bar
/// 3=Object 4=void.
fn fixture_abc(interface: bool) -> Rc<Abc> {
    let mut ints = vec![0_i32; 8];
    ints[7] = 42;
    let pool = ConstantPool {
        ints,
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![
            b"".to_vec(),
            b"pack".to_vec(),
            b"Foo".to_vec(),
            b"bar".to_vec(),
            b"Object".to_vec(),
            b"void".to_vec(),
            b"p1".to_vec(),
        ],
        namespaces: vec![(0, 0), (22, 1)],
        ns_sets: vec![vec![0]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 2 },
            Multiname::QName { ns: 1, name: 3 },
            Multiname::QName { ns: 1, name: 4 },
            Multiname::QName { ns: 1, name: 5 },
        ],
    };
    let methods = vec![
        Method {
            return_type: 0,
            params: vec![],
            name: 0,
            flags: 0,
            optional: vec![],
            param_names: vec![],
        },
        Method {
            return_type: 4,
            params: vec![3],
            name: 2,
            flags: 0x80,
            optional: vec![],
            param_names: vec![6],
        },
    ];
    let instances = vec![Instance {
        name: 1,
        super_name: 0,
        flags: if interface { 0x04 } else { 0 },
        protected_ns: 0,
        has_protected_ns: false,
        interfaces: vec![],
        init_method: 0,
        traits: vec![],
    }];
    let bodies = vec![MethodBody {
        method: 1,
        max_stack: 2,
        max_locals: 2,
        init_scope_depth: 0,
        max_scope_depth: 0,
        code: vec![0x24, 5, 0x47],
        exceptions: vec![],
        traits: vec![],
    }];
    Rc::new(Abc {
        minor: 16,
        major: 46,
        pool,
        methods,
        metadata: vec![],
        instances,
        classes: vec![Class {
            init_method: 0,
            traits: vec![],
        }],
        scripts: vec![],
        bodies,
    })
}

fn method_trait(kind: u8) -> Trait {
    Trait {
        name: 2,
        kind,
        slot_or_disp: 0,
        type_or_target: 1,
        value: 0,
        value_kind: 0,
        metadata: None,
    }
}

#[test]
fn method_trait_with_body() {
    let abc = fixture_abc(false);
    let index = AbcIndexing::new();
    let mut tokens = genco_lang_as3::Tokens::new();
    method_trait_to_string(
        &mut tokens,
        &abc,
        &index,
        &method_trait(1),
        &mut ConvertData::new(),
        10,
        false,
        0,
        0,
        false,
        &[],
    );
    let text = ffdec_lib::ir::tokens::tokens_to_string(&tokens);
    assert!(text.contains("function bar(p1:Object) : void"), "{text:?}");
    assert!(text.contains('5'), "{text:?}");
}

#[test]
fn getter_and_interface_declaration() {
    let abc = fixture_abc(true);
    let index = AbcIndexing::new();
    let mut tokens = genco_lang_as3::Tokens::new();
    method_trait_to_string(
        &mut tokens,
        &abc,
        &index,
        &method_trait(2),
        &mut ConvertData::new(),
        10,
        false,
        0,
        0,
        true,
        &[],
    );
    let text = ffdec_lib::ir::tokens::tokens_to_string(&tokens);
    assert!(
        text.contains("function get bar(p1:Object) : void;"),
        "{text:?}"
    );
    assert!(!text.contains("5;"), "{text:?}");
}

#[test]
fn param_str_optional_default() {
    let abc = fixture_abc(false);
    let pool = Avm2ConstantPool::new(abc.clone());
    let method = Method {
        return_type: 4,
        params: vec![3],
        name: 2,
        flags: 0x88,
        optional: vec![(7, 3)],
        param_names: vec![6],
    };
    let mut tokens = genco_lang_as3::Tokens::new();
    tokens.append(param_str_tokens(&pool, &abc, &method, None, &[]).into_as3());
    assert_eq!(
        ffdec_lib::ir::tokens::tokens_to_string(&tokens),
        "p1:Object = 42"
    );
}
