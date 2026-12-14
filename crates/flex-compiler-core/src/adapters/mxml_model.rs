//! MXML component model: per-document class tables for attribute
//! validation plus the driver-side [`ComponentModel`] implementation.
//!
//! `collect_component_model` runs in `parse1` (SWC definitions are seeded
//! by then): every component tag resolves through the same lookup the
//! generator uses, framework classes gain their merged
//! [`ComponentInfo`](flex_mxml::r#gen::ComponentInfo) view, and the known
//! definition set is snapshotted for the existence check. `generate`
//! hands the map to the lowering, which stays silent without it.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use flex_mxml::dom::Node;
use flex_mxml::r#gen::{ComponentInfo, ComponentModel, resolve_tag_class, state_tag};

pub use super::mxml_class::{derive_mxml_class, derive_mxml_class_in};
use super::mxml_service_meta::{collect_renderer_views, collect_views};
use crate::resolve::{AbcCache, AbcMemberTables, component_info};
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
/// component tag (root included), harvest merged views, snapshot known
/// definitions. Returns `Could not resolve …` errors for unresolvable
/// non-root components (empty means every component resolved).
#[allow(
    clippy::too_many_lines,
    reason = "tags, RPC services, checks and warnings"
)]
pub fn collect_component_model(
    unit: &mut crate::CompilationUnit,
    source: &Source,
    text: &str,
    doc: &flex_mxml::dom::Document,
    symbols: &SymbolTable,
    source_path: Option<&SourcePath>,
) -> Vec<flex_mxml::r#gen::ValidationError> {
    let check = source_path.map(|path| {
        let path = path.clone();
        let probe = move |qname: &str| matches!(path.find_file(qname), Ok(Some(_))); // duplicates are misses (`hasDefinition` catch, `SourcePath.java:207-209`)
        flex_mxml::r#gen::PackageClassCheck::new(probe)
    });
    let cache = AbcCache::new();
    let tables = AbcMemberTables::new(symbols, &cache);
    let mut views = HashMap::new();
    let mut unresolved = Vec::new();
    // `DocumentInfo.UnableToResolveLanguageVersion`
    // (`flex2/compiler/mxml/rep/DocumentInfo.java:93-94,514`): when no root
    // prefix mapping names a known MXML language URI (2009/2006/FXG 2008),
    // the reference logs this file-level error in `setRootNode`. The builder
    // then also fails the root when it cannot resolve, but per-use-site
    // child errors never follow: a bogus prefix next to a resolvable root
    // yields the language error only.
    let language_missing = doc.language_namespace.is_none();
    if language_missing {
        unresolved.push(flex_mxml::r#gen::ValidationError {
            line: 0,
            message: "Unable to resolve MXML language version. Please specify the language namespace on the root document tag.".to_string(),
        });
        if let Some(root) = root_tag(doc)
            && resolve_tag_class(root, check.as_ref()).is_none()
        {
            unresolved.push(flex_mxml::r#gen::ValidationError {
                line: root.line,
                message: format!(
                    "Could not resolve <{}> to a component implementation.",
                    root.qualified()
                ),
            });
        }
    }
    // Unresolved root: per-use-site child errors suppressed entirely.
    let root_unresolved =
        root_tag(doc).is_some_and(|tag| resolve_tag_class(tag, check.as_ref()).is_none());
    let suppress_children = root_unresolved || language_missing;
    for (tag, is_root) in component_tags(doc) {
        // Manifest first; package-form siblings (source-path files) count
        // as known without a table view.
        let known_package = resolve_tag_class(&tag, None).is_none()
            && resolve_tag_class(&tag, check.as_ref()).is_some();
        let Some(class) = resolve_tag_class(&tag, check.as_ref()) else {
            // Unresolvable non-root components fail here with the
            // reference's per-use-site error (the root keeps the
            // base-class rejection downstream).
            if !is_root && !suppress_children {
                unresolved.push(flex_mxml::r#gen::ValidationError {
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
            && !root_unresolved
            && !symbols.definitions.keys().any(|def| {
                def == &class
                    || def.ends_with(&format!(".{class}"))
                    || def.ends_with(&format!(":{class}"))
            })
            && !is_root
        {
            unresolved.push(flex_mxml::r#gen::ValidationError {
                line: tag.line,
                message: format!(
                    "Could not resolve <{}> to a component implementation.",
                    tag.qualified()
                ),
            });
        }
    }
    // RPC service/operation nodes are dedicated DOM variants (`ValueInitializer.java:602-607`).
    collect_views(doc, &tables, &cache, &mut views);
    // Renderer companion roots (`collect_renderer_views`).
    collect_renderer_views(
        doc,
        &tables,
        &cache,
        check.as_ref(),
        source_path,
        &mut views,
    );
    unresolved.extend(super::mxml_halo::halo_primitive_errors(
        doc,
        &tables,
        &cache,
        check.as_ref(),
        &views,
    ));
    let (builder_errors, builder_warnings) =
        super::mxml_builder_checks::builder_errors(doc, &tables, &cache, check.as_ref(), &views);
    unresolved.extend(builder_errors);
    let class_of =
        |tag: &flex_mxml::dom::Tag| class_info(tag, &tables, &cache, check.as_ref(), &views);
    unresolved.extend(flex_mxml::r#gen::document_contiguity(doc, &class_of));
    // Builder warnings ride `unit.diagnostics` (never affect exit).
    let path = super::embed::display_path(source);
    let lines: Vec<&str> = text.lines().collect();
    for (line, message) in builder_warnings {
        unit.diagnostics.push(super::report::generic(
            &path,
            i32::try_from(line).unwrap_or(i32::MAX),
            true,
            &message,
            &lines,
        ));
    }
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

/// Shareable model handle for [`flex_mxml::r#gen::GenOptions`].
pub fn shared_model(unit: &crate::CompilationUnit) -> Option<Arc<dyn ComponentModel>> {
    let model = unit_model(unit);
    if !model.has_views() {
        return None;
    }
    Some(Arc::new(model))
}

/// Resolve an element tag to `(class, merged view)`: manifest/package
/// lookup first, then the collected views or the SWC tables. `None`
/// for `Object`/`Array` literals and unresolvable tags.
pub(crate) fn class_info(
    tag: &flex_mxml::dom::Tag,
    tables: &AbcMemberTables,
    cache: &AbcCache,
    check: Option<&flex_mxml::r#gen::PackageClassCheck>,
    views: &HashMap<String, ComponentInfo>,
) -> Option<(String, ComponentInfo)> {
    let class = resolve_tag_class(tag, check)?;
    if class == "Object" || class == "Array" {
        return None;
    }
    let info = views
        .get(&class)
        .cloned()
        .or_else(|| component_info(tables, cache, &class))?;
    Some((class, info))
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

/// The document root element's tag (`Application`/`Component`/
/// `Anonymous` roots only).
pub(crate) fn root_tag(doc: &flex_mxml::dom::Document) -> Option<&flex_mxml::dom::Tag> {
    match &doc.root {
        Node::Application { tag, .. }
        | Node::Component { tag, .. }
        | Node::Anonymous { tag, .. } => Some(tag),
        _ => None,
    }
}

/// Every component element tag in the document (root included), with a
/// flag for the document root. Lowercase elements are initializers, not
/// components. `State` nodes contribute their own tag plus their
/// children (`ComponentBuilder.analyze(StateNode)`, ComponentBuilder.java:153-164).
fn component_tags(doc: &flex_mxml::dom::Document) -> Vec<(flex_mxml::dom::Tag, bool)> {
    fn walk(node: &Node, root: bool, out: &mut Vec<(flex_mxml::dom::Tag, bool)>) {
        match node {
            Node::State { line, .. } => out.push((state_tag(*line), false)),
            Node::Application { tag, .. } | Node::Component { tag, .. }
                if !tag.local.starts_with(|c: char| c.is_ascii_lowercase())
                    || matches!(
                        tag.local.as_str(),
                        "operation" | "method" | "arguments" | "request"
                    ) =>
            {
                out.push((tag.clone(), root));
            }
            _ => {}
        }
        if matches!(node, Node::Application { .. } | Node::Component { .. })
            || matches!(
                node,
                Node::Declarations { .. }
                    | Node::State { .. }
                    // Generic elements downgraded inside a service lex
                    // state are ordinary components to the builder
                    // (`<mx:method>` in a WebService resolves and fails
                    // like any other component tag).
                    | Node::WebService { .. }
                    | Node::RemoteObject { .. }
                    | Node::HttpService { .. }
                    | Node::Operation { .. }
                    | Node::Method { .. }
            )
        {
            for child in children_of(node) {
                walk(child, false, out);
            }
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
    errors: &[flex_mxml::r#gen::ValidationError],
) -> crate::CompileError {
    let path = super::embed::display_path(source);
    let lines: Vec<&str> = text.lines().collect();
    let mut blocks = Vec::with_capacity(errors.len());
    for error in errors {
        // Line 0 is the file-level shape (`{path}: Error: {msg}`, no
        // excerpt — e.g. the language-version error above).
        if error.line == 0 {
            blocks.push(format!("{path}: Error: {}\n", error.message));
            continue;
        }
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
