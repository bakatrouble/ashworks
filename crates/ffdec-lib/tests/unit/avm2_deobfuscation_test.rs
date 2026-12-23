// SPDX-License-Identifier: LGPL-3.0-or-later
//! `AVM2Deobfuscation` validity
//! checks and pool-overlay renaming over a
//! hand-built ABC fixture.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ash_abc_core::constant_pool::ConstantPool;
use ash_abc_core::structured::Abc;
use ffdec_lib::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use ffdec_lib::flash::abc::avm2::avm2_deobfuscation::Avm2Deobfuscation;
use ffdec_lib::flash::abc::avm2::avm2_deobfuscation::DeobfuscateNameInputs;
use ffdec_lib::flash::abc::rename_type::RenameType;
use ffdec_lib::flash::identifiers_deobfuscation::rename::NamesMap;
use ffdec_lib::flash::swf::Swf;

/// Strings: 1=9lives 2=good 3=com.example 4=native
/// 5=builtin URI 6=9bad.pkg 7=café.
fn fixture_abc() -> Rc<Abc> {
    let strings: Vec<Vec<u8>> = [
        "",
        "9lives",
        "good",
        "com.example",
        "native",
        "http://adobe.com/AS3/2006/builtin",
        "9bad.pkg",
        "café",
    ]
    .iter()
    .map(|s| s.as_bytes().to_vec())
    .collect();
    Rc::new(Abc {
        minor: 16,
        major: 46,
        pool: ConstantPool {
            ints: vec![0],
            uints: vec![0],
            doubles: vec![0],
            decimals: None,
            strings,
            namespaces: vec![(0, 0)],
            ns_sets: vec![vec![0]],
            multinames: vec![],
        },
        methods: vec![],
        metadata: vec![],
        instances: vec![],
        classes: vec![],
        scripts: vec![],
        bodies: vec![],
    })
}

fn empty_swf() -> Rc<Swf> {
    let mut data: Vec<u8> = Vec::new();
    data.extend_from_slice(b"FWS");
    data.push(10);
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(&[0x28, 0x45, 0xf1, 0x80]);
    data.extend_from_slice(&6144u16.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&[0, 0]);
    let file_size = u32::try_from(data.len()).unwrap();
    data[4..8].copy_from_slice(&file_size.to_le_bytes());
    Rc::new(Swf::from_bytes(&data).unwrap())
}

fn deobfuscator() -> (Avm2Deobfuscation, Avm2ConstantPool) {
    let pool = Avm2ConstantPool::new(fixture_abc());
    let probe = pool.clone();
    (Avm2Deobfuscation::new(empty_swf(), pool), probe)
}

#[test]
#[expect(
    clippy::cognitive_complexity,
    reason = "table-driven validity asserts over pool indexes"
)]
fn validity_checks() {
    let (deobfuscation, _pool) = deobfuscator();
    // isValidName over pool indexes.
    assert!(!deobfuscation.is_valid_name(1)); // 9lives
    assert!(deobfuscation.is_valid_name(2)); // good
    assert!(!deobfuscation.is_valid_name(4)); // native (reserved2)
    assert!(!deobfuscation.is_valid_name(7)); // café (>127)
    assert!(deobfuscation.is_valid_name(0));
    assert!(deobfuscation.is_valid_name(-3));
    // isValidPackageName.
    assert!(deobfuscation.is_valid_package_name(3)); // com.example
    assert!(deobfuscation.is_valid_package_name(5)); // builtin URI
    assert!(!deobfuscation.is_valid_package_name(6)); // 9bad.pkg
    assert!(deobfuscation.is_valid_package_name(0));
    // isValidNSPart direct.
    assert!(deobfuscation.is_valid_namespace_segment(""));
    assert!(deobfuscation.is_valid_namespace_segment("a:b.c"));
    assert!(deobfuscation.is_valid_namespace_segment("a..b"));
    assert!(!deobfuscation.is_valid_namespace_segment(":a"));
    assert!(!deobfuscation.is_valid_namespace_segment("9a"));
    assert!(!deobfuscation.is_valid_namespace_segment("native"));
    assert!(!deobfuscation.is_valid_namespace_segment("café"));
    assert!(!deobfuscation.is_valid_namespace_segment("a b"));
    // builtInNs.
    assert_eq!(
        deobfuscation
            .built_in_ns(Some("http://www.adobe.com/2006/actionscript/flash/proxy"))
            .map(|chain| chain.to_raw_string()),
        Some("flash.utils.flash_proxy".to_string())
    );
    assert_eq!(
        deobfuscation
            .built_in_ns(Some("http://adobe.com/AS3/2006/builtin"))
            .map(|chain| chain.to_raw_string()),
        Some("-".to_string())
    );
    assert_eq!(deobfuscation.built_in_ns(Some("com.example")), None);
    assert_eq!(deobfuscation.built_in_ns(None), None);
}

#[test]
fn deobfuscate_name_in_place_and_cached() {
    let (mut deobfuscation, pool) = deobfuscator();
    let mut usage_types: HashMap<i32, String> = HashMap::new();
    let usages: HashSet<i32> = HashSet::new();
    let mut names_map: NamesMap = HashMap::new();
    let index = deobfuscation.deobfuscate_name(DeobfuscateNameInputs {
        string_usage_types: &mut usage_types,
        string_usages: &usages,
        namespace_usages: &usages,
        names_map: &mut names_map,
        str_index: 1,
        first_uppercase: false,
        rename_type: RenameType::TypeNumber,
    });
    assert_eq!(index, 1);
    assert_eq!(pool.get_string(1), "name_1");
    // Now valid: unchanged on the second pass.
    let again = deobfuscation.deobfuscate_name(DeobfuscateNameInputs {
        string_usage_types: &mut usage_types,
        string_usages: &usages,
        namespace_usages: &usages,
        names_map: &mut names_map,
        str_index: 1,
        first_uppercase: false,
        rename_type: RenameType::TypeNumber,
    });
    assert_eq!(again, 1);
    assert_eq!(pool.get_string(1), "name_1");
    // A second invalid name under the default
    // usage type increments the counter.
    let index6 = deobfuscation.deobfuscate_name(DeobfuscateNameInputs {
        string_usage_types: &mut usage_types,
        string_usages: &usages,
        namespace_usages: &usages,
        names_map: &mut names_map,
        str_index: 6,
        first_uppercase: false,
        rename_type: RenameType::TypeNumber,
    });
    assert_eq!(index6, 6);
    assert_eq!(pool.get_string(6), "name_2");
}

#[test]
fn deobfuscate_name_with_string_usage_preserves_original() {
    let (mut deobfuscation, pool) = deobfuscator();
    let mut usage_types: HashMap<i32, String> = HashMap::from([(1, "class".to_string())]);
    let string_usages: HashSet<i32> = HashSet::from([1]);
    let namespace_usages: HashSet<i32> = HashSet::new();
    let mut names_map: NamesMap = HashMap::new();
    let index = deobfuscation.deobfuscate_name(DeobfuscateNameInputs {
        string_usage_types: &mut usage_types,
        string_usages: &string_usages,
        namespace_usages: &namespace_usages,
        names_map: &mut names_map,
        str_index: 1,
        first_uppercase: true,
        rename_type: RenameType::TypeNumber,
    });
    // Java appends the original string, remaps the
    // usage, and writes the replacement at the new
    // index; the old index keeps the original.
    assert_eq!(index, 8);
    assert_eq!(pool.get_string(8), "class_1");
    assert_eq!(pool.get_string(1), "9lives");
    assert_eq!(usage_types.get(&8).map(String::as_str), Some("class"));
    assert_eq!(pool.get_string_count(), 9);
}

#[test]
fn deobfuscate_package_name_round_trip() {
    let (mut deobfuscation, pool) = deobfuscator();
    let mut usage_types: HashMap<i32, String> = HashMap::new();
    let usages: HashSet<i32> = HashSet::new();
    let mut names_map: NamesMap = HashMap::new();
    let index = deobfuscation.deobfuscate_package_name(
        &mut usage_types,
        &usages,
        &mut names_map,
        6,
        RenameType::TypeNumber,
    );
    assert_eq!(index, 6);
    assert_eq!(pool.get_string(6), "package_1.pkg");
    // Second pass: valid now, unchanged.
    let again = deobfuscation.deobfuscate_package_name(
        &mut usage_types,
        &usages,
        &mut names_map,
        6,
        RenameType::TypeNumber,
    );
    assert_eq!(again, 6);
    assert_eq!(pool.get_string(6), "package_1.pkg");
}

#[test]
fn pool_overlay_mutation_semantics() {
    let pool = Avm2ConstantPool::new(fixture_abc());
    assert_eq!(pool.get_string_id("good", false), 2);
    assert_eq!(pool.get_string_id("nope", false), -1);
    assert_eq!(pool.get_string_id("", false), 0);
    let added = pool.get_string_id("nope", true);
    assert_eq!(added, 8);
    assert_eq!(pool.get_string(8), "nope");
    // addString never deduplicates (Java).
    let again = pool.add_string("nope");
    assert_eq!(again, 9);
    assert_eq!(pool.get_string_count(), 10);
    // setString overrides read back.
    pool.set_string(2, "renamed");
    assert_eq!(pool.get_string(2), "renamed");
    assert_eq!(pool.get_string_id("renamed", false), 2);
    assert_eq!(pool.get_string_id("good", false), -1);
}
