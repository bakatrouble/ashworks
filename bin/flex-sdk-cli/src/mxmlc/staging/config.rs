/// Parse the extra sections out of layered config texts (later texts append).
use super::{ExtraConfig, FrameEntry, RslEntry};

/// Remove `<!-- … -->` spans, preserving line numbers (each span is
/// replaced by the newlines it contained) so anchors computed over the
/// stripped text still name original file lines. The hand-rolled scans
/// below must never see commented-out placeholders (the shipped
/// `air-config.xml` comments out its theme/source-path blocks with
/// literal `string` values — live entries after a naive scan).
/// An unterminated comment drops the rest (the strict validator has
/// already rejected malformed XML by the time staging scans run).
#[must_use]
pub(crate) fn strip_xml_comments(text: &str) -> String {
    if !text.contains("<!--") {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("<!--") {
        out.push_str(&rest[..at]);
        let Some(end_rel) = rest[at + 4..].find("-->") else {
            out.extend(rest[at..].chars().filter(|c| *c == '\n'));
            return out;
        };
        let span = &rest[at..at + 4 + end_rel + 3];
        out.extend(span.chars().filter(|c| *c == '\n'));
        rest = &rest[at + 4 + end_rel + 3..];
    }
    out.push_str(rest);
    out
}

#[must_use]
pub fn parse_extra_config(xml_texts: &[&str]) -> ExtraConfig {
    let files: Vec<(&str, Option<&str>)> = xml_texts.iter().map(|text| (*text, None)).collect();
    parse_extra_config_files(&files)
}

/// [`parse_extra_config`] over `(text, path)` file pairs: relative
/// `source-path` entries resolve beside their config file
/// (`FileConfigurator.getFilePath:168-179`), mirroring the reference —
/// entries from the default SDK config keep their `${flexlib}` forms
/// for the later token expansion in `build_source_path`.
#[must_use]
pub fn parse_extra_config_files(xml_files: &[(&str, Option<&str>)]) -> ExtraConfig {
    let mut extra = ExtraConfig {
        static_link_rsl: true,
        ..ExtraConfig::default()
    };
    for (raw_text, path) in xml_files {
        let text_holder = strip_xml_comments(raw_text);
        let text = text_holder.as_str();
        let dir = path.and_then(|p| {
            std::path::Path::new(p)
                .parent()
                .map(std::path::Path::to_path_buf)
        });
        extra.source_path.extend(
            section_paths(text, "source-path")
                .into_iter()
                .map(|entry| resolve_beside(&entry, dir.as_deref())),
        );
        extra.themes.extend(section_paths(text, "theme"));
        extra.namespaces.extend(parse_namespaces(text));
        extra.rsls.extend(parse_rsls(text));
        if let Some(value) = single_tag(text, "static-link-runtime-shared-libraries") {
            extra.static_link_rsl = value.trim() != "false";
        }
        // Movie scalars are last-wins (later files override earlier ones,
        // like `FileConfigurator.load` passes).
        if let Some(value) = single_tag(text, "use-network") {
            extra.use_network = Some(value.trim() != "false");
        }
        if let Some(value) = single_tag(text, "preloader") {
            extra.preloader = Some(value.trim().to_string());
        }
        if let Some(value) = single_tag(text, "default-background-color") {
            extra.default_background_color = Some(value.trim().to_string());
        }
        if let Some(value) = single_tag(text, "default-frame-rate") {
            extra.default_frame_rate = Some(value.trim().to_string());
        }
        if let Some(block) = section_block(text, "default-size") {
            let width = single_tag(&block, "width");
            let height = single_tag(&block, "height");
            if let (Some(width), Some(height)) = (width, height) {
                extra.default_size = Some((width.trim().to_string(), height.trim().to_string()));
            }
        }
        if let Some(block) = section_block(text, "default-script-limits") {
            let depth = single_tag(&block, "max-recursion-depth");
            let time = single_tag(&block, "max-execution-time");
            if let (Some(depth), Some(time)) = (depth, time) {
                extra.default_script_limits =
                    Some((depth.trim().to_string(), time.trim().to_string()));
            }
        }
        extra.frames.extend(parse_frames(text));
        let metadata = parse_metadata(text);
        if metadata.is_set() || metadata.raw.is_some() {
            extra.metadata.overlay(&metadata);
        }
    }
    extra
}

/// `<metadata><title>…</title>…</metadata>` (the `metadata.*` config
/// options flattened by the reference `Configurator`).
fn parse_metadata(text: &str) -> crate::mxmlc::movie::metadata::MetadataConfig {
    use crate::mxmlc::movie::metadata::MetadataConfig;
    let mut out = MetadataConfig::default();
    if let Some(raw) = single_tag(text, "raw-metadata") {
        out.raw = Some(raw.trim().to_string());
    }
    let Some(block) = section_block(text, "metadata") else {
        return out;
    };
    if let Some(title) = single_tag(&block, "title") {
        out.title = Some(title.trim().to_string());
    }
    if let Some(description) = single_tag(&block, "description") {
        out.description = Some(description.trim().to_string());
    }
    out.publishers = tag_values(&block, "publisher");
    out.creators = tag_values(&block, "creator");
    out.contributors = tag_values(&block, "contributor");
    out.languages = tag_values(&block, "language");
    if let Some(date) = single_tag(&block, "date") {
        out.date = Some(date.trim().to_string());
    }
    out
}

/// Resolve one config `source-path` entry beside its config file when
/// relative (absolute and token-bearing entries pass through verbatim
/// for the later expansion stages).
fn resolve_beside(entry: &str, dir: Option<&std::path::Path>) -> String {
    let Some(dir) = dir else {
        return entry.to_string();
    };
    let path = std::path::Path::new(entry);
    if path.is_absolute() || entry.contains('$') || entry.contains('{') {
        return entry.to_string();
    }
    dir.join(path).to_string_lossy().into_owned()
}

/// `<path-element>` under `<source-path>` / `<library-path>`-style lists,
/// plus `<filename>` under `<theme>` (same shape, different tag).
fn section_paths(text: &str, section: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    let open = format!("<{section}");
    let close = format!("</{section}>");
    while let Some(at) = rest.find(&open) {
        let body_start = at + open.len();
        let Some(end_rel) = rest[body_start..].find(&close) else {
            break;
        };
        let body = &rest[body_start..body_start + end_rel];
        let item_tag = if section == "theme" {
            "filename"
        } else {
            "path-element"
        };
        out.extend(tag_values(body, item_tag));
        rest = &rest[body_start + end_rel + close.len()..];
    }
    out
}

/// First `<section …>…</section>` body in `text`, or `None`.
pub(crate) fn section_block(text: &str, section: &str) -> Option<String> {
    let open = format!("<{section}");
    let close = format!("</{section}>");
    let at = text.find(&open)?;
    let body_start = at + open.len();
    let end_rel = text[body_start..].find(&close)?;
    Some(text[body_start..body_start + end_rel].to_string())
}

/// `<frames><frame><label>…</label><className>…</className>…</frame></frames>`
/// entries (`FramesConfiguration.cfgFrame`: first arg = label, rest =
/// class names; `<classname>` lowercase tolerated like the Java doc
/// example). Frames without a label are dropped (reference requires at
/// least label + one class); frames without classes keep the label (the
/// linker still emits the frame shell).
fn parse_frames(text: &str) -> Vec<FrameEntry> {
    let mut out = Vec::new();
    let Some(frames) = section_block(text, "frames") else {
        return out;
    };
    let mut rest = frames.as_str();
    while let Some(at) = rest.find("<frame") {
        let body_start = at + "<frame".len();
        let Some(end_rel) = rest[body_start..].find("</frame>") else {
            break;
        };
        let body = &rest[body_start..body_start + end_rel];
        if let Some(label) = single_tag(body, "label").map(|s| s.trim().to_string())
            && !label.is_empty()
        {
            let mut classes = tag_values(body, "className");
            classes.extend(tag_values(body, "classname"));
            out.push(FrameEntry { label, classes });
        }
        rest = &rest[body_start + end_rel + "</frame>".len()..];
    }
    out
}

/// All `<tag>value</tag>` contents inside `body` (attributes on the open tag
/// tolerated; nested same-name tags are not a config shape).
pub(crate) fn tag_values(body: &str, tag: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = body;
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    while let Some(at) = rest.find(&open) {
        let mut start = at + open.len();
        let Some(gt) = rest[start..].find('>') else {
            break;
        };
        start += gt + 1;
        let Some(end_rel) = rest[start..].find(&close) else {
            break;
        };
        let value = rest[start..start + end_rel].trim();
        if !value.is_empty() {
            out.push(value.to_string());
        }
        rest = &rest[start + end_rel + close.len()..];
    }
    out
}

/// First `<tag>value</tag>` in the whole document, or `None`.
pub(crate) fn single_tag(text: &str, tag: &str) -> Option<String> {
    tag_values(text, tag).into_iter().next()
}

/// `(uri, manifest)` pairs from `<namespaces><namespace>` blocks.
///
/// One pair per manifest: a `<namespace>` carrying N `<manifest>` children
/// contributes N pairs (mirrors `NamespacesConfiguration.cfgNamespace`,
/// where each manifest appends to the URI's list). Callers that need the
/// grouped shape use [`parse_namespaces_grouped`].
fn parse_namespaces(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for grouped in parse_namespaces_grouped(text) {
        for manifest in grouped.manifests {
            out.push((grouped.uri.clone(), manifest));
        }
    }
    out
}

/// One `<namespace>` block: a URI plus every `<manifest>` child.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupedNamespace {
    pub uri: String,
    pub manifests: Vec<String>,
}

/// Grouped `<namespaces><namespace>` scan: `(uri, [manifest…])` per block,
/// in file order. Blocks without a URI or without any manifest are dropped
/// (the reference rejects them with `NamespaceMissingManifest` /
/// `CannotOpen` at commit time — see [`namespace_config_errors`]).
#[must_use]
pub fn parse_namespaces_grouped(text: &str) -> Vec<GroupedNamespace> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("<namespace") {
        let body_start = at + "<namespace".len();
        let Some(end_rel) = rest[body_start..].find("</namespace>") else {
            break;
        };
        let body = &rest[body_start..body_start + end_rel];
        if let Some(uri) = single_tag(body, "uri") {
            let manifests = tag_values(body, "manifest");
            if !manifests.is_empty() {
                out.push(GroupedNamespace { uri, manifests });
            }
        }
        rest = &rest[body_start + end_rel + "</namespace>".len()..];
    }
    out
}

/// `<runtime-shared-library-path>` blocks: first `<path-element>` is the
/// SWC, `<rsl-url>` children are the runtime URLs.
fn parse_rsls(text: &str) -> Vec<RslEntry> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("<runtime-shared-library-path") {
        let body_start = at + "<runtime-shared-library-path".len();
        let Some(end_rel) = rest[body_start..].find("</runtime-shared-library-path>") else {
            break;
        };
        let body = &rest[body_start..body_start + end_rel];
        let swcs = tag_values(body, "path-element");
        let urls = tag_values(body, "rsl-url");
        if let Some(swc) = swcs.into_iter().next() {
            out.push(RslEntry { swc, urls });
        }
        rest = &rest[body_start + end_rel + "</runtime-shared-library-path>".len()..];
    }
    out
}
