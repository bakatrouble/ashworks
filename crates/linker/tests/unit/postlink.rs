//! Post-link ABC merge tests.
use flex_linker::link::{LinkConfig, LinkUnit, PostLink, minimal_abc_bytes};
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
    // Relative layout: merged blob before SymbolClass before frame end.
    let sym_pos = names.iter().position(|n| n == "SymbolClass").unwrap();
    let show_pos = names.iter().position(|n| n == "ShowFrame").unwrap();
    assert!(abc_pos < sym_pos && sym_pos < show_pos, "{names:?}");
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
fn console_optimize_merges_to_single_abc() {
    // `PostLink.run(ConsoleApplication)` optimize path: the whole
    // list merges into one ABC (`PostLink.java:73-76,689-690`).
    let abcs = vec![minimal_abc_bytes(), minimal_abc_bytes()];
    let out = AbcMergePostLink::default().run_console_abcs(abcs);
    assert_eq!(out.len(), 1, "console optimize merges to one ABC");
    // Still a well-formed ABC header (minor 16 / major 46).
    assert_eq!(&out[0][..4], &[16, 0, 46, 0]);
}

#[test]
fn console_no_optimize_keeps_list_shape() {
    // No-optimize: per-ABC re-encode in place, count preserved
    // (`PostLink.java:78-88`).
    let abcs = vec![minimal_abc_bytes(), minimal_abc_bytes()];
    let out = AbcMergePostLink {
        optimize: false,
        ..Default::default()
    }
    .run_console_abcs(abcs);
    assert_eq!(out.len(), 2);
    for abc in &out {
        assert_eq!(&abc[..4], &[16, 0, 46, 0]);
    }
}

#[test]
fn console_merge_failures_pass_through() {
    // Unparseable ABCs: merge fails (`skipFrame`), list untouched.
    let garbage = vec![b"not an abc".to_vec(), b"also not".to_vec()];
    let out = AbcMergePostLink::default().run_console_abcs(garbage.clone());
    assert_eq!(out, garbage);
    let out = AbcMergePostLink {
        optimize: false,
        ..Default::default()
    }
    .run_console_abcs(garbage.clone());
    assert_eq!(out, garbage);
    assert!(
        AbcMergePostLink::default()
            .run_console_abcs(Vec::new())
            .is_empty()
    );
}

#[test]
fn unparseable_bytes_pass_through() {
    // Retained exact equality: input we cannot parse is preserved
    // untouched (no re-encode) — that preservation is the contract.
    for input in [&b"not a swf"[..], b"", b"FWS", b"CWS\xff\xff"] {
        let mut bytes = input.to_vec();
        AbcMergePostLink::default().run(&mut bytes);
        assert_eq!(bytes, input, "unparseable input preserved");
    }
    // Negative companion: parseable input is rewritten by the merge.
    let original = two_unit_swf();
    let mut merged = original.clone();
    AbcMergePostLink::default().run(&mut merged);
    assert_ne!(merged, original);
}
