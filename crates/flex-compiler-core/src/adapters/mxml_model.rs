//! MXML component model: per-document class tables for attribute
//! validation plus the driver-side [`ComponentModel`] implementation.
//!
//! `collect_component_model` runs in `parse1` (SWC definitions are seeded
//! by then): every component tag resolves through the same lookup the
//! generator uses, framework classes gain their merged
//! [`ComponentInfo`](flex_mxml::gen::ComponentInfo) view, and the known
//! definition set is snapshotted for the existence check. `generate`
//! hands the map to the lowering, which stays silent without it.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use flex_mxml::dom::Node;
use flex_mxml::gen::{resolve_tag_class, ComponentInfo, ComponentModel};

use super::sanitize_ident;
use crate::resolve::{component_info, AbcCache, AbcMemberTables};
use crate::{Source, SourcePath, SymbolTable};

/// Driver-side [`ComponentModel`]: parse1-built class views plus the
/// parse1 definition set for existence checks.
#[derive(Debug, Clone)]
pub struct UnitModel {
    views: HashMap<String, ComponentInfo>,
    known: HashSet<String>,
}

impl UnitModel {
    /// Empty model (keeps the unchecked lowering).
    pub fn empty() -> Self {
        UnitModel {
            views: HashMap::new(),
            known: HashSet::new(),
        }
    }

    /// `true` when any class view was collected.
    pub fn has_views(&self) -> bool {
        !self.views.is_empty()
    }
}

impl ComponentModel for UnitModel {
    fn class_exists(&self, qname: &str) -> bool {
        self.views.contains_key(qname) || self.known.contains(qname)
    }

    fn component_info(&self, qname: &str) -> Option<ComponentInfo> {
        self.views.get(qname).cloned()
    }
}

/// Build the per-document component table into the unit: resolve every
/// component tag (root included) through the generator's own lookup,
/// harvest merged views for framework classes, and snapshot known
/// definitions for the existence check.
///
/// Returns positioned `Could not resolve … to a component implementation.`
/// errors for unresolvable non-root components (the root keeps the
/// base-class rejection). Empty means every component resolved.
pub fn collect_component_model(
    unit: &mut crate::CompilationUnit,
    doc: &flex_mxml::dom::Document,
    symbols: &SymbolTable,
    source_path: Option<SourcePath>,
) -> Vec<flex_mxml::gen::ValidationError> {
    let check = source_path.map(|path| {
        flex_mxml::gen::PackageClassCheck::new(move |qname: &str| path.find_file(qname).is_some())
    });
    let cache = AbcCache::new();
    let tables = AbcMemberTables::new(symbols, &cache);
    let mut views = HashMap::new();
    let mut unresolved = Vec::new();
    for (tag, is_root) in component_tags(doc) {
        // Manifest first; package-form siblings (source-path files) count
        // as known without a table view.
        let known_package = resolve_tag_class(&tag, None).is_none()
            && resolve_tag_class(&tag, check.as_ref()).is_some();
        let Some(class) = resolve_tag_class(&tag, check.as_ref()) else {
            // Unresolvable non-root components fail here with the
            // reference's per-use-site error (the root keeps the
            // base-class rejection downstream).
            if !is_root {
                unresolved.push(flex_mxml::gen::ValidationError {
                    line: tag.line,
                    message: format!(
                        "Could not resolve <{}> to a component implementation.",
                        tag.qualified()
                    ),
                });
            }
            continue;
        };
        if class == "Object" || class == "Array" {
            continue;
        }
        if views.contains_key(&class) {
            continue;
        }
        if let Some(info) = component_info(&tables, &cache, &class) {
            views.insert(class, info);
            continue;
        }
        // Resolved but unknown: not a framework class, not on the source
        // path, not seeded — the reference cannot resolve it either.
        // Without a seeded definition set (unit tests, no SWC catalog)
        // there is no type information, so the lowering stays silent.
        if !symbols.definitions.is_empty()
            && !known_package
            && !symbols.definitions.keys().any(|def| {
                def == &class
                    || def.ends_with(&format!(".{class}"))
                    || def.ends_with(&format!(":{class}"))
            })
            && !is_root
        {
            unresolved.push(flex_mxml::gen::ValidationError {
                line: tag.line,
                message: format!(
                    "Could not resolve <{}> to a component implementation.",
                    tag.qualified()
                ),
            });
        }
    }
    unresolved.extend(halo_primitive_errors(
        doc,
        &tables,
        &cache,
        check.as_ref(),
        &views,
    ));
    unit.mxml_components = views.into_iter().collect();
    unit.mxml_known_defs = symbols.definitions.keys().cloned().collect();
    unresolved
}

/// Build the [`ComponentModel`] for lowering from this unit's table.
pub fn unit_model(unit: &crate::CompilationUnit) -> UnitModel {
    if unit.mxml_components.is_empty() {
        return UnitModel::empty();
    }
    UnitModel {
        views: unit.mxml_components.iter().cloned().collect(),
        known: unit.mxml_known_defs.iter().cloned().collect(),
    }
}

/// Shareable model handle for [`flex_mxml::gen::GenOptions`].
pub fn shared_model(unit: &crate::CompilationUnit) -> Option<Arc<dyn ComponentModel>> {
    let model = unit_model(unit);
    if !model.has_views() {
        return None;
    }
    Some(Arc::new(model))
}

/// `ComponentBuilder.SparkPrimitiveInHalo`: a spark graphic element
/// (`spark.core.IGraphicElement`) nested under a component with no
/// default property (halo containers such as `mx:Canvas`) is rejected —
/// it is not a visual child (not `mx.core.IUIComponent`) and cannot
/// ride a default property (none exists). Halo navigators report their
/// own error instead, so they are skipped here.
fn halo_primitive_errors(
    doc: &flex_mxml::dom::Document,
    tables: &AbcMemberTables,
    cache: &AbcCache,
    check: Option<&flex_mxml::gen::PackageClassCheck>,
    views: &HashMap<String, ComponentInfo>,
) -> Vec<flex_mxml::gen::ValidationError> {
    let info_of = |tag: &flex_mxml::dom::Tag| -> Option<(String, ComponentInfo)> {
        let class = resolve_tag_class(tag, check)?;
        if class == "Object" || class == "Array" {
            return None;
        }
        let info = views
            .get(&class)
            .cloned()
            .or_else(|| component_info(tables, cache, &class))?;
        Some((class, info))
    };
    let mut errors = Vec::new();
    walk_halo(&doc.root, &info_of, &mut errors);
    errors
}

fn walk_halo(
    node: &Node,
    info_of: &dyn Fn(&flex_mxml::dom::Tag) -> Option<(String, ComponentInfo)>,
    out: &mut Vec<flex_mxml::gen::ValidationError>,
) {
    if let Node::Application { tag, children, .. } | Node::Component { tag, children, .. } = node {
        if !tag.local.starts_with(|c: char| c.is_ascii_lowercase()) {
            if let Some((parent_class, parent_info)) = info_of(tag) {
                let navigator = parent_class.rsplit('.').next().is_some_and(|local| {
                    matches!(local, "Accordion" | "TabNavigator" | "ViewStack")
                });
                if parent_info.default_property.is_none() && !navigator {
                    for child in children {
                        let child_tag = match child {
                            Node::Application { tag, .. }
                            | Node::Component { tag, .. }
                            | Node::Anonymous { tag, .. }
                                if !tag.local.starts_with(|c: char| c.is_ascii_lowercase()) =>
                            {
                                tag
                            }
                            _ => continue,
                        };
                        if let Some((_, child_info)) = info_of(child_tag) {
                            if child_info.ancestors.contains("spark.core.IGraphicElement")
                                && !child_info.ancestors.contains("mx.core.IUIComponent")
                            {
                                out.push(flex_mxml::gen::ValidationError {
                                    line: child_tag.line,
                                    message: format!(
                                        "'{}' is a graphic primitive that should be wrapped in a Group in order to be added to '{}'.",
                                        child_tag.local, tag.local
                                    ),
                                });
                            }
                        }
                    }
                }
            }
        }
    }
    for child in children_of(node) {
        walk_halo(child, info_of, out);
    }
}

/// Direct children of any container-shaped node (empty for leaves).
pub(crate) fn children_of(node: &Node) -> &[Node] {
    match node {
        Node::Application { children, .. }
        | Node::Component { children, .. }
        | Node::Anonymous { children, .. }
        | Node::Declarations { children }
        | Node::State { children, .. }
        | Node::Array { children, .. }
        | Node::HttpService { children, .. }
        | Node::RemoteObject { children, .. }
        | Node::WebService { children, .. }
        | Node::Operation { children, .. }
        | Node::Method { children, .. }
        | Node::Arguments { children, .. }
        | Node::Model { children, .. }
        | Node::Xml { children, .. }
        | Node::XmlList { children, .. }
        | Node::Vector { children, .. }
        | Node::Library { children }
        | Node::Definition { children, .. }
        | Node::Private { children }
        | Node::DesignLayer { children, .. }
        | Node::Reparent { children, .. }
        | Node::InlineComponent { children, .. }
        | Node::Request { children } => children,
        _ => &[],
    }
}

/// Every component element tag in the document (root included), with a
/// flag for the document root (which keeps the base-class rejection).
/// Lowercase elements (`<s:label>`, `<fx:prop1>`) are initializers or
/// object keys, never components; anonymous object-literal nodes are not
/// components either.
fn component_tags(doc: &flex_mxml::dom::Document) -> Vec<(flex_mxml::dom::Tag, bool)> {
    fn walk(node: &Node, root: bool, out: &mut Vec<(flex_mxml::dom::Tag, bool)>) {
        match node {
            Node::Application { tag, children, .. } | Node::Component { tag, children, .. } => {
                if !tag.local.starts_with(|c: char| c.is_ascii_lowercase()) {
                    out.push((tag.clone(), root));
                }
                for child in children {
                    walk(child, false, out);
                }
            }
            Node::Declarations { children } => {
                for child in children {
                    walk(child, false, out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(&doc.root, true, &mut out);
    out
}

/// Render positioned validation diagnostics as the reference does:
/// `{path}(line): Error: {message}` plus the source-line excerpt, blank
/// separated, exit == error count.
pub fn render_validation_errors(
    source: &Source,
    text: &str,
    errors: &[flex_mxml::gen::ValidationError],
) -> crate::CompileError {
    let path = super::embed::display_path(source);
    let lines: Vec<&str> = text.lines().collect();
    let mut blocks = Vec::with_capacity(errors.len());
    for error in errors {
        let excerpt = lines
            .get(error.line.saturating_sub(1) as usize)
            .copied()
            .unwrap_or("");
        blocks.push(format!(
            "{}({}): Error: {}\n\n{}\n",
            path, error.line, error.message, excerpt
        ));
    }
    crate::CompileError::ReportedDiagnostics {
        source: source.name.clone(),
        body: super::report::join_blocks(&blocks),
        errors: blocks.len(),
    }
}

/// Derive `(package, ClassName)` from a source path, mirroring `DocumentInfo`
/// (package from relative path, class from short name).
pub fn derive_mxml_class(source_name: &str) -> (String, String) {
    let normalized = source_name.replace('\\', "/");
    let mut parts: Vec<&str> = normalized.split('/').collect();
    let file = parts.pop().unwrap_or(source_name);
    let stem = file.split('.').next().unwrap_or(file);
    let package = parts
        .into_iter()
        .map(sanitize_ident)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(".");
    (package, sanitize_ident(stem))
}

/// Root tag local name of an MXML document (`Application` for
/// `<s:Application …>`), or `None` for tag-less roots. Used by PreLink to
/// decide the loader shape.
#[must_use]
pub fn mxml_root_local(doc: &flex_mxml::dom::Document) -> Option<String> {
    use flex_mxml::dom::Node;
    match &doc.root {
        Node::Application { tag, .. }
        | Node::Component { tag, .. }
        | Node::Anonymous { tag, .. } => Some(tag.local.clone()),
        _ => None,
    }
}

/// `import a.b.C;` statements inside MXML `Script` blocks — the subset of
/// `DependencyAnalyzer` the spike DOM can see without the builder type table.
#[must_use]
pub fn script_imports(doc: &flex_mxml::dom::Document) -> Vec<String> {
    let mut imports = Vec::new();
    walk_scripts(&doc.root, &mut imports);
    imports
}

fn walk_scripts(node: &flex_mxml::dom::Node, out: &mut Vec<String>) {
    use flex_mxml::dom::Node;
    match node {
        Node::Script { text, .. } => {
            for chunk in text.split(';') {
                let line = chunk.trim();
                let rest = line.strip_prefix("import ").unwrap_or(line);
                if line.starts_with("import ") {
                    let path = rest.trim();
                    if !path.is_empty() && !out.contains(&path.to_string()) {
                        out.push(path.to_string());
                    }
                }
            }
        }
        Node::Application { children, .. }
        | Node::Component { children, .. }
        | Node::Anonymous { children, .. }
        | Node::Declarations { children }
        | Node::State { children, .. }
        | Node::Array { children, .. }
        | Node::Request { children }
        | Node::HttpService { children, .. } => {
            for child in children {
                walk_scripts(child, out);
            }
        }
        _ => {}
    }
}
