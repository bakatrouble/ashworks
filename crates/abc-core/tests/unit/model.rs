//! Unified model tests: typed decode, semantic
//! decode->encode->decode equality, spans.

use ash_abc_core::constant_pool::{C_PACKAGE_NS, C_QNAME};
use ash_abc_core::model::{Abc, MultinameIdx, StringIdx};
use ash_abc_core::reader::Writer;

fn tiny_abc() -> Vec<u8> {
    let mut w = Writer::new();
    w.write_u16(16);
    w.write_u16(46);
    w.write_u30(0);
    w.write_u30(0);
    w.write_u30(0);
    w.write_u30(2);
    w.write_u30(3);
    w.write_bytes(b"Foo");
    w.write_u30(2);
    w.write_u8(C_PACKAGE_NS);
    w.write_u30(1);
    w.write_u30(0);
    w.write_u30(2);
    w.write_u8(C_QNAME);
    w.write_u30(1);
    w.write_u30(1);
    w.write_u30(1);
    w.write_u30(0);
    w.write_u30(0);
    w.write_u30(0);
    w.write_u8(0);
    w.write_u30(0);
    w.write_u30(0);
    w.write_u30(1);
    w.write_u30(0);
    w.write_u30(0);
    w.write_u30(1);
    w.write_u30(0);
    w.write_u30(1);
    w.write_u30(1);
    w.write_u30(0);
    w.write_u30(0);
    w.write_u30(1);
    w.write_u8(0x47);
    w.write_u30(0);
    w.write_u30(0);
    w.into_bytes()
}

#[test]
fn tiny_model_decodes_typed() {
    let bytes = tiny_abc();
    let abc = Abc::decode(&bytes).expect("decode");
    assert_eq!((abc.minor, abc.major), (16, 46));
    assert_eq!(abc.counts().methods, 1);
    assert_eq!(abc.counts().scripts, 1);
    assert_eq!(abc.counts().bodies, 1);
    assert_eq!(abc.methods[0].return_type, MultinameIdx::ZERO);
    assert_eq!(abc.methods[0].name, StringIdx::ZERO);
    assert_eq!(abc.scripts[0].traits.len(), 0);
    assert_eq!(abc.bodies[0].code, vec![0x47]);
    assert_eq!(
        abc.pool.multiname(MultinameIdx(1)),
        Some(&ash_abc_core::Multiname::QName { ns: 1, name: 1 })
    );
}

#[test]
fn semantic_round_trip_equal() {
    let bytes = tiny_abc();
    let first = Abc::decode(&bytes).expect("decode");
    let encoded = ash_abc_core::model::encode(&first).expect("encode");
    let second = Abc::decode(&encoded).expect("re-decode");
    assert_eq!(first, second);
    // Canonical tiny input also re-encodes byte-identically.
    assert_eq!(encoded, bytes);
    let rt = Abc::round_trip(&bytes).expect("round trip");
    assert_eq!(rt, first);
}

#[test]
fn spans_cover_sections_and_body() {
    let bytes = tiny_abc();
    let (abc, spans) = ash_abc_core::model::decode_with_spans(&bytes).expect("decode");
    assert_eq!(abc.bodies.len(), 1);
    let names: Vec<&str> = spans.sections.iter().map(|(n, _, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "pool",
            "methods",
            "metadata",
            "instances",
            "classes",
            "scripts",
            "bodies"
        ]
    );
    let body = spans.bodies[0];
    assert_eq!(body.code_len, 1);
    assert_eq!(
        &bytes[body.code_offset..body.code_offset + body.code_len],
        &[0x47]
    );
    assert_eq!(body.offset + body.total_len, bytes.len());
}

#[test]
fn truncated_and_trailing_error() {
    let mut bytes = tiny_abc();
    bytes.truncate(bytes.len() - 3);
    assert!(Abc::decode(&bytes).is_err());
    let mut trailing = tiny_abc();
    trailing.push(0);
    assert!(Abc::decode(&trailing).is_err());
}

#[test]
fn skim_counts_matches_decode() {
    let bytes = tiny_abc();
    let skim = Abc::skim_counts(&bytes).expect("skim");
    assert_eq!(skim, Abc::decode(&bytes).expect("decode").counts());
}

/// Semantic round trip over every real ABC payload in the bin
/// SDK SWCs (proof): decode -> encode -> decode equal
/// for each payload. Skips when no SDK is configured/found.
#[test]
#[expect(
    clippy::cognitive_complexity,
    reason = "single corpus walk over SDK SWC trees"
)]
fn real_sdk_payloads_semantic_round_trip() {
    let flex_home = std::env::var("FLEX_HOME").unwrap_or_default();
    let mut roots: Vec<std::path::PathBuf> = Vec::new();
    if !flex_home.is_empty() {
        roots.push(std::path::PathBuf::from(&flex_home).join("frameworks/libs"));
    }
    if let Ok(home) = std::env::var("HOME") {
        roots.push(
            std::path::PathBuf::from(home)
                .join("Applications/apache-flex-sdk-4.16.1-bin/frameworks/libs"),
        );
    }
    let mut swcs: Vec<std::path::PathBuf> = Vec::new();
    for libs in &roots {
        if !libs.is_dir() {
            continue;
        }
        let mut stack = vec![libs.clone()];
        while let Some(dir) = stack.pop() {
            let mut entries: Vec<_> = std::fs::read_dir(&dir)
                .map_or_else(|_| Vec::new(), |rd| rd.filter_map(Result::ok).collect());
            entries.sort_by_key(std::fs::DirEntry::path);
            for entry in entries {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().and_then(|e| e.to_str()) == Some("swc") {
                    swcs.push(path);
                }
            }
        }
        if !swcs.is_empty() {
            break;
        }
    }
    if swcs.is_empty() {
        eprintln!("SKIP real_sdk_payloads_semantic_round_trip: no bin SDK SWCs found");
        return;
    }
    let mut payloads_checked = 0usize;
    let mut failures: Vec<String> = Vec::new();
    for swc in &swcs {
        let Ok(payloads) = crate::merge_support::swc_abcs(swc) else {
            continue;
        };
        for (i, payload) in payloads.iter().enumerate() {
            payloads_checked += 1;
            if let Err(e) = Abc::round_trip(payload)
                && failures.len() < 10
            {
                failures.push(format!("{} payload {i}: {e}", swc.display()));
            }
        }
    }
    assert!(
        payloads_checked > 1000,
        "expected a real corpus, got {payloads_checked} payloads"
    );
    assert!(
        failures.is_empty(),
        "round-trip failures:\n{}",
        failures.join("\n")
    );
}
