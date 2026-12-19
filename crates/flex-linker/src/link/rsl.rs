//! Dynamic-RSL link entries: the linker-owned handoff for
//! `-runtime-shared-library-path` with `-static-link-…=false`.
//!
//! Java counterparts: `Configuration.RslPathInfo` (`.swz` signed detection,
//! ordered URL/policy pairs), `PreLink.codegenCdRslList` /
//! `codegenRslInfoObject` (one `RSLData(url, policy, digest, type, signed,
//! verify, domain)` per URL in load order, skipped when
//! `getStaticLinkRsl()`), `Configuration.getRslExcludedLibraries` (dynamic
//! RSL SWCs are excluded from the link and loaded at runtime instead).
//!
//! Two outputs:
//!
//! * [`RslLink`] — one entry per RSL URL (load order: primary first,
//!   failovers after), built from
//!   [`flex_swc::digest::collect_all_rsl_links`] so signedness and digest
//!   joins stay in one place. Empty when statically linked.
//! * SWF bytes: [`rsl_abc_bytes`] builds the loader-frame placeholder ABC
//!   with the RSL URLs (+ digests) in the constant pool, so the emitted SWF
//!   observably carries the runtime load list (like the reference loader's
//!   `cdRsls` array) while staying a parseable minimal ABC.
//! * Link report: [`render_rsls_xml`] renders the `<rsls>` block; empty
//!   (static linkage) renders nothing, so reports without RSLs are
//!   byte-identical to before.

/// One runtime load entry for the SWF/link output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RslLink {
    /// SWC path as given on the command line / config file.
    pub swc: String,
    /// RSL URL the player fetches (primary first, failovers after).
    pub rsl_url: String,
    /// Policy-file URL aligned with the RSL URL (may be empty).
    pub policy_file_url: String,
    /// `.swz` signed flag (mirrors `RslPathInfo.isRslUrlSigned`).
    pub signed: bool,
    /// Catalog digest the player verifies against (`None` = digest-less,
    /// the `DigestsNotWritten` edge — the URL is still recorded).
    pub digest: Option<String>,
}

impl RslLink {
    #[must_use]
    pub fn from_digest(entry: &flex_swc::digest::RslLinkEntry) -> Self {
        Self {
            swc: entry.swc_path.clone(),
            rsl_url: entry.rsl_url.clone(),
            policy_file_url: entry.policy_file_url.clone(),
            signed: entry.signed,
            digest: entry.digest.clone(),
        }
    }

    /// Reference driver line fragment (`rsl-url (+signed) + digest-or-absent`).
    #[must_use]
    pub fn describe(&self) -> String {
        format!(
            "{} signed={} digest={}",
            self.rsl_url,
            self.signed,
            self.digest.as_deref().unwrap_or("absent")
        )
    }
}

/// Expand a whole [`flex_swc::digest::RslConfig`] into linker-owned per-URL
/// entries in load order. `static_link` yields an empty plan (all RSL SWCs
/// link statically, like `getRslPathInfo()` returning empty).
#[must_use]
pub fn rsl_links_for(
    config: &flex_swc::digest::RslConfig,
    catalog: Option<&flex_swc::types::SwcCatalog>,
) -> Vec<RslLink> {
    flex_swc::digest::collect_all_rsl_links(config, catalog)
        .iter()
        .map(RslLink::from_digest)
        .collect()
}

/// Loader-frame placeholder ABC carrying the RSL load list in its constant
/// pool (URLs, then present digests): a parseable minimal ABC (minor 16 /
/// major 46, no methods/traits) whose bytes observably contain the runtime
/// RSL list, mirroring the reference loader's `cdRsls` array.
#[must_use]
pub fn rsl_abc_bytes(links: &[RslLink]) -> Vec<u8> {
    use swf::avm2::types::{AbcFile, ConstantPool};
    let mut strings: Vec<String> = Vec::new();
    for link in links {
        if !strings.iter().any(|s| s == &link.rsl_url) {
            strings.push(link.rsl_url.clone());
        }
    }
    for link in links {
        if let Some(digest) = &link.digest
            && !strings.iter().any(|s| s == digest)
        {
            strings.push(digest.clone());
        }
    }
    let string_bytes: Vec<Vec<u8>> = strings.into_iter().map(String::into_bytes).collect();
    let abc = AbcFile {
        minor_version: 16,
        major_version: 46,
        constant_pool: ConstantPool {
            ints: vec![],
            uints: vec![],
            doubles: vec![],
            strings: string_bytes,
            namespaces: vec![],
            namespace_sets: vec![],
            multinames: vec![],
        },
        methods: vec![],
        metadata: vec![],
        instances: vec![],
        classes: vec![],
        scripts: vec![],
        method_bodies: vec![],
    };
    let mut buf = Vec::new();
    #[expect(clippy::expect_used, reason = "writing to a Vec cannot fail")]
    swf::avm2::write::Writer::new(&mut buf)
        .write(abc)
        .expect("RSL ABC must encode");
    buf
}

/// Render the `<rsls>` link-report block for `links` (`""` when empty, so
/// statically-linked reports are byte-identical to before). Built with
/// genco-xml items (FLEX-284) at report indent level 1.
#[must_use]
pub fn render_rsls_xml(links: &[RslLink]) -> String {
    use crate::link_report::{format_link_report_xml, indented_lines};
    use genco_xml::{Attribute, Element, EmptyElement, Tokens};

    if links.is_empty() {
        return String::new();
    }
    let mut children = Vec::new();
    for link in links {
        let signed = link.signed.to_string();
        let digest = link.digest.as_deref().unwrap_or("absent");
        children.push(EmptyElement::tokens(
            "rsl",
            &[
                Attribute {
                    name: "swc",
                    value: &link.swc,
                },
                Attribute {
                    name: "url",
                    value: &link.rsl_url,
                },
                Attribute {
                    name: "policy",
                    value: &link.policy_file_url,
                },
                Attribute {
                    name: "signed",
                    value: &signed,
                },
                Attribute {
                    name: "digest",
                    value: digest,
                },
            ],
        ));
    }
    let mut tokens = Tokens::new();
    tokens.indent();
    tokens.append(Element::tokens("rsls", &[], &indented_lines(children)));
    format_link_report_xml(&tokens)
}

/// Splice an `<rsls>` block into a rendered link report (before the closing
/// `</report>`). `""` passthrough when `rsls_xml` is empty.
#[must_use]
pub fn splice_rsls_into_report(report_xml: &str, rsls_xml: &str) -> String {
    if rsls_xml.is_empty() {
        return report_xml.to_string();
    }
    if let Some(at) = report_xml.rfind("</report>") {
        let mut out = String::with_capacity(report_xml.len() + rsls_xml.len());
        out.push_str(&report_xml[..at]);
        out.push_str(rsls_xml);
        out.push_str(&report_xml[at..]);
        out
    } else {
        format!("{report_xml}{rsls_xml}")
    }
}

/// Append `extra` ABC's pool strings (URLs/digests) to `merged`:
/// the strings are unreferenced by any code, so the merge GC drops
/// them — the reference keeps them via the generated loader's cdRsls
/// array. Appending at the pool end leaves every existing index valid.
/// Falls back to `merged` unchanged on any parse/encode failure.
#[must_use]
pub fn append_pool_strings(merged: &[u8], extra: &[u8]) -> Vec<u8> {
    let Ok(mut file) = swf::avm2::read::Reader::new(merged).read() else {
        return merged.to_vec();
    };
    let Ok(extra_file) = swf::avm2::read::Reader::new(extra).read() else {
        return merged.to_vec();
    };
    for string in &extra_file.constant_pool.strings {
        if !file.constant_pool.strings.contains(string) {
            file.constant_pool.strings.push(string.clone());
        }
    }
    let mut buf = Vec::new();
    if swf::avm2::write::Writer::new(&mut buf).write(file).is_err() {
        return merged.to_vec();
    }
    buf
}
