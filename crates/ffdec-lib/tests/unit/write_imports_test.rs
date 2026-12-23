// SPDX-License-Identifier: LGPL-3.0-or-later
//! `Trait.writeImports`
//! core (signature + inheritance deps,
//! packaged script import block).

use ffdec_lib::flash::abc::types::traits::trait_convert::write_imports::args::{
    BuildImportsInputs, BuildImportsOutputs,
};
use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::constant_pool::{ConstantPool, Multiname};
use ash_abc_core::structured::{Abc, Class, Instance, Method, MethodBody, Script, Trait};
use ffdec_lib::dotted_chain::DottedChain;
use ffdec_lib::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use ffdec_lib::flash::abc::types::convert_data::ConvertData;
use ffdec_lib::flash::abc::types::traits::trait_convert::hook_install::install_convert_hooks;
use ffdec_lib::flash::abc::types::traits::trait_convert::namespaces::GeneratedNamespaces;
use ffdec_lib::flash::abc::types::traits::trait_convert::script_pack::ScriptPackSourceExt;
use ffdec_lib::flash::abc::types::traits::trait_convert::script_packs;

/// Strings: 0="" 1=pack 2=go 3=pack2 4=Thing
/// 5=Object 6=val 7=Base. Namespaces: 0=any
/// 1=package pack 2=package pack2.
/// Multinames: 0=any 1=pack::go 2=pack2::Thing
/// 3=pack::Object 4=pack::val 5=pack2::Base.
fn fixture_abc(
    script_traits: Vec<Trait>,
    instances: Vec<Instance>,
    classes: Vec<Class>,
    bodies: Vec<MethodBody>,
) -> Rc<Abc> {
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![
            b"".to_vec(),
            b"pack".to_vec(),
            b"go".to_vec(),
            b"pack2".to_vec(),
            b"Thing".to_vec(),
            b"Object".to_vec(),
            b"val".to_vec(),
            b"Base".to_vec(),
        ],
        namespaces: vec![(0, 0), (22, 1), (22, 3)],
        ns_sets: vec![vec![0]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 2 },
            Multiname::QName { ns: 2, name: 4 },
            Multiname::QName { ns: 1, name: 5 },
            Multiname::QName { ns: 1, name: 6 },
            Multiname::QName { ns: 2, name: 7 },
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
                params: vec![],
                name: 1,
                flags: 0,
                optional: vec![],
                param_names: vec![],
            },
        ],
        metadata: vec![],
        instances,
        classes,
        scripts: vec![Script {
            init_method: 0,
            traits: script_traits,
        }],
        bodies,
    })
}

fn slot_trait() -> Trait {
    Trait {
        name: 4,
        kind: 0,
        slot_or_disp: 1,
        type_or_target: 2,
        value: 0,
        value_kind: 0,
        metadata: None,
    }
}

fn render_imports(
    abc: &Rc<Abc>,
    index: &AbcIndexing,
    traits: &[Trait],
    ignore_package: Option<&DottedChain>,
    fqn: &mut Vec<DottedChain>,
) -> (bool, String) {
    use ffdec_lib::flash::abc::types::traits::trait_convert::namespaces::GeneratedNamespaces;
    use ffdec_lib::flash::abc::types::traits::trait_convert::write_imports::build_imports;
    let mut generated = GeneratedNamespaces::new();
    let block = build_imports(
        &BuildImportsInputs {
            abc,
            abc_index: index,
            traits,
            method_index: -1,
            script_index: 0,
            class_index: -1,
            is_static: false,
            ignore_package,
        },
        &mut BuildImportsOutputs {
            fully_qualified_names: fqn,
            generated: &mut generated,
        },
    );
    let mut lines: Vec<String> = Vec::new();
    for imp in &block.import_names {
        lines.push(format!("import {imp};"));
    }
    if !block.use_names.is_empty() {
        if block.has_import {
            lines.push(String::new());
        }
        for name in &block.use_names {
            lines.push(format!("use namespace {name};"));
        }
    }
    if let Some(pragma) = &block.pragma {
        if block.use_names.is_empty() && block.has_import {
            lines.push(String::new());
        }
        lines.push(format!("use {pragma};"));
    }
    if block.has_import || block.has_use {
        lines.push(String::new());
    }
    let text = if lines.is_empty() {
        String::new()
    } else {
        format!("{}\n", lines.join("\n"))
    };
    (block.has_import || block.has_use, text)
}

#[test]
fn write_imports_emits_signature_dependency() {
    let abc = fixture_abc(vec![slot_trait()], vec![], vec![], vec![]);
    let index = AbcIndexing::with_abcs(None, std::slice::from_ref(&abc));
    let mut fqn: Vec<DottedChain> = Vec::new();
    let (has, text) = render_imports(
        &abc,
        &index,
        &[slot_trait()],
        Some(&DottedChain::parse_no_suffix(Some("pack"))),
        &mut fqn,
    );
    assert!(has, "{text:?}");
    assert!(text.contains("import pack2.Thing;"), "{text:?}");
}

#[test]
fn write_imports_emits_inheritance_dependency() {
    let class_trait = Trait {
        name: 4,
        kind: 4,
        slot_or_disp: 0,
        type_or_target: 0,
        value: 0,
        value_kind: 0,
        metadata: None,
    };
    let instance = Instance {
        name: 4,
        super_name: 5,
        flags: 0,
        protected_ns: 0,
        has_protected_ns: false,
        interfaces: vec![],
        init_method: 0,
        traits: vec![],
    };
    let class = Class {
        init_method: 0,
        traits: vec![],
    };
    let abc = fixture_abc(
        vec![class_trait.clone()],
        vec![instance],
        vec![class],
        vec![],
    );
    let index = AbcIndexing::with_abcs(None, std::slice::from_ref(&abc));
    let mut fqn: Vec<DottedChain> = Vec::new();
    let (has, text) = render_imports(
        &abc,
        &index,
        &[class_trait],
        Some(&DottedChain::parse_no_suffix(Some("pack"))),
        &mut fqn,
    );
    assert!(has, "{text:?}");
    assert!(text.contains("import pack2.Base;"), "{text:?}");
}

#[test]
fn packaged_slotconst_prints_import_inside_package() {
    let abc = fixture_abc(vec![slot_trait()], vec![], vec![], vec![]);
    let packs = script_packs(&abc, 0, None);
    assert_eq!(packs.len(), 1, "{packs:?}");
    let index = AbcIndexing::with_abcs(None, std::slice::from_ref(&abc));
    let mut convert_data = ConvertData::new();
    install_convert_hooks(&mut convert_data);
    let text = packs[0].to_source_pack_source(
        &index,
        &mut convert_data,
        10,
        true,
        &HashSet::new(),
        &mut GeneratedNamespaces::new(),
    );
    assert!(text.contains("package pack"), "{text:?}");
    assert!(text.contains("import pack2.Thing;"), "{text:?}");
    assert!(text.contains("val"), "{text:?}");
}

fn method_body(code: Vec<u8>) -> MethodBody {
    MethodBody {
        method: 1,
        max_stack: 2,
        max_locals: 2,
        init_scope_depth: 0,
        max_scope_depth: 0,
        code,
        exceptions: vec![],
        traits: vec![],
    }
}

fn method_trait() -> Trait {
    Trait {
        name: 1,
        kind: 1,
        slot_or_disp: 0,
        type_or_target: 1,
        value: 0,
        value_kind: 0,
        metadata: None,
    }
}

#[test]
fn method_body_dependency_emits_import() {
    // getproperty pack2::Thing; pop; returnvoid
    let abc = fixture_abc(
        vec![method_trait()],
        vec![],
        vec![],
        vec![method_body(vec![0x66, 2, 0x29, 0x47])],
    );
    let index = AbcIndexing::with_abcs(None, std::slice::from_ref(&abc));
    let mut fqn: Vec<DottedChain> = Vec::new();
    let (has, text) = render_imports(
        &abc,
        &index,
        &[method_trait()],
        Some(&DottedChain::parse_no_suffix(Some("pack"))),
        &mut fqn,
    );
    assert!(has, "{text:?}");
    assert!(text.contains("import pack2.Thing;"), "{text:?}");
}

#[test]
fn number_context_use_line_printed() {
    // negate_p 24 (Number/HALF_EVEN/default
    // precision); returnvoid
    let abc = fixture_abc(
        vec![method_trait()],
        vec![],
        vec![],
        vec![method_body(vec![0x8F, 24, 0x47])],
    );
    let index = AbcIndexing::with_abcs(None, std::slice::from_ref(&abc));
    let mut fqn: Vec<DottedChain> = Vec::new();
    let (has, text) = render_imports(
        &abc,
        &index,
        &[method_trait()],
        Some(&DottedChain::parse_no_suffix(Some("pack"))),
        &mut fqn,
    );
    assert!(has, "{text:?}");
    assert!(text.contains("use Number, rounding HALF_EVEN;"), "{text:?}");
}
