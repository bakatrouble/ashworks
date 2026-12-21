//! End-to-end compat resolution owned by `flex-config`.
//!
//! Java counterparts: `NamespacesConfiguration.cfgNamespace`
//! (`NamespaceMissingManifest`, `CannotOpen`), `FramesConfiguration.cfgFrame`
//! (`BadFrameParameters`, label-first, `NameFormatter.toColon`),
//! `Configuration.cfgRuntimeSharedLibraryPath` (`MissingArgument(rsl-url)`,
//! `.swz` signed detection, `getRslExcludedLibraries`), `I18nUtils`
//! (`getClassName`: `{locale}${bundle}_properties`).
//!
//! The thin model lives in [`super`] (`NamespaceTable`, frames parsing,
//! `parse_frame_args`, `parse_properties`); this module accumulates layered
//! config texts + CLI values into driver-ready structures with
//! reference-shaped errors (`{source}: Error: {body}` lines are built by
//! [`super::CompatError::to_reference_line`]). The CLI staging layer
//! delegates here so the reference behavior has a single owner.

use super::{CompatError, NamespaceTable};
use crate::xml_scan::{element_blocks, section_block, single_tag, tag_values};

// ---------------------------------------------------------------------------
// -namespace accumulation.
// ---------------------------------------------------------------------------

/// Accumulate layered config texts + CLI `-namespace` values into one
/// [`NamespaceTable`]: same-URI groups append, first-seen URI order wins
/// (mirrors `NamespacesConfiguration`'s `LinkedHashMap`).
///
/// Config `<namespace>` blocks without a manifest and CLI values without a
/// manifest are `NamespaceMissingManifest` errors (sources
/// `flex-config.xml` / `command line`).
#[must_use]
pub fn resolve_namespaces(
    xml_texts: &[&str],
    cli_values: &[String],
) -> (NamespaceTable, Vec<CompatError>) {
    let mut table = NamespaceTable::new();
    let mut errors = Vec::new();
    for text in xml_texts {
        for block in element_blocks(text, "namespace") {
            if block.empty {
                continue;
            }
            let body = &text[block.body];
            let uri = single_tag(body, "uri");
            let manifests = tag_values(body, "manifest");
            match uri {
                Some(uri) if !manifests.is_empty() => {
                    let mut args = vec![uri];
                    args.extend(manifests);
                    // Well-formed by construction; failure is impossible.
                    let _ = table.add_group(&args, "flex-config.xml");
                }
                Some(_) => {
                    errors.push(CompatError::namespace_missing_manifest("flex-config.xml"));
                }
                None => {}
            }
        }
    }
    for value in cli_values {
        match NamespaceTable::parse_cli_value(value, "command line") {
            Ok((uri, manifests)) => {
                let mut args = vec![uri];
                args.extend(manifests);
                let _ = table.add_group(&args, "command line");
            }
            Err(err) => errors.push(err),
        }
    }
    (table, errors)
}

// ---------------------------------------------------------------------------
// FRM: frames.frame label-first + toColon.
// ---------------------------------------------------------------------------

/// One resolved `frames.frame` entry: label + colon-folded class names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameData {
    pub label: String,
    pub classes: Vec<String>,
}

/// Accumulate layered config `<frames><frame>` blocks + CLI `-frames.frame`
/// values: label-first, class names via the `ash_ids::QName` colon
/// form. Frames with fewer than
/// 2 args are `BadFrameParameters` errors (sources `flex-config.xml` /
/// `command line`).
#[must_use]
pub fn resolve_frames(
    xml_texts: &[&str],
    cli_values: &[String],
) -> (Vec<FrameData>, Vec<CompatError>) {
    let mut frames = Vec::new();
    let mut errors = Vec::new();
    for text in xml_texts {
        let Some(section) = section_block(text, "frames") else {
            continue;
        };
        for block in element_blocks(&section, "frame") {
            if block.empty {
                continue;
            }
            let body = &section[block.body];
            let label = single_tag(body, "label").map(|s| s.trim().to_string());
            let mut classes = tag_values(body, "className");
            classes.extend(tag_values(body, "classname"));
            match label {
                Some(label) if !label.is_empty() && !classes.is_empty() => frames.push(FrameData {
                    label,
                    classes: classes
                        .iter()
                        .map(|c| ash_ids::QName::parse_any(c).colon().to_string())
                        .collect(),
                }),
                _ => errors.push(CompatError::bad_frame_parameters("flex-config.xml")),
            }
        }
    }
    for value in cli_values {
        let parts: Vec<String> = value
            .split([',', ' ', '\t', '\n'])
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(str::to_string)
            .collect();
        if parts.len() < 2 {
            errors.push(CompatError::bad_frame_parameters("command line"));
            continue;
        }
        frames.push(FrameData {
            label: parts[0].clone(),
            classes: parts[1..]
                .iter()
                .map(|c| ash_ids::QName::parse_any(c).colon().to_string())
                .collect(),
        });
    }
    (frames, errors)
}

// ---------------------------------------------------------------------------
// RSL: runtime-shared-library-path groups.
// ---------------------------------------------------------------------------

/// One resolved `-runtime-shared-library-path` group: the compile-against
/// SWC plus ordered RSL URLs with aligned policy URLs (missing trailing
/// policy padded with `""`, like `Configuration.cfgRuntimeSharedLibraryPath`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RslGroup {
    pub swc: String,
    pub urls: Vec<String>,
    pub policy_urls: Vec<String>,
}

impl RslGroup {
    /// Flatten to the `swc, rsl-url, policy, …` arg list the digest layer
    /// (`flex-swc::digest::RslEntry::parse_arg`) consumes.
    #[must_use]
    pub fn to_arg_list(&self) -> Vec<String> {
        let mut args = vec![self.swc.clone()];
        for (index, url) in self.urls.iter().enumerate() {
            args.push(url.clone());
            args.push(self.policy_urls.get(index).cloned().unwrap_or_default());
        }
        args
    }
}

/// Accumulate layered config `<runtime-shared-library-path>` blocks + CLI
/// values. Groups with no RSL URL are `MissingArgument(rsl-url)` errors
/// (sources `flex-config.xml` / `command line`).
#[must_use]
pub fn resolve_rsls(
    xml_texts: &[&str],
    cli_values: &[String],
) -> (Vec<RslGroup>, Vec<CompatError>) {
    let mut groups = Vec::new();
    let mut errors = Vec::new();
    for text in xml_texts {
        for block in element_blocks(text, "runtime-shared-library-path") {
            if block.empty {
                continue;
            }
            let body = &text[block.body];
            let swc = tag_values(body, "path-element").into_iter().next();
            let urls = tag_values(body, "rsl-url");
            let mut policies = tag_values(body, "policy-file-url");
            while policies.len() < urls.len() {
                policies.push(String::new());
            }
            match swc {
                Some(swc) if !urls.is_empty() && urls.iter().any(|u| !u.is_empty()) => {
                    groups.push(RslGroup {
                        swc,
                        urls,
                        policy_urls: policies,
                    });
                }
                _ => errors.push(CompatError::missing_rsl_url("flex-config.xml")),
            }
        }
    }
    for value in cli_values {
        // `;` separates groups on one flag, like the driver's CLI parser.
        // Every non-empty segment after the SWC is an RSL URL (failover
        // chain); the CLI spelling carries no policy URLs (mirrors
        // `parse_cli_rsls` — config `<policy-file-url>` children are the
        // only policy source, kept in `RslGroup.policy_urls`).
        for piece in value.split(';') {
            let parts: Vec<String> = piece
                .split(',')
                .map(str::trim)
                .map(str::to_string)
                .collect();
            let non_empty: Vec<&String> = parts.iter().filter(|p| !p.is_empty()).collect();
            if non_empty.is_empty() {
                continue;
            }
            let Some((first, rest_parts)) = parts.split_first() else {
                continue;
            };
            if first.trim().is_empty() {
                errors.push(CompatError::missing_rsl_url("command line"));
                continue;
            }
            let urls: Vec<String> = rest_parts
                .iter()
                .filter(|p| !p.trim().is_empty())
                .map(|p| p.trim().to_string())
                .collect();
            if urls.is_empty() {
                errors.push(CompatError::missing_rsl_url("command line"));
                continue;
            }
            groups.push(RslGroup {
                swc: first.trim().to_string(),
                policy_urls: vec![String::new(); urls.len()],
                urls,
            });
        }
    }
    (groups, errors)
}

// ---------------------------------------------------------------------------
// I18n: compiled resource-bundle class naming (`I18nUtils.getClassName`).
// ---------------------------------------------------------------------------

/// Compiled bundle class name for a locale + bundle short name:
/// `<locale>$<bundle>_properties` (e.g. `en_US$core_properties`).
#[must_use]
pub fn bundle_class_name(locale: &str, bundle: &str) -> String {
    format!("{locale}${bundle}_properties")
}
