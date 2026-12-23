// SPDX-License-Identifier: LGPL-3.0-or-later
//!  tests: identifier escaping parity with
//! Java FFDec on every AS3 output path (imports,
//! package line, dotted chains, namespaces via the
//! shared printer, class/member/type/param names,
//! file and package directory names, embed stems),
//! using the Java examples from idx372/idx21658
//! (names `catch`, `44`, `33`, `2+`, `09`, ` 5`,
//! `in`, invalid-UTF-8 markers).

use ffdec_lib::flash::abc::types::traits::trait_convert::write_imports::args::{
    BuildImportsInputs, BuildImportsOutputs,
};
use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::constant_pool::{ConstantPool, Multiname};
use ash_abc_core::structured::{Abc, Metadata, Method, Script, Trait};
use ffdec_lib::dotted_chain::DottedChain;
use ffdec_lib::flash::abc::avm2::avm2_code::method_asm::method_param_specs;
use ffdec_lib::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use ffdec_lib::flash::abc::avm2::model::class_avm2_item::ClassAvm2Item;
use ffdec_lib::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use ffdec_lib::flash::abc::types::convert_data::ConvertData;
use ffdec_lib::flash::abc::types::traits::trait_convert::decl_tokens::items::class_item_name;
use ffdec_lib::flash::abc::types::traits::trait_convert::hook_install::install_convert_hooks;
use ffdec_lib::flash::abc::types::traits::trait_convert::namespaces::GeneratedNamespaces;
use ffdec_lib::flash::abc::types::traits::trait_convert::script_pack::{
    ScriptPackExt, ScriptPackSourceExt,
};
use ffdec_lib::flash::abc::types::traits::trait_convert::script_packs;
use ffdec_lib::flash::exporters::exported_file::character_export_file_name;
use ffdec_lib::flash::helpers::utf8_codec::{utf8_decode, utf8_get_bytes, utf8_strip_escapes};
use ffdec_lib::flash::identifiers_deobfuscation::print::{
    clear_cache, print_identifier_detached, print_type_text,
};
use ffdec_lib::graph::model::local_data::LocalDataParts;
use ffdec_lib::ir::lower::expr_source;
use ffdec_lib::ir::names::PrintCtx;
use ffdec_lib::ir::{Expr, ExprKind, TypeExpr};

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
fn utf8_decode_invalid_byte_examples() {
    // Java Utf8HelperTest rows (Utf8Helper.java:162-222).
    assert_eq!(utf8_decode(b"hello"), "hello");
    assert_eq!(utf8_decode("héllo→".as_bytes()), "héllo→");
    assert_eq!(
        utf8_decode(&[b'A', 0b1000_0111, b'B']),
        "A{invalid_utf8=135}B"
    );
    assert_eq!(utf8_decode(&[b'A', 0b1100_0101]), "A{invalid_utf8=197}");
    assert_eq!(
        utf8_decode(&[b'A', 0b1100_0101, b'B']),
        "A{invalid_utf8=197}B"
    );
    assert_eq!(utf8_decode(&[0xFF]), "{invalid_utf8=255}");
    assert_eq!(
        utf8_decode(&[0xE2, 0x82]),
        "{invalid_utf8=226}{invalid_utf8=130}"
    );
    assert_eq!(
        utf8_decode(&[0xC2, 0xFF, b'x']),
        "{invalid_utf8=194}{invalid_utf8=255}x"
    );
    for raw in [&b"A\x87B"[..], &b"\xff\xfeabc"[..], b"plain".as_slice()] {
        assert_eq!(utf8_get_bytes(&utf8_decode(raw)), raw.to_vec());
    }
    assert_eq!(
        utf8_strip_escapes("ř𝓬{invalid_utf8=255}𝓬ž{invalid_utf8:128}"),
        "ř𝓬𝓬ž{invalid_utf8:128}"
    );
    assert_eq!(
        utf8_strip_escapes("{++invalid_utf8=7}"),
        "{+invalid_utf8=7}"
    );
}

#[test]
fn shared_printer_and_type_text() {
    clear_cache();
    // Java examples: reserved/digit-start names wrap.
    assert_eq!(print_identifier_detached(true, "catch"), "§catch§");
    assert_eq!(print_identifier_detached(true, "44"), "§44§");
    assert_eq!(print_identifier_detached(true, "33"), "§33§");
    assert_eq!(print_identifier_detached(true, "9#"), "§9#§");
    assert_eq!(print_identifier_detached(true, "String"), "String");
    // Already-wrapped input is returned as-is (idempotent).
    assert_eq!(print_identifier_detached(true, "§catch§"), "§catch§");
    assert_eq!(print_identifier_detached(true, ""), "");
    // Invalid-UTF-8 marker text (from Utf8Helper.decode)
    // wraps with the markers preserved inside.
    assert_eq!(
        print_identifier_detached(true, "c{invalid_utf8=250}lass{invalid_utf8=253}"),
        "§c{invalid_utf8=250}lass{invalid_utf8=253}§"
    );
    // Control chars escape inside the paragraph form
    // (Java escapeOIdentifier, IdentifiersDeobfuscation.java:833).
    assert_eq!(print_identifier_detached(true, "a\nb"), "§a\\nb§");
    assert_eq!(print_identifier_detached(true, "a\tb"), "§a\\tb§");

    // Type positions (Java TypeItem.java:168).
    let mut used: HashSet<String> = HashSet::new();
    let catch_ty = DottedChain::parse_no_suffix(Some("catch"));
    assert_eq!(
        print_type_text(&mut used, None, true, &catch_ty, &[]),
        "§catch§"
    );
    let star = DottedChain::parse_no_suffix(Some("*"));
    assert_eq!(print_type_text(&mut used, None, true, &star, &[]), "*");
    let qualified = DottedChain::parse_no_suffix(Some("com.9bad.Good"));
    let fqn = vec![DottedChain::parse_with_suffix(Some("Good"))];
    assert_eq!(
        print_type_text(&mut used, None, true, &qualified, &fqn),
        "com.§9bad§.Good"
    );
    assert_eq!(
        print_type_text(&mut used, None, true, &qualified, &[]),
        "Good"
    );
}

#[test]
fn dotted_chain_printable_and_file_path() {
    clear_cache();
    // Java DottedChain.toPrintableString (:482) and
    // toFilePath (:508) over idx21658 names.
    let chain = DottedChain::parse_no_suffix(Some("2+.09"));
    let mut used: HashSet<String> = HashSet::new();
    assert_eq!(
        chain.to_printable_string(&mut used, None, true),
        "§2+§.§09§"
    );
    assert_eq!(chain.to_file_path(None), "§2+§/§09§");
    let spaced = DottedChain::parse_no_suffix(Some(" 5.in"));
    assert_eq!(
        spaced.to_printable_string(&mut used, None, true),
        "§ 5§.§in§"
    );
    assert_eq!(spaced.to_file_path(None), "§ 5§/§in§");
    // Newline in a name: printable escapes to `\n`,
    // the file name then percent-escapes the backslash
    // (idx372 `{%5Cn%5Ct...}` file names).
    let newline = DottedChain::parse_no_suffix(Some("a\nb"));
    assert_eq!(
        newline.to_printable_string(&mut used, None, true),
        "§a\\nb§"
    );
    assert_eq!(newline.to_file_path(None), "§a%5Cnb§");
    // Raw form stays raw (internal identity).
    assert_eq!(chain.to_raw_string(), "2+.09");
}

#[test]
fn embed_character_stem_printable() {
    // Java CharacterTag.getCharacterExportFileName
    // (CharacterTag.java:142-150): class segment is
    // the printable form (idx372 embed sources).
    let stem = character_export_file_name(
        144,
        None,
        &["c{invalid_utf8=250}lass{invalid_utf8=253} Da{invalid_utf8=249}teTimeFun{invalid_utf8=252}c".to_string()],
    );
    assert_eq!(
        stem,
        "144_§c{invalid_utf8=250}lass{invalid_utf8=253} Da{invalid_utf8=249}teTimeFun{invalid_utf8=252}c§"
    );
    assert_eq!(
        character_export_file_name(7, None, &["Good".to_string()]),
        "7_Good"
    );
    // ASC/Flex embed stem$md5-int resolves to the stem.
    assert_eq!(
        character_export_file_name(3, None, &["foo$ab12-34".to_string()]),
        "3_foo"
    );
}

/// Strings: 0="" 1=" 5" 2="in" 3="2+" 4="09"
/// 5="Object" 6="val" 7="9bad" 8="9meta"
/// 9="9k" 10="v". Namespaces: 0=any 1=pkg
/// " 5" 2=pkg "2+". Multinames: 1=" 5"::in
/// 2="2+"::09 3=" 5"::Object.
fn escaping_fixture(slot: Trait) -> Rc<Abc> {
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![
            b"".to_vec(),
            b" 5".to_vec(),
            b"in".to_vec(),
            b"2+".to_vec(),
            b"09".to_vec(),
            b"Object".to_vec(),
            b"val".to_vec(),
            b"9bad".to_vec(),
            b"9meta".to_vec(),
            b"9k".to_vec(),
            b"v".to_vec(),
        ],
        namespaces: vec![(0, 0), (22, 1), (22, 3)],
        ns_sets: vec![vec![0]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 2 },
            Multiname::QName { ns: 2, name: 4 },
            Multiname::QName { ns: 1, name: 5 },
            Multiname::QName { ns: 2, name: 6 },
        ],
    };
    Rc::new(Abc {
        minor: 16,
        major: 46,
        pool,
        methods: vec![Method {
            return_type: 0,
            params: vec![3],
            name: 0,
            flags: 0x80,
            optional: vec![],
            param_names: vec![7],
        }],
        metadata: vec![Metadata {
            name: 8,
            keys: vec![9],
            values: vec![10],
        }],
        instances: vec![],
        classes: vec![],
        scripts: vec![Script {
            init_method: 0,
            traits: vec![slot],
        }],
        bodies: vec![],
    })
}

fn slot_trait(metadata: Option<Vec<u32>>) -> Trait {
    Trait {
        name: 1,
        kind: 0,
        slot_or_disp: 1,
        type_or_target: 2,
        value: 0,
        value_kind: 0,
        metadata,
    }
}

#[test]
fn import_lines_printable() {
    clear_cache();
    // Java Trait.writeImports (Trait.java:576-590):
    // idx21658 `import §2+§.§09§;` / `import § 5§.§in§;`.
    let abc = escaping_fixture(slot_trait(None));
    let index = AbcIndexing::with_abcs(None, std::slice::from_ref(&abc));
    let mut fqn: Vec<DottedChain> = Vec::new();
    let (has, text) = render_imports(
        &abc,
        &index,
        &[slot_trait(None)],
        Some(&DottedChain::parse_no_suffix(Some(" 5"))),
        &mut fqn,
    );
    assert!(has, "{text:?}");
    assert!(text.contains("import §2+§.§09§;"), "{text:?}");
}

#[test]
fn package_line_and_export_file_name() {
    clear_cache();
    // Java Trait.toStringPackaged (Trait.java:992):
    // `package § 5§`; ScriptPack.getExportFile
    // (ScriptPack.java:226-232): `§ 5§/§in§.as`.
    let abc = escaping_fixture(slot_trait(Some(vec![0])));
    let packs = script_packs(&abc, 0, None);
    assert_eq!(packs.len(), 1, "{packs:?}");
    assert_eq!(packs[0].export_file_name(".as", None), "§ 5§/§in§.as");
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
    assert!(text.contains("package § 5§"), "{text:?}");
    // Metadata name/key print via printIdentifier
    // (Java Trait.java:640-650).
    assert!(text.contains("[§9meta§(§9k§=\"v\")]"), "{text:?}");
}

#[test]
fn local_declared_type_tokens_printable() {
    clear_cache();
    //  remainder (idx21658): local var types
    // `var _loc2_:§catch§`, `var _loc4_:§44§`.
    let ctx = PrintCtx::empty();
    for (ty_name, expected) in [
        ("catch", "var _loc2_:§catch§"),
        ("44", "var _loc4_:§44§"),
        ("String", "var _loc2_:String"),
        ("*", "var _loc2_:*"),
    ] {
        let reg = if expected.contains("_loc4_") { 4 } else { 2 };
        let expr = Expr::new(ExprKind::Local {
            reg,
            computed: None,
            ty: None,
            declared_ty: Some(TypeExpr::new(ty_name)),
        });
        let text = expr_source(&ctx, &expr);
        let text = text.trim().trim_end_matches(';');
        assert_eq!(text, expected, "ty={ty_name}");
    }
}

#[test]
fn param_names_printable() {
    clear_cache();
    // Java MethodInfo.getParamStr (MethodInfo.java:358-361).
    let abc = escaping_fixture(slot_trait(None));
    let pool = Avm2ConstantPool::new(abc.clone());
    let method = &abc.methods[0];
    let specs = method_param_specs(&pool, &abc, method, None, &[]);
    assert_eq!(specs.len(), 1, "{specs:?}");
    assert_eq!(specs[0].name, "§9bad§");
}

#[test]
fn class_item_text_printable() {
    clear_cache();
    // Java ClassAVM2Item.appendTo (ClassAVM2Item.java:70).
    let chain = DottedChain::parse_no_suffix(Some("com.9bad"));
    let item = ClassAvm2Item::new_with_name(chain);
    let ld = LocalDataParts::empty();
    assert_eq!(
        class_item_name(&item, &ld.shared, &ld.state).as_deref(),
        Some("§9bad§")
    );
}
