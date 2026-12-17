//! `METADATA-DATE-SIZE` synthetic tests: a live `Metadata` (tag 77)
//! payload whose single `<dc:date>` is in MEDIUM-US form excuses a
//! stored size that differs only by the other MEDIUM day width
//! (`Jan 1, 1970` 11 chars vs `Dec 17, 2026` 12 chars); any other
//! delta, date shape, or multi-date payload still diverges. Gap:
//! `ls-v-mx-debug-00` (FLEX-129) — the port stamps the reproducible
//! epoch (FLEX-8) while the reference stamps the bless-day wall
//! clock, so the raw tag-size compare flipped on the ambient
//! `SOURCE_DATE_EPOCH` day width.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::path::PathBuf;

use super::areas::CaseInput;
use super::link::SizeMode;
use super::runner::compare_tag_list;
use super::tags::{TagSeq, TagTable, parse_tags};

/// Metadata payload in the SDK template shape with the given
/// `<dc:date>` text and the trailing NUL the encoders write.
fn metadata_payload(date: &str) -> Vec<u8> {
    format!(
        "<rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'><rdf:Description rdf:about='' xmlns:dc='http://purl.org/dc/elements/1.1'><dc:format>application/x-shockwave-flash</dc:format><dc:title>Apache Flex Application</dc:title><dc:description>http://flex.apache.org/</dc:description><dc:publisher>Apache Software Foundation</dc:publisher><dc:creator>Apache Software Foundation</dc:creator><dc:language>en_US</dc:language><dc:date>{date}</dc:date></rdf:Description></rdf:RDF>\0"
    )
    .into_bytes()
}

fn fws(tags: &[(u16, &[u8])]) -> Vec<u8> {
    let mut body = vec![0x00u8, 0x00, 0x0c, 0x00, 0x00];
    for &(code, payload) in tags {
        let hdr = (code << 6) | 0x3f;
        body.extend_from_slice(&hdr.to_le_bytes());
        body.extend_from_slice(
            &u32::try_from(payload.len())
                .expect("tag fits u32")
                .to_le_bytes(),
        );
        body.extend_from_slice(payload);
    }
    body.extend_from_slice(&0u16.to_le_bytes());
    let mut swf = b"FWS".to_vec();
    swf.push(9);
    swf.extend_from_slice(
        &u32::try_from(body.len())
            .expect("swf fits u32")
            .checked_add(8)
            .expect("swf fits u32")
            .to_le_bytes(),
    );
    swf.extend_from_slice(&body);
    swf
}

fn live(swf: &[u8], table: TagTable) -> Vec<(String, u64)> {
    match parse_tags(swf, table) {
        TagSeq::Tags(tags) => tags,
        TagSeq::Kind(kind) => panic!("expected tags, got kind {kind}"),
    }
}

fn case(table: TagTable, tags: Vec<(String, Option<u64>)>) -> CaseInput {
    CaseInput {
        area: "link-swc",
        id: "synthetic-metadata-date".to_string(),
        dir: PathBuf::new(),
        cmd: Vec::new(),
        exit: 0,
        stdout_exp: String::new(),
        stderr_exp: String::new(),
        link_sha: None,
        dump_sha: None,
        tags,
        swf_abc_sha256: None,
        swf_volatile: false,
        names_only: false,
        table,
        swc_entries: Vec::new(),
        swc_volatile: false,
        catalog_sha: None,
        swc_masked: std::collections::BTreeMap::new(),
        inject_lr_output: false,
        size_mode: SizeMode::Keep,
        debug_sizes_on_volatile: false,
        catalog_scripts_sorted: false,
    }
}

fn tag(name: &str, size: u64) -> (String, Option<u64>) {
    (name.to_string(), Some(size))
}

#[test]
fn metadata_epoch_date_width_excused_compact_name() {
    // Link-swc table names tag 77 `EnableDebugger`; live epoch date
    // (11 chars) vs blessed two-digit-day Java date (12): +1.
    let payload = metadata_payload("Jan 1, 1970");
    let swf = fws(&[(77, &payload)]);
    let c = case(
        TagTable::Css,
        vec![
            tag("EnableDebugger", payload.len() as u64 + 1),
            tag("End", 0),
        ],
    );
    assert!(
        compare_tag_list(&c, &live(&swf, TagTable::Css), false, Some(&swf)).is_none(),
        "one-char MEDIUM date width must be excused"
    );
}

#[test]
fn metadata_epoch_date_width_excused_descriptive_name() {
    // Reverse direction: live two-digit day (12) vs blessed
    // one-digit day (11): -1, under the descriptive `Metadata` name.
    let payload = metadata_payload("Nov 14, 2023");
    let swf = fws(&[(77, &payload)]);
    let c = case(
        TagTable::Mxml,
        vec![tag("Metadata", payload.len() as u64 - 1), tag("End", 0)],
    );
    assert!(
        compare_tag_list(&c, &live(&swf, TagTable::Mxml), false, Some(&swf)).is_none(),
        "reverse MEDIUM date width must be excused"
    );
}

#[test]
fn metadata_date_wrong_width_still_diverges() {
    let payload = metadata_payload("Jan 1, 1970");
    let swf = fws(&[(77, &payload)]);
    let c = case(
        TagTable::Css,
        vec![
            tag("EnableDebugger", payload.len() as u64 + 2),
            tag("End", 0),
        ],
    );
    let out =
        compare_tag_list(&c, &live(&swf, TagTable::Css), false, Some(&swf)).expect("must diverge");
    assert_eq!(out.kind.as_deref(), Some("size"));
}

#[test]
fn metadata_non_medium_date_still_diverges() {
    // ISO-shaped date text is not a volatile MEDIUM stamp.
    let payload = metadata_payload("1970-01-01");
    let swf = fws(&[(77, &payload)]);
    let c = case(
        TagTable::Css,
        vec![
            tag("EnableDebugger", payload.len() as u64 - 1),
            tag("End", 0),
        ],
    );
    let out =
        compare_tag_list(&c, &live(&swf, TagTable::Css), false, Some(&swf)).expect("must diverge");
    assert_eq!(out.kind.as_deref(), Some("size"));
}
