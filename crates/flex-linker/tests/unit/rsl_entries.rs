//! Dynamic-RSL link entries: `RslLink` data, loader ABC bytes, and the
//! `<rsls>` link-report block.

use flex_linker::{RslLink, render_rsls_xml, rsl_abc_bytes, splice_rsls_into_report};

fn sample_links() -> Vec<RslLink> {
    vec![
        RslLink {
            swc: "libs/framework.swc".to_string(),
            rsl_url: "http://x/framework.swf".to_string(),
            policy_file_url: String::new(),
            signed: false,
            digest: Some("unsigned-digest".to_string()),
        },
        RslLink {
            swc: "libs/signed.swc".to_string(),
            rsl_url: "http://x/signed.swz".to_string(),
            policy_file_url: "http://x/crossdomain.xml".to_string(),
            signed: true,
            digest: None,
        },
    ]
}

#[test]
fn describe_matches_driver_line_shape() {
    let links = sample_links();
    assert!(links[0].describe().contains("signed=false"));
    assert!(links[0].describe().contains("digest=unsigned-digest"));
    assert!(links[1].describe().contains("digest=absent"));
}

#[test]
fn loader_abc_carries_rsl_urls_and_parses() {
    let links = sample_links();
    let bytes = rsl_abc_bytes(&links);
    // Retained exact header: ABC wire format minor=16, major=46 (LE u16s).
    assert_eq!(&bytes[..4], &[16, 0, 46, 0]);
    // Decode-back: the ABC parses and its string pool carries the
    // RSL URLs/digest (not a byte-substring coincidence).
    let abc = swf::avm2::read::Reader::new(&bytes)
        .read()
        .expect("loader ABC parses");
    assert_eq!((abc.minor_version, abc.major_version), (16, 46));
    let strings: Vec<String> = abc
        .constant_pool
        .strings
        .iter()
        .map(|s| String::from_utf8_lossy(s).into_owned())
        .collect();
    for want in [
        "http://x/framework.swf",
        "http://x/signed.swz",
        "unsigned-digest",
    ] {
        assert!(
            strings.iter().any(|s| s == want),
            "{want} in string pool {strings:?}"
        );
    }
    // Negative: policy URL is not a pool string; empty links parse empty.
    assert!(
        !strings.iter().any(|s| s == "http://x/crossdomain.xml"),
        "{strings:?}"
    );
    let empty = swf::avm2::read::Reader::new(&rsl_abc_bytes(&[]))
        .read()
        .expect("empty loader ABC parses");
    assert!(empty.constant_pool.strings.is_empty());
}

#[test]
fn rsls_xml_block_only_when_dynamic() {
    assert_eq!(render_rsls_xml(&[]), "");
    let xml = render_rsls_xml(&sample_links());
    assert!(xml.contains("<rsls>"), "{xml}");
    assert!(xml.contains("url=\"http://x/framework.swf\""), "{xml}");
    assert!(xml.contains("signed=\"true\""), "{xml}");
    assert!(xml.contains("digest=\"absent\""), "{xml}");
    // Escaping for XML-hostile URLs.
    let tricky = vec![RslLink {
        swc: "a&b.swc".to_string(),
        rsl_url: "http://x/a.swf?c=1&d=2".to_string(),
        policy_file_url: String::new(),
        signed: false,
        digest: None,
    }];
    let xml = render_rsls_xml(&tricky);
    assert!(xml.contains("&amp;"), "{xml}");
}

#[test]
fn splice_inserts_block_before_report_close() {
    let report =
        "<report>\n  <scripts>\n  </scripts>\n  <external-defs>\n  </external-defs>\n</report>\n";
    // Empty block: input preserved untouched (passthrough contract).
    assert_eq!(splice_rsls_into_report(report, ""), report);
    let spliced = splice_rsls_into_report(report, &render_rsls_xml(&sample_links()));
    assert!(spliced.contains("<rsls>"), "{spliced}");
    assert!(spliced.ends_with("</report>\n"), "{spliced}");
    assert!(spliced.find("<rsls>").unwrap() < spliced.rfind("</report>").unwrap());
}
