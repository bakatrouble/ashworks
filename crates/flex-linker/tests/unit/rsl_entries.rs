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
    // Loader placeholder shape: ABC header, parseable.
    assert_eq!(&bytes[..4], &[16, 0, 46, 0]);
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("http://x/framework.swf"), "RSL URL in ABC");
    assert!(text.contains("http://x/signed.swz"), "signed URL in ABC");
    assert!(text.contains("unsigned-digest"), "digest in ABC");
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
    // Empty block: byte-identical passthrough.
    assert_eq!(splice_rsls_into_report(report, ""), report);
    let spliced = splice_rsls_into_report(report, &render_rsls_xml(&sample_links()));
    assert!(spliced.contains("<rsls>"), "{spliced}");
    assert!(spliced.ends_with("</report>\n"), "{spliced}");
    assert!(spliced.find("<rsls>").unwrap() < spliced.rfind("</report>").unwrap());
}
