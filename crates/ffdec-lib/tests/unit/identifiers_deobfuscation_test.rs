// SPDX-License-Identifier: LGPL-3.0-or-later
//! `IdentifiersDeobfuscation`
//! validity / escaping / printing / renaming over
//! unit inputs (FFDec has no dedicated unit test
//! class for this file; behaviors pinned from the
//! Java source).

use std::collections::{HashMap, HashSet};

use ffdec_lib::flash::abc::rename_type::RenameType;
use ffdec_lib::flash::identifiers_deobfuscation::IdentifiersDeobfuscation;
use ffdec_lib::flash::identifiers_deobfuscation::escape::{
    escape_o_identifier, unescape_o_identifier,
};
use ffdec_lib::flash::identifiers_deobfuscation::print::{
    append_obfuscated_identifier, clear_cache, foo_string, print_identifier,
    write_current_script_replacements,
};
use ffdec_lib::flash::identifiers_deobfuscation::rename::DeobfuscateNameInputs;
use ffdec_lib::flash::identifiers_deobfuscation::valid::{
    assign_deobfuscated_identifier, is_reserved_word, is_reserved_word2, is_valid_name,
    is_valid_name_with_dot, is_valid_name_with_slash, suggest_embed_dollar_hyphen_replacement,
};
use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::tags::define_sprite_tag::DefineSpriteTag;
use ffdec_lib::flash::tags::place_object2_tag::PlaceObject2Tag;
use ffdec_lib::flash::tags::resolved_tag::ResolvedTag;
use ffdec_lib::graph::item_tokens::ItemTokens;

fn empty_swf() -> Swf {
    let mut data: Vec<u8> = Vec::new();
    data.extend_from_slice(b"FWS");
    data.push(10);
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(&[0x28, 0x45, 0xf1, 0x80]);
    data.extend_from_slice(&6144u16.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    // End tag.
    data.extend_from_slice(&[0, 0]);
    let file_size = u32::try_from(data.len()).unwrap();
    data[4..8].copy_from_slice(&file_size.to_le_bytes());
    Swf::from_bytes(&data).unwrap()
}

#[test]
#[expect(
    clippy::cognitive_complexity,
    reason = "table-driven validity asserts over both dialects"
)]
fn validity_and_reserved_tables() {
    assert!(is_valid_name(true, "foo", &[]));
    assert!(is_valid_name(true, "_x1", &[]));
    assert!(is_valid_name(true, "$x", &[]));
    assert!(is_valid_name(true, "café", &[]));
    assert!(!is_valid_name(true, "1x", &[]));
    assert!(!is_valid_name(true, "", &[]));
    assert!(!is_valid_name(true, "a b", &[]));
    // Reserved lists differ per dialect.
    assert!(!is_valid_name(true, "class", &[]));
    assert!(!is_valid_name(false, "class", &[]));
    assert!(!is_valid_name(true, "super", &[]));
    assert!(is_valid_name(false, "super", &[]));
    assert!(is_valid_name(true, "each", &[]));
    assert!(!is_valid_name(false, "each", &[]));
    // Exceptions win over reserved checks (Java order:
    // SAFE-prefix check first, then exceptions).
    assert!(is_valid_name(true, "class", &["class"]));
    // Trimmed reserved comparison (Java s.trim()).
    assert!(is_reserved_word(" class ", true));
    assert!(is_reserved_word("void", true));
    assert!(is_reserved_word2("native"));
    assert!(!is_reserved_word2("void")); // commented out upstream
    assert!(!is_reserved_word2("foo"));
    // Dotted and slash forms.
    assert!(is_valid_name_with_dot(true, "a.b_c.$d", &[]));
    assert!(!is_valid_name_with_dot(true, "a..b", &[]));
    assert!(!is_valid_name_with_dot(true, "a.1b", &[]));
    assert!(!is_valid_name_with_dot(true, "", &[]));
    // Java: the slash-path check only runs on the
    // pre-colon segment; without a colon the whole
    // string must be a plain valid name.
    assert!(!is_valid_name_with_slash("/a/b", &[]));
    assert!(!is_valid_name_with_slash("a//b", &[]));
    assert!(is_valid_name_with_slash("_root:x", &[]));
    assert!(is_valid_name_with_slash("a:b", &[]));
    assert!(!is_valid_name_with_slash("a:b.c", &[]));
    assert!(!is_valid_name_with_slash(":a", &[]));
    assert!(!is_valid_name_with_slash("", &[]));
}

#[test]
fn embed_dollar_hyphen_suggestions() {
    assert_eq!(
        suggest_embed_dollar_hyphen_replacement("foo$1a2B-123").as_deref(),
        Some("foo")
    );
    assert_eq!(
        suggest_embed_dollar_hyphen_replacement("foo$1a2B-123ByteArray").as_deref(),
        Some("foo_ByteArray")
    );
    assert_eq!(suggest_embed_dollar_hyphen_replacement("foo$"), None);
    assert_eq!(suggest_embed_dollar_hyphen_replacement("1foo$ab-1"), None);
    assert_eq!(suggest_embed_dollar_hyphen_replacement("foo$ab"), None);
    assert_eq!(suggest_embed_dollar_hyphen_replacement("foo$ab-"), None);
    assert_eq!(suggest_embed_dollar_hyphen_replacement("plain"), None);
    // Sequential assignment: suggestion first, then
    // numbered fallbacks; prefix+size last resort.
    let mut map: Vec<(String, String)> = Vec::new();
    let first = assign_deobfuscated_identifier("foo$ab-1", &map, "_SafeStr_");
    assert_eq!(first, "foo");
    map.push(("foo$ab-1".to_string(), first));
    let second = assign_deobfuscated_identifier("foo$cd-2", &map, "_SafeStr_");
    assert_eq!(second, "foo_2");
    let fallback = assign_deobfuscated_identifier("9bad", &map, "_SafeStr_");
    assert_eq!(fallback, "_SafeStr_1");
}

#[test]
fn escape_unescape_round_trips() {
    let swf = empty_swf();
    for original in [
        "plain",
        "a b",
        "§section",
        "tab\tname",
        "new\nline",
        "back\\slash",
        "ctrl\u{0001}x",
    ] {
        let escaped = escape_o_identifier(original);
        let wrapped = format!("§{escaped}§");
        assert_eq!(
            unescape_o_identifier(&swf, &wrapped),
            original,
            "{original:?}"
        );
    }
    // Run-length collapse over the same-char limit (20).
    let repeated = "a".repeat(25);
    let escaped = escape_o_identifier(&repeated);
    assert_eq!(escaped, "\\{25}a");
    assert_eq!(
        unescape_o_identifier(&swf, &format!("§{escaped}§")),
        repeated
    );
    // Non-paragraph text passes through untouched.
    assert_eq!(unescape_o_identifier(&swf, "plain"), "plain");
    assert_eq!(unescape_o_identifier(&swf, ""), "");
    // Replacement-map reverse lookup wins first.
    swf.put_obfuscated_identifier("9bad".to_string(), "_SafeStr_0".to_string());
    assert_eq!(unescape_o_identifier(&swf, "_SafeStr_0"), "9bad");
}

#[test]
fn print_identifier_at_shipped_defaults() {
    clear_cache();
    let swf = empty_swf();
    let mut used: HashSet<String> = HashSet::new();
    assert_eq!(print_identifier(None, &mut used, true, "foo", &[]), "foo");
    assert!(used.is_empty());
    assert_eq!(
        print_identifier(None, &mut used, true, "1bad", &[]),
        "§1bad§"
    );
    assert_eq!(
        print_identifier(None, &mut used, true, "class", &[]),
        "§class§"
    );
    assert_eq!(
        print_identifier(None, &mut used, true, "class", &["class"]),
        "class"
    );
    // Already-wrapped input is returned as-is.
    assert_eq!(print_identifier(None, &mut used, true, "§x§", &[]), "§x§");
    assert_eq!(print_identifier(None, &mut used, true, "", &[]), "");
    // Embed names resolve even with auto-deobfuscation off.
    let mut embed_used: HashSet<String> = HashSet::new();
    assert_eq!(
        print_identifier(None, &mut embed_used, true, "foo$ab12-34", &[]),
        "foo"
    );
    assert!(embed_used.contains("foo$ab12-34"));
    // AS2 embed names are not suggested (as3 gate).
    assert_eq!(
        print_identifier(None, &mut embed_used, false, "bar$ab12-34", &[]),
        "§bar$ab12-34§"
    );
    // SWF-backed map records the embed assignment.
    let mut swf_used: HashSet<String> = HashSet::new();
    assert_eq!(
        print_identifier(Some(&swf), &mut swf_used, true, "baz$00ff-7", &[]),
        "baz"
    );
    assert_eq!(
        swf.obfuscated_identifier("baz$00ff-7").as_deref(),
        Some("baz")
    );
}

#[test]
fn append_obfuscated_and_replacements_comment() {
    clear_cache();
    let swf = empty_swf();
    let mut used: HashSet<String> = HashSet::new();
    let mut tokens = ItemTokens::empty(true);
    append_obfuscated_identifier(Some(&swf), &mut used, "1bad", &mut tokens);
    assert_eq!(tokens.render_as3(), "§1bad§");
    // Embed name appends the stem and records the map.
    let mut tokens2 = ItemTokens::empty(true);
    append_obfuscated_identifier(Some(&swf), &mut used, "foo$ab-3", &mut tokens2);
    assert_eq!(tokens2.render_as3(), "foo");
    assert_eq!(
        swf.obfuscated_identifier("foo$ab-3").as_deref(),
        Some("foo")
    );
    // Shipped default (autoDeobfuscateIdentifiers
    // false): no replacements comment is written.
    let mut tokens3 = ItemTokens::empty(true);
    write_current_script_replacements(&mut tokens3, &used, &swf);
    assert_eq!(tokens3.render_as3(), "");
}

#[test]
fn foo_string_shape() {
    for first_upper in [true, false] {
        let generated = foo_string(first_upper, 10);
        assert!((3..10).contains(&generated.len()), "{generated}");
        let mut chars = generated.chars();
        let first = chars.next().expect("nonempty");
        if first_upper {
            assert!(first.is_uppercase(), "{generated}");
        } else {
            assert!(first.is_lowercase(), "{generated}");
        }
        if let Some(second) = chars.next() {
            assert!("aeiouy".contains(second), "{generated}");
        }
    }
}

#[test]
fn deobfuscate_name_type_number() {
    let mut deobfuscator = IdentifiersDeobfuscation::new();
    let mut names_map: HashMap<_, _> = HashMap::new();
    let first = deobfuscator
        .deobfuscate_name(DeobfuscateNameInputs {
            as3: true,
            text: "9lives",
            first_uppercase: false,
            usage_type: Some("instance"),
            names_map: &mut names_map,
            rename_type: RenameType::TypeNumber,
            selected: None,
        })
        .expect("invalid name renamed");
    assert_eq!(first, "instance_1");
    // Same invalid name resolves through the map.
    let again = deobfuscator
        .deobfuscate_name(DeobfuscateNameInputs {
            as3: true,
            text: "9lives",
            first_uppercase: false,
            usage_type: Some("instance"),
            names_map: &mut names_map,
            rename_type: RenameType::TypeNumber,
            selected: None,
        })
        .expect("cached rename");
    assert_eq!(again, "instance_1");
    // A different invalid name under the same usage
    // type increments the counter.
    let second = deobfuscator
        .deobfuscate_name(DeobfuscateNameInputs {
            as3: true,
            text: "8ball",
            first_uppercase: false,
            usage_type: Some("instance"),
            names_map: &mut names_map,
            rename_type: RenameType::TypeNumber,
            selected: None,
        })
        .expect("invalid name renamed");
    assert_eq!(second, "instance_2");
    // Valid names are left alone (Java null).
    assert_eq!(
        deobfuscator.deobfuscate_name(DeobfuscateNameInputs {
            as3: true,
            text: "fine",
            first_uppercase: false,
            usage_type: Some("instance"),
            names_map: &mut names_map,
            rename_type: RenameType::TypeNumber,
            selected: None,
        }),
        None
    );
    deobfuscator
        .all_variable_names_str
        .insert("instance_3".to_string());
    let third = deobfuscator
        .deobfuscate_name(DeobfuscateNameInputs {
            as3: true,
            text: "7up",
            first_uppercase: false,
            usage_type: Some("instance"),
            names_map: &mut names_map,
            rename_type: RenameType::TypeNumber,
            selected: None,
        })
        .expect("invalid name renamed");
    assert_eq!(third, "instance_4");
}

#[test]
fn deobfuscate_package_and_qualified_names() {
    let mut deobfuscator = IdentifiersDeobfuscation::new();
    let mut names_map: HashMap<_, _> = HashMap::new();
    // Invalid class part only.
    let qualified = deobfuscator
        .deobfuscate_name_with_package(
            true,
            "com.example.9Bad",
            &mut names_map,
            RenameType::TypeNumber,
            None,
        )
        .expect("renamed");
    assert_eq!(qualified, "com.example.class_1");
    // Invalid package part only.
    let qualified2 = deobfuscator
        .deobfuscate_name_with_package(
            true,
            "9com.example.Good",
            &mut names_map,
            RenameType::TypeNumber,
            None,
        )
        .expect("renamed");
    assert_eq!(qualified2, "package_1.example.Good");
    // Fully valid name: no change.
    assert_eq!(
        deobfuscator.deobfuscate_name_with_package(
            true,
            "com.example.Good",
            &mut names_map,
            RenameType::TypeNumber,
            None,
        ),
        None
    );
}

#[test]
fn deobfuscate_instance_names_walks_sprites() {
    let mut place = PlaceObject2Tag::new();
    place.place_flag_has_name = true;
    place.name = Some("9bad".to_string());
    place.character_id = 3;
    let mut sprite = DefineSpriteTag::new();
    sprite.sprite_id = 7;
    sprite.sub_tags = vec![ResolvedTag::PlaceObject2(place)];
    let mut tags = vec![ResolvedTag::DefineSprite(sprite)];
    let mut deobfuscator = IdentifiersDeobfuscation::new();
    let mut names_map: HashMap<_, _> = HashMap::new();
    deobfuscator.deobfuscate_instance_names(
        false,
        &mut names_map,
        RenameType::TypeNumber,
        &mut tags,
        None,
    );
    let ResolvedTag::DefineSprite(sprite) = &tags[0] else {
        panic!("sprite preserved");
    };
    let ResolvedTag::PlaceObject2(place) = &sprite.sub_tags[0] else {
        panic!("place preserved");
    };
    assert_eq!(place.name.as_deref(), Some("instance_1"));
    assert!(place.tag.is_modified());
}
