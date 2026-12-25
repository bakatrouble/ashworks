// SPDX-License-Identifier: LGPL-3.0-or-later
//! A trait named in a custom namespace whose alias is declared
//! in a different ABC of the same SWF prints that alias
//! (`mx_internal var x`), not the `§§namespace("uri")`
//! fallback: Java resolves it through the SWF-wide
//! `AbcIndexing.nsValueToName` (`ABC.java:2957-2972`).

use std::rc::Rc;

use ash_abc_core::constant_pool::{ConstantPool, Multiname};
use ash_abc_core::structured::{Abc, Script, Trait};
use ffdec_avm2::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use ffdec_avm2::abc::types::convert_data::ConvertData;
use ffdec_avm2::abc::types::traits::trait_convert::decl_tokens::class::{
    TraitDeclStmtInputs, TraitDeclStmtOutputs, trait_decl_stmt,
};
use ffdec_avm2::abc::types::traits::trait_convert::namespaces::GeneratedNamespaces;
use ffdec_graph::ir::Dialect;
use ffdec_graph::ir::lower::program_source;
use ffdec_graph::ir::names::PrintCtx;

const URI: &[u8] = b"http://example.com/internal";

fn abc_with(pool: ConstantPool, scripts: Vec<Script>) -> Rc<Abc> {
    Rc::new(Abc {
        minor: 16,
        major: 46,
        pool,
        methods: vec![],
        metadata: vec![],
        instances: vec![],
        classes: vec![],
        scripts,
        bodies: vec![],
    })
}

fn empty_pool() -> ConstantPool {
    ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![],
        namespaces: vec![],
        ns_sets: vec![vec![0]],
        multinames: vec![],
    }
}

/// ABC declaring `package mx.core { namespace mx_internal = URI }`.
fn declaring_abc() -> Rc<Abc> {
    let pool = ConstantPool {
        strings: vec![
            b"".to_vec(),
            b"mx_internal".to_vec(),
            b"mx.core".to_vec(),
            URI.to_vec(),
        ],
        namespaces: vec![(0, 0), (22, 2), (8, 3)],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 1 },
        ],
        ..empty_pool()
    };
    let namespace_trait = Trait {
        name: 1,
        kind: 0,
        slot_or_disp: 0,
        type_or_target: 0,
        value: 2,
        value_kind: 0x08,
        metadata: None,
    };
    abc_with(
        pool,
        vec![Script {
            init_method: 0,
            traits: vec![namespace_trait],
        }],
    )
}

/// ABC with `<URI> var _x: Object` and no alias declaration.
fn using_abc() -> (Rc<Abc>, Trait) {
    let pool = ConstantPool {
        strings: vec![
            b"".to_vec(),
            b"_x".to_vec(),
            b"Object".to_vec(),
            URI.to_vec(),
        ],
        namespaces: vec![(0, 0), (8, 3), (22, 0)],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 1 },
            Multiname::QName { ns: 2, name: 2 },
        ],
        ..empty_pool()
    };
    let var = Trait {
        name: 1,
        kind: 0,
        slot_or_disp: 1,
        type_or_target: 2,
        value: 0,
        value_kind: 0,
        metadata: None,
    };
    (abc_with(pool, vec![]), var)
}

fn render(abc: &Rc<Abc>, trait_: &Trait, index: AbcIndexing) -> String {
    let mut convert_data = ConvertData::new();
    let mut generated = GeneratedNamespaces::new();
    let stmts = trait_decl_stmt(
        &[],
        &TraitDeclStmtInputs {
            abc,
            abc_index: &index,
            trait_,
            swf_version: 10,
            is_static: false,
            class_index: 0,
            script_index: 0,
            inside_interface: false,
        },
        &mut TraitDeclStmtOutputs {
            convert_data: &mut convert_data,
            generated: &mut generated,
        },
    );
    let ctx = PrintCtx {
        reg_names: std::collections::HashMap::new(),
        has_abc: true,
        dialect: Dialect::As3,
        temp_declarations: std::collections::HashSet::new(),
        abc: Some(abc.clone()),
        abc_index: Some(Rc::new(index)),
        fully_qualified_names: Vec::new(),
        swf_version: 10,
    };
    program_source(&ctx, &stmts)
}

#[test]
fn alias_declared_in_another_abc_is_printed() {
    let (using, var) = using_abc();
    let mut index = AbcIndexing::new();
    index.add_abc(declaring_abc());
    index.add_abc(using.clone());
    let text = render(&using, &var, index);
    assert!(text.contains("mx_internal var _x"), "{text:?}");
    assert!(!text.contains("§§namespace"), "{text:?}");
}

#[test]
fn undeclared_namespace_keeps_the_uri_fallback() {
    let (using, var) = using_abc();
    let mut index = AbcIndexing::new();
    index.add_abc(using.clone());
    let text = render(&using, &var, index);
    assert!(
        text.contains(&format!(
            "§§namespace(\"{}\")",
            String::from_utf8_lossy(URI)
        )),
        "{text:?}"
    );
}
