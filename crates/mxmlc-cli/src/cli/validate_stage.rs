//! Stage-time validation helpers (no `StartMessage`, no help suffix).
//!
//! Java: `PreLink` link-phase errors (`SwcNotLoaded` + `FilesNotRead`,
//! `ServicesDependenciesWrapper` channel validation) and `ConstantEvaluator`
//! / `FlowAnalyzer` rejections the single-file driver accepts. These run
//! after the config commit, so failures print bare `Error:` lines with
//! exit 1.

/// AS3 semantic rejections the driver accepts (argument counts, bad
/// metadata, private access, override mismatches, unimplemented interface
/// methods, duplicate definitions — `ConstantEvaluator` / `FlowAnalyzer` /
/// `MetaDataEvaluator` parity). Runs over the target plus its sibling `.as`
/// sources with the real parser; unknown bases and off-path names stay
/// silent. Returns reference-shaped blocks for the post-driver check.
#[must_use]
pub(crate) fn as3_semantic_probe(target: &str, text: &str) -> Vec<String> {
    let target_path = std::path::Path::new(target);
    let absolute_target = absolutize(target);
    // Sibling sources: the target plus every `.as` file next to it.
    let mut files: Vec<(String, String)> = vec![(absolute_target.clone(), text.to_string())];
    if let Some(parent) = target_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .or(Some(std::path::Path::new(".")))
    {
        if let Ok(entries) = std::fs::read_dir(parent) {
            let mut siblings: Vec<std::path::PathBuf> = Vec::new();
            for entry in entries.flatten() {
                let path = entry.path();
                if path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("as"))
                    && path.is_file()
                    && !files
                        .iter()
                        .any(|(p, _)| std::path::Path::new(p).file_name() == path.file_name())
                {
                    siblings.push(path);
                }
            }
            siblings.sort();
            for path in siblings {
                if let Ok(content) = std::fs::read_to_string(&path) {
                    // Display paths stay free of `./` segments so the
                    // harness `<WORKDIR>` mask applies cleanly.
                    let absolute = match path.file_name().and_then(|n| n.to_str()) {
                        Some(name) => sibling_abs(target, parent, name),
                        None => path.to_string_lossy().into_owned(),
                    };
                    files.push((absolute, content));
                }
            }
        }
    }
    let refs: Vec<(&str, &str)> = files
        .iter()
        .map(|(p, t)| (p.as_str(), t.as_str()))
        .collect();
    asc_frontend::semantics::validate::check_sources(&refs)
        .iter()
        .map(asc_frontend::semantics::validate::CheckDiagnostic::to_reference_line)
        .collect()
}

/// Absolute display form of `target` (the reference logs per-source
/// diagnostics against the absolute unit source).
fn absolutize(target: &str) -> String {
    let path = std::path::Path::new(target);
    if path.is_absolute() {
        return target.to_string();
    }
    if let Ok(cwd) = std::env::current_dir() {
        return cwd.join(path).to_string_lossy().into_owned();
    }
    target.to_string()
}

/// Absolute display path for a sibling `name` living next to `target`.
fn sibling_abs(target: &str, parent: &std::path::Path, name: &str) -> String {
    if std::path::Path::new(target).is_absolute() {
        return parent.join(name).to_string_lossy().into_owned();
    }
    let Ok(cwd) = std::env::current_dir() else {
        return name.to_string();
    };
    let rel = parent.to_string_lossy();
    if rel.is_empty() || rel == "." {
        return cwd.join(name).to_string_lossy().into_owned();
    }
    cwd.join(parent).join(name).to_string_lossy().into_owned()
}

/// Stage-time RSL readability: an existing SWC file that yields no SWC
/// location fails like the reference `SwcNotLoaded` + `FilesNotRead` pair
/// (no `StartMessage`, no suffix). Returns the full stderr line.
#[must_use]
pub(crate) fn check_rsl_loadable(
    groups: &[crate::staging::RslEntry],
    flexlib: &str,
) -> Option<String> {
    for entry in groups {
        let resolved = crate::staging::paths::resolve_entry(&entry.swc, flexlib);
        let path = std::path::Path::new(&resolved);
        if path.is_file() {
            let mut probe = flex_swc::SwcCache::new();
            let locations = probe.load_path(path).unwrap_or_default();
            if locations.is_empty() {
                return Some(format!(
                    "Error: unable to load SWC {}: unable to read files: Negative seek offset",
                    entry.swc
                ));
            }
        }
    }
    None
}

/// Stage-time services content: the first destination without channels.
/// Returns the two reference stderr lines.
#[must_use]
pub(crate) fn check_services_content(values: &[String]) -> Option<(String, String)> {
    for services in values {
        for piece in services.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            if let Ok(content) = std::fs::read_to_string(piece) {
                if let Some(id) = services_destination_without_channels(&content) {
                    return Some((
                        format!(
                            "flex.messaging.config.ConfigurationException: Destination '{id}' must specify at least one channel."
                        ),
                        "Error: Cannot invoke \"java.util.List.iterator()\" because the return value of \"flex2.compiler.config.ServicesDependenciesWrapper.getChannelClasses()\" is null".to_string(),
                    ));
                }
            }
        }
    }
    None
}

/// First `<destination id="…">` block without a `<channels>` child.
fn services_destination_without_channels(content: &str) -> Option<String> {
    let mut rest = content;
    while let Some(at) = rest.find("<destination") {
        let body_start = at + "<destination".len();
        let Some(tag_end) = rest[body_start..].find('>') else {
            break;
        };
        let open_tag = &rest[body_start..body_start + tag_end];
        let id = open_tag
            .find("id=")
            .and_then(|i| {
                let q = open_tag[i + 3..].chars().next()?;
                if q != '"' && q != '\'' {
                    return None;
                }
                let after = &open_tag[i + 4..];
                after.find(q).map(|e| after[..e].to_string())
            })
            .unwrap_or_default();
        let inner_start = body_start + tag_end + 1;
        let Some(end_rel) = rest[inner_start..].find("</destination>") else {
            break;
        };
        let inner = &rest[inner_start..inner_start + end_rel];
        if !inner.contains("<channels") {
            return Some(id);
        }
        rest = &rest[inner_start + end_rel + "</destination>".len()..];
    }
    None
}

/// First `<tag>value</tag>` bodies in `text` (attributes tolerated).
pub(crate) fn find_tag_values(text: &str, tag: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    while let Some(at) = rest.find(open.as_str()) {
        let mut start = at + open.len();
        let Some(gt) = rest[start..].find('>') else {
            break;
        };
        start += gt + 1;
        let Some(end_rel) = rest[start..].find(close.as_str()) else {
            break;
        };
        let value = rest[start..start + end_rel].trim().to_string();
        if !value.is_empty() {
            out.push(value);
        }
        rest = &rest[start + end_rel + close.len()..];
    }
    out
}
