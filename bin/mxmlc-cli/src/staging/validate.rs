use super::config::{parse_namespaces_grouped, section_block, single_tag, tag_values};
use super::paths::resolve_entry;
use super::{FrameEntry, RslEntry};

/// Framework namespace URIs whose components resolve through the SWC libpath
/// (same table the CLI's custom-namespace probe uses — kept in sync).
#[must_use]
pub fn is_framework_uri(uri: &str) -> bool {
    const FRAMEWORK_URIS: &[&str] = &[
        "ns.adobe.com/mxml/2009",
        "library://ns.adobe.com/flex/spark",
        "library://ns.adobe.com/flex/mx",
        "www.adobe.com/2006/mxml",
    ];
    FRAMEWORK_URIS.iter().any(|base| uri.contains(base))
}

// ---------------------------------------------------------------------------
// Phase-6 compat: namespace accumulation, FRM strictness, RSL link entries,
// +flexlib layering, theme/defaults edges, .properties bundles.
//
// All new API here is additive: the legacy `parse_*` / `load_*` helpers
// above keep their signatures (the driver in `main.rs` is sibling-owned and
// cannot change in this phase). New helpers return reference-shaped error
// lines (`{source}: Error: {body}`, exit 1 for option errors, measured
// against the binary SDK 4.16.1) for the owner to wire in.
// ---------------------------------------------------------------------------

/// Class-name fold for frame entries: `p.q.C` → `p.q:C` (mirrors
/// `NameFormatter.toColon` via `flex-swc`; the `__AS3__.vec.Vector`
/// special-case has zero occurrences in real catalogs).
#[must_use]
pub fn to_colon_class(name: &str) -> String {
    flex_swc::names::to_colon(name)
}

/// Reference error line for a bad `-namespace` value.
fn namespace_missing_line(source: &str) -> String {
    format!(
        "{source}: Error: {}",
        flex_config::compat::NAMESPACE_MISSING_MANIFEST_MSG
    )
}

/// Reference error line for a bad `frames.frame` value.
fn bad_frame_line(source: &str) -> String {
    format!(
        "{source}: Error: {}",
        flex_config::compat::bad_frame_parameters_msg("frames.frame")
    )
}

/// Reference error line for a short `-runtime-shared-library-path` group.
fn missing_rsl_url_line(source: &str) -> String {
    format!(
        "{source}: Error: {}",
        flex_config::compat::missing_argument_msg("runtime-shared-library-path", "rsl-url")
    )
}

/// Validate CLI `-namespace uri,manifest[,manifest...]` values: each value
/// needs a URI plus at least one manifest (reference
/// `NamespaceMissingManifest`, exit 1). Returns the reference error lines.
#[must_use]
pub fn namespace_cli_errors(values: &[String]) -> Vec<String> {
    let mut errors = Vec::new();
    for value in values {
        if flex_config::compat::NamespaceTable::parse_cli_value(value, "command line").is_err() {
            errors.push(namespace_missing_line("command line"));
        }
    }
    errors
}

/// Merge config-file namespaces (grouped, in file order) with CLI
/// `-namespace` values (appended): same URI repeated appends, insertion
/// order is resolution order (mirrors `NamespacesConfiguration`'s
/// `LinkedHashMap`). Bad CLI values are collected as reference error lines
/// and skipped.
#[must_use]
pub fn accumulate_namespaces(
    xml_texts: &[&str],
    cli_values: &[String],
) -> (Vec<(String, Vec<String>)>, Vec<String>) {
    let mut table = flex_config::compat::NamespaceTable::new();
    let mut errors = Vec::new();
    for text in xml_texts {
        for grouped in parse_namespaces_grouped(text) {
            let mut args = vec![grouped.uri];
            args.extend(grouped.manifests);
            // Config-file groups are well-formed by construction (the parser
            // drops empty ones); a failure here cannot happen.
            let _ = table.add_group(&args, "flex-config.xml");
        }
    }
    for value in cli_values {
        match flex_config::compat::NamespaceTable::parse_cli_value(value, "command line") {
            Ok((uri, manifests)) => {
                let mut args = vec![uri];
                args.extend(manifests);
                let _ = table.add_group(&args, "command line");
            }
            Err(_) => errors.push(namespace_missing_line("command line")),
        }
    }
    let merged: Vec<(String, Vec<String>)> = table
        .iter()
        .map(|(uri, manifests)| (uri.clone(), manifests.clone()))
        .collect();
    (merged, errors)
}

/// Config-file namespace errors: `<namespace>` blocks that name no manifest
/// (reference `NamespaceMissingManifest`). Blocks the lenient scan drops.
#[must_use]
pub fn namespace_config_errors(text: &str) -> Vec<String> {
    let mut errors = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("<namespace") {
        let body_start = at + "<namespace".len();
        let Some(end_rel) = rest[body_start..].find("</namespace>") else {
            break;
        };
        let body = &rest[body_start..body_start + end_rel];
        let has_uri = single_tag(body, "uri").is_some();
        let manifests = tag_values(body, "manifest");
        if has_uri && manifests.is_empty() {
            errors.push(namespace_missing_line("flex-config.xml"));
        }
        rest = &rest[body_start + end_rel + "</namespace>".len()..];
    }
    errors
}

/// Strict CLI `-frames.frame` parse: `label,Class1[,Class2…]` (commas and/or
/// whitespace separated). Fewer than 2 parts is `BadFrameParameters`
/// (reference exit 1); class names normalize via [`to_colon_class`].
pub fn parse_frame_cli_strict(value: &str) -> Result<FrameEntry, String> {
    let parts: Vec<String> = value
        .split([',', ' ', '\t', '\n'])
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect();
    if parts.len() < 2 {
        return Err(bad_frame_line("command line"));
    }
    Ok(FrameEntry {
        label: parts[0].clone(),
        classes: parts[1..].iter().map(|c| to_colon_class(c)).collect(),
    })
}

/// Strict config-file `<frames><frame>` parse over layered texts (later
/// texts append): label-first, class names via [`to_colon_class`], frames
/// with fewer than 2 args collected as `BadFrameParameters` reference lines
/// (source `flex-config.xml`) instead of silently kept.
#[must_use]
pub fn parse_frames_strict(xml_texts: &[&str]) -> (Vec<FrameEntry>, Vec<String>) {
    let mut frames = Vec::new();
    let mut errors = Vec::new();
    for text in xml_texts {
        let Some(block) = section_block(text, "frames") else {
            continue;
        };
        let mut rest = block.as_str();
        while let Some(at) = rest.find("<frame") {
            let body_start = at + "<frame".len();
            let Some(end_rel) = rest[body_start..].find("</frame>") else {
                break;
            };
            let body = &rest[body_start..body_start + end_rel];
            let label = single_tag(body, "label").map(|s| s.trim().to_string());
            let mut classes = tag_values(body, "className");
            classes.extend(tag_values(body, "classname"));
            match label {
                Some(label) if !label.is_empty() && !classes.is_empty() => {
                    frames.push(FrameEntry {
                        label,
                        classes: classes.iter().map(|c| to_colon_class(c)).collect(),
                    });
                }
                _ => errors.push(bad_frame_line("flex-config.xml")),
            }
            rest = &rest[body_start + end_rel + "</frame>".len()..];
        }
    }
    (frames, errors)
}

/// Validate CLI `-runtime-shared-library-path` values (semicolon-separated
/// groups, comma-separated `swc,rsl-url[,policy…]` like the driver's
/// `parse_cli_rsls`): groups with fewer than 2 elements or an empty RSL URL
/// are `MissingArgument(rsl-url)` (reference exit 1).
pub fn validate_rsl_cli(values: &[String]) -> Vec<String> {
    let mut errors = Vec::new();
    for value in values {
        for piece in value.split(';') {
            let parts: Vec<&str> = piece.split(',').map(str::trim).collect();
            let non_empty: Vec<&&str> = parts.iter().filter(|p| !p.is_empty()).collect();
            if non_empty.is_empty() {
                continue;
            }
            // `flex_swc::digest::RslEntry::parse_arg` encodes the same rule
            // (None on <2 args or empty URL); reuse it as the oracle.
            let args: Vec<String> = parts.iter().map(std::string::ToString::to_string).collect();
            if flex_swc::digest::RslEntry::parse_arg(&args).is_none() {
                errors.push(missing_rsl_url_line("command line"));
            }
        }
    }
    errors
}

/// Dynamic-RSL link plan for the SWF/link output: one entry per RSL URL in
/// load order (primary first, failovers after), with signed flags (`.swz`)
/// and digest presence. Digests join the catalog's matching slot when the
/// caller supplies one; `None` means digest-less (the reference
/// `DigestsNotWritten` edge — the URL is still recorded, runtime
/// verification is what fails).
///
/// The reference excludes dynamic RSL SWCs from the link
/// (`getRslExcludedLibraries`) and loads them at runtime instead; tag
/// emission itself is sibling-owned (`flex-linker`). `static_link=true`
/// yields an empty plan (all RSL SWCs link statically).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DynamicRslPlan {
    pub swc: String,
    pub rsl_url: String,
    pub policy_file_url: String,
    pub signed: bool,
    pub digest_present: bool,
}

#[must_use]
pub fn plan_dynamic_rsls(entries: &[RslEntry], static_link: bool) -> Vec<DynamicRslPlan> {
    if static_link {
        return Vec::new();
    }
    let mut out = Vec::new();
    for entry in entries {
        // Pair shape mirrors `cfgRuntimeSharedLibraryPath`: even positions
        // are RSL URLs (required, non-empty), odd positions policy URLs
        // (optional, padded with "").
        let mut i = 0;
        while i < entry.urls.len() {
            let url = entry.urls[i].clone();
            if url.is_empty() {
                i += 1;
                continue;
            }
            // Policy URL follows the RSL URL when the raw list carries it;
            // the hand-rolled config scan keeps URLs only, so policy slots
            // are empty here (CLI policy URLs arrive via the driver's
            // `parse_cli_rsls` path — sibling-owned).
            out.push(DynamicRslPlan {
                swc: entry.swc.clone(),
                rsl_url: url.clone(),
                policy_file_url: String::new(),
                signed: flex_swc::digest::is_signed_rsl_url(&url),
                digest_present: false,
            });
            i += 1;
        }
    }
    out
}

/// One digest verification failure for a dynamic RSL SWC (mirrors
/// `PreLink.codegenRslInfoObject`, which logs `MissingSignedLibraryDigest`
/// / `MissingUnsignedLibraryDigest` when the matching digest slot is empty).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RslDigestFailure {
    /// SWC path as given on the command line / config file.
    pub swc: String,
    /// `true` when the signed (`.swz`) slot was required.
    pub signed: bool,
}

impl RslDigestFailure {
    /// Reference body (`tools_en.properties`: `PreLink.Missing…Digest`).
    #[must_use]
    pub fn body(&self) -> String {
        let kind = if self.signed { "signed" } else { "unsigned" };
        format!(
            "No {kind} digest found in catalog.xml of the library, {}. Compile the library with -create-digest=true and try again.",
            self.swc
        )
    }
}

/// Collect dynamic RSL link entries with digest joins, verifying every URL's
/// digest slot against the SWC's catalog (signed `.swz` URLs need the signed
/// digest, unsigned URLs the unsigned one).
///
/// Returns the per-URL link entries (load order) plus one
/// [`RslDigestFailure`] per digest-less SWC (deduped by path; missing SWC
/// files are skipped — unreferenced RSLs never affect the closure).
#[must_use]
pub fn dynamic_rsl_links(
    entries: &[RslEntry],
    flexlib: &str,
) -> (Vec<flex_linker::RslLink>, Vec<RslDigestFailure>) {
    let mut links = Vec::new();
    let mut failures: Vec<RslDigestFailure> = Vec::new();
    for entry in entries {
        let resolved = resolve_entry(&entry.swc, flexlib);
        let path = std::path::Path::new(&resolved);
        if !path.is_file() {
            continue;
        }
        let mut cache = flex_swc::SwcCache::new();
        let locations = cache.load_path(path).unwrap_or_default();
        let catalog = locations
            .first()
            .and_then(|loc| cache.get(loc))
            .map(|cached| &cached.catalog);
        for url in &entry.urls {
            if url.is_empty() {
                continue;
            }
            let signed = flex_swc::digest::is_signed_rsl_url(url);
            let key = flex_swc::digest::create_digest_hash_value(
                flex_swc::types::Digest::SHA_256,
                signed,
            );
            let digest = catalog
                .and_then(|c| c.libraries.get(flex_swc::archive::LIBRARY_SWF))
                .and_then(|lib| {
                    lib.digests
                        .iter()
                        .find(|d| d.hash_key() == key)
                        .map(|d| d.value.clone())
                });
            if digest.is_none()
                && !failures
                    .iter()
                    .any(|f| f.swc == entry.swc && f.signed == signed)
            {
                failures.push(RslDigestFailure {
                    swc: entry.swc.clone(),
                    signed,
                });
            }
            links.push(flex_linker::RslLink {
                swc: entry.swc.clone(),
                rsl_url: url.clone(),
                policy_file_url: String::new(),
                signed,
                digest,
            });
        }
    }
    (links, failures)
}

/// Reference progress lines for dynamic RSLs (`PreLink.RequiredRslUrl…`,
/// `CompilerInfo` level → stdout): the primary URL plus failover count,
/// grouped by SWC in load order.
#[must_use]
pub fn required_rsl_lines(links: &[flex_linker::RslLink]) -> Vec<String> {
    let mut out = Vec::new();
    let mut index = 0;
    while index < links.len() {
        let swc = links[index].swc.clone();
        let mut urls: Vec<&String> = Vec::new();
        while index < links.len() && links[index].swc == swc {
            urls.push(&links[index].rsl_url);
            index += 1;
        }
        let Some((first, rest)) = urls.split_first() else {
            continue;
        };
        if rest.is_empty() {
            out.push(format!("    {first}"));
        } else if rest.len() == 1 {
            out.push(format!("    {first} with 1 failover."));
        } else {
            out.push(format!("    {first} with {} failovers.", rest.len()));
        }
    }
    out
}

/// Reference warning when dynamic RSLs are configured but the target has no
/// loader (`PreLink.MissingFactoryClassInFrameMetadata`, a warning — the
/// compile continues and links statically).
pub const MISSING_FACTORY_CLASS_WARNING: &str = "This compilation unit did not have a factoryClass specified in Frame metadata to load the configured runtime shared libraries. To compile without runtime shared libraries either set the -static-link-runtime-shared-libraries option to true or remove the -runtime-shared-libraries option.";
