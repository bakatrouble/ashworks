// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-93 tests: `DottedChain` printable forms
//! (parsePrintable/toPrintableString/toFilePath)
//! and `TypeItem.appendTo` printable escaping.

use std::collections::HashSet;

use ffdec_lib::flash::swf::Swf;

#[expect(clippy::unwrap_used, reason = "test fixture sizes are tiny")]
fn empty_swf() -> Swf {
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
    Swf::from_bytes(&data).unwrap()
}

#[test]
fn dotted_chain_printable_forms() {
    use ffdec_lib::flash::helpers::graph_text_writer::GraphTextWriter;
    use ffdec_lib::graph::dotted_chain::DottedChain;
    use ffdec_lib::graph::graph_target_item::GraphTargetItem;
    use ffdec_lib::graph::model::local_data::LocalData;
    use ffdec_lib::graph::type_item::TypeItem;

    let swf = empty_swf();
    swf.put_obfuscated_identifier("9bad".to_string(), "_SafeStr_0".to_string());
    // parsePrintable resolves through the SWF map,
    // then paragraph unescaping.
    let parsed = DottedChain::parse_printable(&swf, Some("_SafeStr_0"));
    assert_eq!(parsed.parts()[0].name, "9bad");
    let parsed_paragraph = DottedChain::parse_printable(&swf, Some("§foo bar§"));
    assert_eq!(parsed_paragraph.parts()[0].name, "foo bar");
    assert!(DottedChain::parse_printable(&swf, None).parts().is_empty());
    assert!(DottedChain::parse_printable(&swf, Some("")).is_top_level());

    let mut used: HashSet<String> = HashSet::new();
    let chain = DottedChain::from_parts(&["com", "9bad"]);
    assert_eq!(
        chain.to_printable_string(&mut used, None, true),
        "com.§9bad§"
    );
    let star = DottedChain::from_parts(&["a", "*"]);
    assert_eq!(star.to_printable_string(&mut used, None, true), "a.*");
    assert_eq!(chain.to_file_path(None), "com/§9bad§");

    // TypeItem: last part only unless fully qualified.
    let type_item = TypeItem::from_chain(DottedChain::from_parts(&["com", "9bad"]));
    let mut writer = GraphTextWriter::new();
    type_item.append_to(&mut writer, &LocalData::empty());
    assert_eq!(writer.as_str(), "§9bad§");
    let mut local_data = LocalData::empty();
    local_data
        .fully_qualified_names
        .push(DottedChain::parse_with_suffix(Some("9bad")));
    let mut writer2 = GraphTextWriter::new();
    type_item.append_to(&mut writer2, &local_data);
    assert_eq!(writer2.as_str(), "com.§9bad§");
}
