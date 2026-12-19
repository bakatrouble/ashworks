// SPDX-License-Identifier: LGPL-3.0-or-later
//! FLEX-280 tests: SWF-level identifier renaming over a fixture.

use std::collections::HashMap;

use abc::constant_pool::{ConstantPool, Multiname};
use abc::structured::{Abc, Class, Instance, Method, MethodBody, Script, Trait};
use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::identifiers_deobfuscation::swf_rename::{
    IdentifierRenameMode, is_valid_avm2_name, rename_swf_identifiers,
};
use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::tags::resolved_tag::ResolvedTag;

#[allow(clippy::unwrap_used, reason = "test fixture sizes are tiny")]
fn tag_bytes(id: u16, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    if payload.len() < 63 {
        let word = u32::from(id) << 6 | u32::try_from(payload.len()).unwrap();
        out.extend_from_slice(&word.to_le_bytes()[..2]);
    } else {
        let word = u32::from(id) << 6 | 0x3F;
        out.extend_from_slice(&word.to_le_bytes()[..2]);
        out.extend_from_slice(&u32::try_from(payload.len()).unwrap().to_le_bytes());
    }
    out.extend_from_slice(payload);
    out
}

/// Strings: 1=9bad.pkg 2=Sprite 3=9Class 4=9field 5=TextField
/// 6="bad name" 7=good 8=native 9=9lives 10=com.example
/// 11=9bad.pkg.9Class 12=8Other 13=9get 14=value 15=CLICK
/// 16=9handler 17=addEventListener 18=getDefinitionByName
/// 19=flash.utils 20=void.
#[allow(clippy::unwrap_used, reason = "test fixture sizes are tiny")]
#[expect(clippy::too_many_lines, reason = "one literal ABC fixture builder")]
fn fixture_abc() -> Abc {
    let strings: Vec<Vec<u8>> = [
        "",
        "9bad.pkg",
        "Sprite",
        "9Class",
        "9field",
        "TextField",
        "bad name",
        "good",
        "native",
        "9lives",
        "com.example",
        "9bad.pkg.9Class",
        "8Other",
        "9get",
        "value",
        "CLICK",
        "9handler",
        "addEventListener",
        "getDefinitionByName",
        "flash.utils",
        "void",
    ]
    .iter()
    .map(|s| s.as_bytes().to_vec())
    .collect();
    let mn = |name: u32| Multiname::Multiname { name, ns_set: 1 };
    Abc {
        minor: 16,
        major: 46,
        pool: ConstantPool {
            ints: vec![0],
            uints: vec![0],
            doubles: vec![0],
            decimals: None,
            strings,
            namespaces: vec![(0, 0), (22, 1), (22, 10), (22, 19)],
            ns_sets: vec![vec![0], vec![2]],
            multinames: vec![
                Multiname::QName { ns: 0, name: 0 },
                Multiname::QName { ns: 1, name: 3 },
                Multiname::QName { ns: 2, name: 2 },
                mn(5),
                mn(4),
                mn(6),
                mn(8),
                mn(9),
                Multiname::QName { ns: 2, name: 7 },
                Multiname::QName { ns: 2, name: 12 },
                mn(13),
                mn(14),
                mn(15),
                mn(16),
                mn(17),
                Multiname::QName { ns: 3, name: 18 },
                mn(20),
            ],
        },
        methods: vec![Method {
            return_type: 16,
            params: vec![3],
            name: 8,
            flags: 0,
            optional: Vec::new(),
            param_names: Vec::new(),
        }],
        metadata: vec![],
        instances: vec![
            Instance {
                name: 1,
                super_name: 2,
                flags: 0,
                protected_ns: 0,
                has_protected_ns: false,
                interfaces: vec![],
                init_method: 0,
                traits: vec![
                    Trait {
                        name: 4,
                        kind: 0,
                        slot_or_disp: 1,
                        type_or_target: 3,
                        value: 0,
                        value_kind: 0,
                        metadata: None,
                    },
                    Trait {
                        name: 10,
                        kind: 2,
                        slot_or_disp: 7,
                        type_or_target: 0,
                        value: 0,
                        value_kind: 0,
                        metadata: None,
                    },
                    Trait {
                        name: 11,
                        kind: 3,
                        slot_or_disp: 7,
                        type_or_target: 0,
                        value: 0,
                        value_kind: 0,
                        metadata: None,
                    },
                ],
            },
            Instance {
                name: 9,
                super_name: 2,
                flags: 0,
                protected_ns: 0,
                has_protected_ns: false,
                interfaces: vec![],
                init_method: 0,
                traits: vec![],
            },
        ],
        classes: vec![
            Class {
                init_method: 0,
                traits: vec![],
            },
            Class {
                init_method: 0,
                traits: vec![],
            },
        ],
        scripts: vec![Script {
            init_method: 0,
            traits: vec![Trait {
                name: 1,
                kind: 4,
                slot_or_disp: 0,
                type_or_target: 0,
                value: 0,
                value_kind: 0,
                metadata: None,
            }],
        }],
        bodies: vec![
            MethodBody {
                method: 0,
                max_stack: 1,
                max_locals: 1,
                init_scope_depth: 0,
                max_scope_depth: 0,
                code: vec![0x2C, 9, 0x57],
                exceptions: vec![],
                traits: vec![],
            },
            MethodBody {
                method: 0,
                max_stack: 1,
                max_locals: 1,
                init_scope_depth: 0,
                max_scope_depth: 0,
                code: vec![0x2C, 11, 0x46, 15, 1],
                exceptions: vec![],
                traits: vec![],
            },
            MethodBody {
                method: 0,
                max_stack: 2,
                max_locals: 1,
                init_scope_depth: 0,
                max_scope_depth: 0,
                code: vec![0x66, 12, 0x66, 13, 0x4F, 14, 2],
                exceptions: vec![],
                traits: vec![],
            },
        ],
    }
}

#[allow(clippy::unwrap_used, reason = "test fixture sizes are tiny")]
pub(super) fn fixture_swf() -> Swf {
    let abc_bytes = abc::structured::encode_abc(&fixture_abc()).unwrap();
    let mut symbol_payload: Vec<u8> = Vec::new();
    symbol_payload.extend_from_slice(&1u16.to_le_bytes());
    symbol_payload.extend_from_slice(&42u16.to_le_bytes());
    symbol_payload.extend_from_slice(b"9bad.pkg.9Class");
    symbol_payload.push(0);
    let tags = [
        tag_bytes(69, &[0x08, 0, 0, 0]),
        tag_bytes(72, &abc_bytes),
        tag_bytes(76, &symbol_payload),
    ];
    let mut data: Vec<u8> = Vec::new();
    data.extend_from_slice(b"FWS");
    data.push(10);
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(&[0x28, 0x45, 0xf1, 0x80]);
    data.extend_from_slice(&6144u16.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    for tag in &tags {
        data.extend_from_slice(tag);
    }
    data.extend_from_slice(&tag_bytes(0, &[]));
    let file_size = u32::try_from(data.len()).unwrap();
    data[4..8].copy_from_slice(&file_size.to_le_bytes());
    Swf::from_bytes(&data).unwrap()
}

/// The fixture Abc after tag resolution.
pub(super) fn the_abc(swf: &Swf) -> &Abc {
    for tag in &swf.tags {
        if let ResolvedTag::DoAbc(tag) = tag
            && let Some(abc) = &tag.abc
        {
            return abc;
        }
    }
    panic!("fixture ABC missing");
}

/// Pool string by index as text.
fn pool_text(abc: &Abc, index: usize) -> String {
    String::from_utf8_lossy(&abc.pool.strings[index]).into_owned()
}

/// Multiname name text of the renamed fixture.
fn mn_text(abc: &Abc, mn_index: usize) -> String {
    let name_index = match &abc.pool.multinames[mn_index] {
        Multiname::QName { name, .. }
        | Multiname::QNameA { name, .. }
        | Multiname::RTQName { name }
        | Multiname::RTQNameA { name }
        | Multiname::Multiname { name, .. }
        | Multiname::MultinameA { name, .. }
        | Multiname::TypeName { name, .. } => *name,
        _ => 0,
    };
    pool_text(abc, usize::try_from(name_index).unwrap_or(0))
}

pub(super) fn as_map(
    report: &ffdec_lib::flash::identifiers_deobfuscation::swf_rename::RenameReport,
) -> HashMap<String, String> {
    report.mappings.iter().cloned().collect()
}

#[test]
#[expect(
    clippy::cognitive_complexity,
    reason = "one scenario: map/pool/symbol/reflection asserts"
)]
fn typenumber_renames_consistently_and_preserves_literals() {
    let mut swf = fixture_swf();
    let report = rename_swf_identifiers(&mut swf, IdentifierRenameMode::TypeNumber);
    let map = as_map(&report);
    assert_eq!(map.get("9Class").map(String::as_str), Some("class_1"));
    assert_eq!(map.get("8Other").map(String::as_str), Some("name_1"));
    assert_eq!(map.get("9bad").map(String::as_str), Some("package_1"));
    assert_eq!(
        map.get("9bad.pkg").map(String::as_str),
        Some("package_1.pkg")
    );
    assert_eq!(map.get("9field").map(String::as_str), Some("var_1"));
    assert_eq!(map.get("bad name").map(String::as_str), Some("name_2"));
    // Reserved-word2 name is invalid under AVM2 rules.
    assert_eq!(map.get("native").map(String::as_str), Some("name_3"));
    assert_eq!(map.get("9lives").map(String::as_str), Some("name_4"));
    assert_eq!(map.get("9get").map(String::as_str), Some("method_1"));
    assert_eq!(map.get("9handler").map(String::as_str), Some("name_5"));
    // Valid names untouched.
    assert!(!map.contains_key("Sprite"));
    assert!(!map.contains_key("good"));
    assert!(!map.contains_key("TextField"));
    // Every replacement is a valid AVM2 name.
    for replacement in map.values() {
        assert!(
            replacement.split('.').all(is_valid_avm2_name),
            "{replacement}"
        );
    }
    let abc = the_abc(&swf);
    assert_eq!(mn_text(abc, 1), "class_1");
    assert_eq!(mn_text(abc, 4), "var_1");
    // Literal preservation: original string kept
    // at its index; the multiname points at the
    // appended replacement (Java :315-320).
    assert_eq!(pool_text(abc, 9), "9lives");
    assert_eq!(mn_text(abc, 7), "name_4");
    // Namespace string renamed together.
    assert_eq!(pool_text(abc, 1), "package_1.pkg");
    // SymbolClass renamed through the same map.
    let symbol_name = swf.tags.iter().find_map(|tag| {
        if let ResolvedTag::SymbolClass(symbol) = tag {
            symbol.names.first().cloned()
        } else {
            None
        }
    });
    assert_eq!(symbol_name.as_deref(), Some("package_1.pkg.class_1"));
    // Class->character index rebuilt from renamed names.
    assert_eq!(
        swf.get_character_id_by_class("package_1.pkg.class_1"),
        Some(42)
    );
    assert_eq!(swf.get_character_id_by_class("9bad.pkg.9Class"), None);
    // getDefinitionByName pushstring follows.
    let body = &abc.bodies[1];
    let decoded = Avm2Code::from_code_bytes(&body.code, Some(body));
    let operand = decoded.code[0].operands[0];
    let literal = pool_text(abc, usize::try_from(operand).unwrap_or(0));
    assert_eq!(literal, "package_1.pkg.class_1");
    // JSON report escapes and contains the map.
    let json = report.to_json();
    assert!(json.contains("\"9Class\":\"class_1\""), "{json}");
    assert!(json.contains("\"bad name\":\"name_2\""), "{json}");
}

#[test]
fn randomword_is_deterministic_and_valid() {
    let mut first = fixture_swf();
    let report_a = rename_swf_identifiers(&mut first, IdentifierRenameMode::RandomWord);
    let mut second = fixture_swf();
    let report_b = rename_swf_identifiers(&mut second, IdentifierRenameMode::RandomWord);
    assert_eq!(report_a, report_b);
    assert!(!report_a.is_empty());
    for replacement in report_a.mappings.iter().map(|(_, new)| new) {
        assert!(
            replacement.split('.').all(is_valid_avm2_name),
            "{replacement}"
        );
    }
}

#[test]
fn typenumber_is_deterministic() {
    let mut first = fixture_swf();
    let report_a = rename_swf_identifiers(&mut first, IdentifierRenameMode::TypeNumber);
    let mut second = fixture_swf();
    let report_b = rename_swf_identifiers(&mut second, IdentifierRenameMode::TypeNumber);
    assert_eq!(report_a, report_b);
    assert_eq!(the_abc(&first).pool.strings, the_abc(&second).pool.strings);
}

#[test]
fn no_rename_call_leaves_model_unchanged() {
    let swf = fixture_swf();
    let abc = the_abc(&swf);
    assert_eq!(pool_text(abc, 3), "9Class");
    assert_eq!(pool_text(abc, 1), "9bad.pkg");
}

#[test]
fn cli_name_parsing() {
    assert_eq!(
        IdentifierRenameMode::from_cli_name("typeNumber"),
        Some(IdentifierRenameMode::TypeNumber)
    );
    assert_eq!(
        IdentifierRenameMode::from_cli_name("RANDOMWORD"),
        Some(IdentifierRenameMode::RandomWord)
    );
    assert_eq!(
        IdentifierRenameMode::from_cli_name("heuristic"),
        Some(IdentifierRenameMode::Heuristic)
    );
    assert_eq!(IdentifierRenameMode::from_cli_name("bogus"), None);
}
