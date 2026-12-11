//! Post-link ABC merge tests.
use flex_linker::link::{minimal_abc_bytes, LinkConfig, LinkUnit, PostLink};
use flex_linker::postlink::AbcMergePostLink;
use std::collections::HashSet;

fn two_unit_swf() -> Vec<u8> {
    let a = LinkUnit::new("A", &["A"], minimal_abc_bytes(), false);
    let m = LinkUnit::new("Main", &["Main"], minimal_abc_bytes(), true);
    flex_linker::link::link(&[a, m], &LinkConfig::default(), None, &HashSet::new(), None).unwrap()
}

fn doabc2s(bytes: &[u8]) -> Vec<(String, u32, usize)> {
    let buf = swf::decompress_swf(bytes).unwrap();
    let movie = swf::parse_swf(&buf).unwrap();
    movie
        .tags
        .iter()
        .filter_map(|t| match t {
            swf::Tag::DoAbc2(d) => Some((
                d.name.to_string_lossy(swf::UTF_8),
                d.flags.bits(),
                d.data.len(),
            )),
            _ => None,
        })
        .collect()
}

#[test]
fn optimize_merges_one_frame_into_frame1() {
    let bytes = two_unit_swf();
    assert_eq!(doabc2s(&bytes).len(), 2);
    let mut merged = bytes.clone();
    AbcMergePostLink::default().run(&mut merged);
    // One lazy `frame1` blob; the SWF still parses.
    assert_eq!(doabc2s(&merged).len(), 1, "expected a single merged DoABC2");
    let (name, flags, _) = &doabc2s(&merged)[0];
    assert_eq!(name, "frame1");
    assert_eq!(*flags, swf::DoAbc2Flag::LAZY_INITIALIZE.bits());
    let buf = swf::decompress_swf(&merged[..]).unwrap();
    swf::parse_swf(&buf).unwrap();
    // Tag order: the merged blob sits where the first DoABC2 was.
    let names: Vec<String> = swf::parse_swf(&buf)
        .unwrap()
        .tags
        .iter()
        .map(flex_swf::roundtrip::tag_name)
        .collect();
    let abc_pos = names.iter().position(|n| n == "DoAbc2").unwrap();
    // `MovieEncoder` order: merged blob, then `SymbolClass`, then frame end.
    assert_eq!(names[abc_pos + 1], "SymbolClass");
    assert_eq!(names[abc_pos + 2], "ShowFrame");
}

#[test]
fn no_optimize_keeps_names() {
    let bytes = two_unit_swf();
    let mut out = bytes.clone();
    AbcMergePostLink {
        optimize: false,
        ..Default::default()
    }
    .run(&mut out);
    let names: Vec<String> = doabc2s(&out).iter().map(|(n, _, _)| n.clone()).collect();
    assert_eq!(names, vec!["A".to_string(), "Main".to_string()]);
    let buf = swf::decompress_swf(&out[..]).unwrap();
    swf::parse_swf(&buf).unwrap();
}

#[test]
fn unparseable_bytes_pass_through() {
    let mut bytes = b"not a swf".to_vec();
    AbcMergePostLink::default().run(&mut bytes);
    assert_eq!(bytes, b"not a swf");
}
