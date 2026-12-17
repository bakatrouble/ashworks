// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `AS2Package` + the
//! `Timeline.createASPackages` tree build
//! (Java `AS2Package.java`,
//! `Timeline.java:830-897`; FLEX-224):
//! DoInitAction asm sources filed under
//! nested packages by export-name path.
//!
//! Deviations: the Java parent back-reference
//! and TreeItem/openable plumbing are dropped
//! (owned tree; GUI tree has no port
//! equivalent); `Configuration.flattenASPackages`
//! is the shipped-default stand-in `true`
//! (Configuration.java:823,
//! `@ConfigurationDefaultBoolean(true)`).

use std::collections::BTreeMap;

use crate::flash::swf::Swf;
use crate::flash::tags::do_init_action_tag::DoInitActionTag;
use crate::flash::tags::resolved_tag::ResolvedTag;

/// `Configuration.flattenASPackages` shipped
/// default (Configuration.java:823).
const FLATTEN_AS_PACKAGES: bool = true;

/// Default-package display name (Java
/// `AppResources.translate("package.default")`,
/// AppResources.properties:39).
const DEFAULT_PACKAGE_NAME: &str = "<default package>";

/// AS2 package node (Java `AS2Package` core;
/// parent dropped — see module doc).
#[derive(Debug, Clone, Default)]
pub struct As2Package {
    /// Package name segment (Java `name`;
    /// `None` for the root).
    pub name: Option<String>,
    /// Flat dotted-path package (Java `flat`).
    pub flat: bool,
    /// Default package marker (Java
    /// `defaultPackage`).
    pub default_package: bool,
    /// Subpackages by segment/full path (Java
    /// `subPackages`, TreeMap order).
    pub sub_packages: BTreeMap<String, As2Package>,
    /// Scripts by leaf name (Java `scripts`,
    /// TreeMap order): DoInitAction clones.
    pub scripts: BTreeMap<String, ResolvedTag>,
}

impl As2Package {
    /// New package node (Java ctor).
    #[must_use]
    pub fn new(name: Option<String>, flat: bool, default_package: bool) -> Self {
        Self {
            name,
            flat,
            default_package,
            sub_packages: BTreeMap::new(),
            scripts: BTreeMap::new(),
        }
    }

    /// Root package (Java ctor `(null, null,
    /// swf, false, false)`).
    #[must_use]
    pub fn root() -> Self {
        Self::new(None, false, false)
    }

    /// Whether this is the default package
    /// (Java `isDefaultPackage`).
    #[must_use]
    pub const fn is_default_package(&self) -> bool {
        self.default_package
    }

    /// Subpackage or script count (Java
    /// `getChildCount`).
    #[must_use]
    pub fn child_count(&self) -> usize {
        self.sub_packages.len() + self.scripts.len()
    }
}

/// Java `String.split("\\.")` shape: trailing
/// empty segments dropped (single-segment
/// paths stay one part).
fn path_parts(path: &str) -> Vec<&str> {
    let mut parts: Vec<&str> = if path.contains('.') {
        path.split('.').collect()
    } else {
        vec![path]
    };
    while parts.len() > 1 && parts.last() == Some(&"") {
        parts.pop();
    }
    parts
}

/// Java `DoInitActionTag.getExportFileName`
/// (DoInitActionTag.java:238-246): last export
/// path segment, else the CharacterTag form
/// (`<tagName>_<id>` plus `_<exportName>` when
/// an export name storage exists, even empty).
fn do_init_export_file_name(swf: &Swf, tag: &DoInitActionTag) -> String {
    if let Some(export_name) = swf.get_export_name(tag.sprite_id)
        && !export_name.is_empty()
    {
        let parts = path_parts(&export_name);
        return parts.last().copied().unwrap_or(&export_name).to_string();
    }
    let mut result = format!("{}_{}", tag.tag.tag_name, tag.sprite_id);
    if let Some(export_name) = swf.get_export_name(tag.sprite_id) {
        result.push('_');
        result.push_str(&export_name);
    }
    result
}

/// Build the AS2 package tree over one
/// timeline's asm sources (Java
/// `createASPackages`).
#[must_use]
pub fn create_as_packages(swf: &Swf, asm_sources: &[ResolvedTag]) -> As2Package {
    let mut root = As2Package::root();
    for asm in asm_sources {
        let ResolvedTag::DoInitAction(init) = asm else {
            continue;
        };
        let Some(path) = swf.get_export_name(init.sprite_id) else {
            continue;
        };
        let path = if path.is_empty() {
            do_init_export_file_name(swf, init)
        } else {
            path
        };
        let parts = path_parts(&path);
        let is_named_packages = parts.first() == Some(&"__Packages");
        let mut pkg = &mut root;
        for pos in 0..parts.len().saturating_sub(1) {
            if FLATTEN_AS_PACKAGES && !(is_named_packages && pos == 0) {
                let last = parts[parts.len() - 1];
                let full_path = if is_named_packages {
                    let start = parts[0].len() + 1;
                    let end = path.len() - last.len() - 1;
                    path.get(start..end).unwrap_or(&path).to_string()
                } else {
                    let end = path.len() - last.len() - 1;
                    path.get(..end).unwrap_or(&path).to_string()
                };
                pkg = pkg
                    .sub_packages
                    .entry(full_path.clone())
                    .or_insert_with(|| As2Package::new(Some(full_path), true, false));
                break;
            }
            let part = parts[pos].to_string();
            pkg = pkg
                .sub_packages
                .entry(part.clone())
                .or_insert_with(|| As2Package::new(Some(part), false, false));
        }
        if FLATTEN_AS_PACKAGES && ((parts.len() == 2 && is_named_packages) || parts.len() == 1) {
            let full_path = DEFAULT_PACKAGE_NAME.to_string();
            pkg = pkg
                .sub_packages
                .entry(full_path.clone())
                .or_insert_with(|| As2Package::new(Some(full_path), true, true));
        }
        if let Some(last) = parts.last() {
            pkg.scripts.insert((*last).to_string(), asm.clone());
        }
    }
    root
}
