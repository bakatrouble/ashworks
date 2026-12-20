// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slot/const trait AS
//! conversion (modifiers, name/type, constant
//! values, metadata lines).

use std::rc::Rc;

use ash_abc_core::constant_pool::{ConstantPool, Multiname};
use ash_abc_core::structured::{Abc, Metadata, Trait};
use ffdec_lib::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use ffdec_lib::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use ffdec_lib::flash::abc::types::convert_data::ConvertData;
use ffdec_lib::flash::abc::types::traits::trait_convert::{
    get_metadata_table, slot_const_to_string, value_kind_as_string,
};

/// Strings: 1=val 2=Object 3=Meta 4=k 5=v.
/// Namespaces: 1=public. Multinames: 1=val
/// 2=Object.
fn fixture_abc() -> Rc<Abc> {
    let mut ints = vec![0_i32; 8];
    ints[7] = 42;
    let pool = ConstantPool {
        ints,
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![
            b"".to_vec(),
            b"val".to_vec(),
            b"Object".to_vec(),
            b"Meta".to_vec(),
            b"k".to_vec(),
            b"v".to_vec(),
        ],
        namespaces: vec![(0, 0), (22, 0)],
        ns_sets: vec![vec![0]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 1 },
            Multiname::QName { ns: 1, name: 2 },
        ],
    };
    Rc::new(Abc {
        minor: 16,
        major: 46,
        pool,
        methods: vec![],
        metadata: vec![Metadata {
            name: 3,
            keys: vec![4],
            values: vec![5],
        }],
        instances: vec![],
        classes: vec![],
        scripts: vec![],
        bodies: vec![],
    })
}

fn slot_trait(kind: u8) -> Trait {
    Trait {
        name: 1,
        kind,
        slot_or_disp: 1,
        type_or_target: 2,
        value: 7,
        value_kind: 3,
        metadata: Some(vec![0]),
    }
}

#[test]
fn slot_const_as_text() {
    let abc = fixture_abc();
    let index = AbcIndexing::new();
    let convert_data = ConvertData::new();
    let mut tokens = genco_lang_as3::Tokens::new();
    slot_const_to_string(
        &mut tokens,
        &abc,
        &index,
        &slot_trait(0),
        &convert_data,
        10,
        false,
        0,
        0,
        false,
        &[],
    );
    let text = ffdec_lib::ir::tokens::tokens_to_string(&tokens);
    assert!(text.contains("[Meta(k=\"v\")]"), "{text:?}");
    assert!(text.contains("var val:Object = 42;"), "{text:?}");
}

#[test]
fn const_as_text_and_final() {
    let abc = fixture_abc();
    let index = AbcIndexing::new();
    let convert_data = ConvertData::new();
    let mut trait_ = slot_trait(0x06 | 0x10);
    trait_.metadata = None;
    let mut tokens = genco_lang_as3::Tokens::new();
    slot_const_to_string(
        &mut tokens,
        &abc,
        &index,
        &trait_,
        &convert_data,
        10,
        false,
        0,
        0,
        false,
        &[],
    );
    let text = ffdec_lib::ir::tokens::tokens_to_string(&tokens);
    // Java prints the package-namespace prefix "public".
    assert!(
        text.contains("final public const val:Object = 42;"),
        "{text:?}"
    );
}

#[test]
fn metadata_table_and_value_kinds() {
    let abc = fixture_abc();
    let pool = Avm2ConstantPool::new(abc.clone());
    let table = get_metadata_table(&abc, &pool, &slot_trait(0));
    assert_eq!(table.len(), 1);
    assert_eq!(table[0].0, "Meta");
    assert_eq!(table[0].1, vec![("k".to_string(), "v".to_string())]);
    assert_eq!(value_kind_as_string(&pool, &abc, 2, 0x01), "\"Object\"");
    assert_eq!(value_kind_as_string(&pool, &abc, 7, 0x03), "42");
    assert_eq!(value_kind_as_string(&pool, &abc, 0, 0x0b), "true");
}
