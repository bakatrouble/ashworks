//! Short-name type resolution inside one sibling source file:
//! explicit imports, globals, then the known definition among the
//! file's own package and its wildcard imports, then the file's
//! package (split from `source_class` for the line cap).

use std::collections::HashMap;

use asc_frontend::ast::TypeExpression;

/// Type names that never resolve through the sibling file's package.
const GLOBAL_TYPES: &[&str] = &[
    "*", "Array", "Boolean", "Date", "Error", "Function", "int", "Number", "Object", "RegExp",
    "String", "uint", "void", "XML", "XMLList",
];

pub(super) fn fqname(package: &str, name: &str) -> String {
    if package.is_empty() {
        name.to_string()
    } else {
        format!("{package}.{name}")
    }
}

/// Short-name resolution inside one source file: explicit imports,
/// then globals, then the known definition among the file's own
/// package and its wildcard imports (own package first, wildcard
/// packages in import order — the type table's candidates,
/// `CompilerAPI.hasDefinition`, `CompilerAPI.java:3398-3410`; the
/// reference errors ambiguous when several candidates exist at the
/// defining file's own compile, probed), then the file's package.
pub(super) struct TypeResolver<'a> {
    pub(super) package: String,
    pub(super) imports: HashMap<String, String>,
    pub(super) wildcards: Vec<String>,
    pub(super) known: Option<&'a (dyn Fn(&str) -> bool + 'a)>,
}

impl TypeResolver<'_> {
    pub(super) fn resolve(&self, ty: &TypeExpression) -> String {
        let base = ty.base.replace("::", ".");
        if base.contains('.') {
            return ty.qualified().replace("::", ".");
        }
        if let Some(qname) = self.imports.get(&base) {
            return qname.clone();
        }
        if GLOBAL_TYPES.contains(&base.as_str()) {
            return base;
        }
        if let Some(known) = self.known {
            let mut candidates: Vec<String> = vec![fqname(&self.package, &base)];
            for pkg in &self.wildcards {
                let candidate = fqname(pkg, &base);
                if !candidates.contains(&candidate) {
                    candidates.push(candidate);
                }
            }
            if let Some(hit) = candidates.iter().find(|c| known(c)) {
                return hit.clone();
            }
        }
        if self.package.is_empty() {
            return base;
        }
        format!("{}.{}", self.package, base)
    }
}

/// Source-path file probe anchored at `location` (`SourcePath.
/// findFile`, `SourcePath.java:146-163`): the file defining `qname`
/// sits under the source root obtained by stripping the file's own
/// package directories from its location. Used when no catalog is
/// threaded through (the extent/info helpers).
pub(super) fn file_probe(location: &str, package: &str) -> impl Fn(&str) -> bool {
    let dir = std::path::Path::new(location)
        .parent()
        .map_or_else(std::path::PathBuf::new, std::path::Path::to_path_buf);
    let mut root = dir.clone();
    if !package.is_empty() {
        let segments: Vec<&str> = package.split('.').collect();
        let tail: Vec<String> = dir
            .components()
            .rev()
            .take(segments.len())
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect();
        let expected: Vec<String> = segments.iter().rev().map(|s| (*s).to_string()).collect();
        if tail == expected {
            for _ in 0..segments.len() {
                if !root.pop() {
                    break;
                }
            }
        }
    }
    move |qname: &str| {
        let mut path = root.clone();
        for segment in qname.split('.') {
            path.push(segment);
        }
        let mut with_ext = path.clone();
        with_ext.set_extension("as");
        with_ext.is_file() || {
            path.set_extension("mxml");
            path.is_file()
        }
    }
}
