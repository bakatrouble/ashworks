//! Document-superclass scope for binding validation.
//!
//! Java compiles every binding expression into a method of the
//! generated document class, whose superclass is the root tag's
//! class (`InterfaceCompiler.java:701-709`: `getLocalClass` first,
//! then `NameMappings.resolveClassName`; `ImplementationCompiler`
//! analyzes the generated class with its real base). Bare roots in
//! a binding therefore resolve through the document class scope —
//! script members and ids PLUS every trait inherited from the
//! superclass chain (instance and static alike: a static declared
//! on a sibling `.as` superclass reads bare in the document exactly
//! like an own member). The port's binding validator simulates the
//! scope with top-level wrapper programs, so inherited members the
//! bindings actually name are declared into it (the same device
//! the item-renderer `data` and `outerDocument` declarations use).
//!
//! Chain levels resolve source-first (`CompilerAPI.findDefinition`,
//! `CompilerAPI.java:3230-3268`: source list, then `SourcePath`,
//! then the SWC context): a sibling `.as` level folds its parsed
//! traits via `source_class_extent`, other levels answer from the
//! SWC member tables. Only names a binding uses as its root and
//! the document scope does not already declare are emitted.

use std::collections::HashSet;

use ash_asc_parser::ast::Stmt;
use ash_mxml::dom::Node;

use super::scrape::Binding;
use super::script_declared_names;

/// Root identifier of one binding expression (`foo.bar` → `foo`,
/// `greet()` → `greet`); `None` for non-identifier roots.
fn binding_root(expr: &str) -> Option<String> {
    let mut chars = expr.trim_start().chars();
    let first = chars.next()?;
    if !(first.is_ascii_alphabetic() || first == '_' || first == '$') {
        return None;
    }
    let root: String = std::iter::once(first)
        .chain(chars.take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '$'))
        .collect();
    Some(root)
}

/// Document superclass QName (dotted) from the root tag: package-form
/// and bare-`*` namespaces concatenate (`NameMappings.java:81-101`),
/// framework namespaces read the manifest table the generator uses.
fn root_superclass_qname(text: &str) -> Option<String> {
    let doc = ash_mxml::parser::parse(text).ok()?;
    let Node::Application { tag, .. } = &doc.root else {
        return None;
    };
    if let Some(qname) = ash_resolve::resolve::component_qname(
        &tag.namespace,
        &tag.local,
        &ash_resolve::resolve::NamespaceManifests::default(),
    ) {
        return Some(qname);
    }
    ash_mxml::r#gen::resolve_tag_class(tag, None)
}

/// Inherited member names (properties and methods, static included)
/// of `head`'s chain that the bindings name as roots and the host
/// scope does not already declare, as `var name:*;` statements.
pub(super) fn superclass_scope_statements(
    text: &str,
    scope_statements: &[Stmt],
    bindings: &[Binding],
    source_path: Option<&ash_resolve::SourcePath>,
    tables: &ash_resolve::resolve::AbcMemberTables<'_>,
) -> Vec<Stmt> {
    let Some(head) = root_superclass_qname(text) else {
        return Vec::new();
    };
    let wanted: HashSet<String> = bindings
        .iter()
        .filter_map(|b| binding_root(&b.expr))
        .collect();
    let declared: HashSet<String> = script_declared_names(&[host_program(scope_statements)])
        .into_iter()
        .collect();
    decl_statements(&inherited_names(
        &head,
        &wanted,
        &declared,
        source_path,
        tables,
    ))
}

/// Inherited-member scope statements for one inline `<fx:Component>`
/// region: the generated inner class extends the region root
/// element's class (`InterfaceCompiler.createInlineComponentUnit`,
/// `InterfaceCompiler.java:1418-1473`), so binding roots in the
/// region resolve through that class's whole chain exactly like
/// host-document roots through the document superclass — `data`
/// on a `DataRenderer` root, `width` on a `Group` root, and so on
/// for every inherited member, not only renderer `data`.
#[expect(
    clippy::too_many_arguments,
    reason = "region identity + bindings + scope + resolution inputs are the shared inline-scope context"
)]
pub(super) fn inline_region_scope_statements(
    text: &str,
    region_start: usize,
    root_element: &str,
    region_index: usize,
    bindings: &[Binding],
    scope_statements: &[Stmt],
    source_path: Option<&ash_resolve::SourcePath>,
    tables: &ash_resolve::resolve::AbcMemberTables<'_>,
) -> Vec<Stmt> {
    let Some(head) = inline_root_qname(text, region_start, root_element) else {
        return Vec::new();
    };
    let wanted: HashSet<String> = bindings
        .iter()
        .filter(|b| b.inline_region == Some(region_index))
        .filter_map(|b| binding_root(&b.expr))
        .collect();
    if wanted.is_empty() {
        return Vec::new();
    }
    let declared: HashSet<String> = script_declared_names(&[host_program(scope_statements)])
        .into_iter()
        .collect();
    decl_statements(&inherited_names(
        &head,
        &wanted,
        &declared,
        source_path,
        tables,
    ))
}

/// Class QName of an inline region's root element as written
/// (`s:DataRenderer`): the `xmlns:<prefix>` declaration nearest
/// before the region (the document-element declarations in every
/// practical document) resolves through the same manifest table
/// the host root uses (`component_qname`); an unprefixed element
/// reads the default `xmlns` declaration, else the empty package.
fn inline_root_qname(text: &str, region_start: usize, element: &str) -> Option<String> {
    let (prefix, local) = match element.split_once(':') {
        Some((prefix, local)) => (Some(prefix), local),
        None => (None, element),
    };
    let uri = match prefix {
        Some(prefix) => {
            xmlns_uri_before(text, region_start, Some(prefix)).unwrap_or_else(|| "*".to_string())
        }
        None => xmlns_uri_before(text, region_start, None).unwrap_or_else(|| "*".to_string()),
    };
    ash_resolve::resolve::component_qname(
        &uri,
        local,
        &ash_resolve::resolve::NamespaceManifests::default(),
    )
    .or_else(|| {
        // Framework namespaces read the generator's manifest table
        // (`resolve_tag_class`, the host-root fallback above).
        ash_mxml::r#gen::resolve_tag_class(
            &ash_mxml::dom::Tag {
                prefix: prefix.unwrap_or_default().to_string(),
                local: local.to_string(),
                namespace: uri,
                line: 0,
                col: 0,
                end_line: 0,
            },
            None,
        )
    })
}

/// Value of the last `xmlns[:prefix]="…"` declaration starting
/// before `upto` (`None` prefix reads the default declaration).
fn xmlns_uri_before(text: &str, upto: usize, prefix: Option<&str>) -> Option<String> {
    let needle = match prefix {
        Some(prefix) => format!("xmlns:{prefix}="),
        None => "xmlns=".to_string(),
    };
    let haystack = text.get(..upto.min(text.len()))?;
    let mut found = None;
    let mut search = 0usize;
    while let Some(rel) = haystack[search..].find(&needle) {
        let at = search + rel + needle.len();
        let rest = haystack[at..].trim_start();
        let quote = rest.as_bytes().first().copied()?;
        if quote != b'"' && quote != b'\'' {
            return found;
        }
        match rest[1..].find(quote as char) {
            Some(end) => {
                found = Some(rest[1..=end].to_string());
                search = at;
            }
            None => return found,
        }
    }
    found
}

/// `var name:*;` statements for inherited member `names` (empty
/// when the parse fails, like the host-scope device).
fn decl_statements(names: &[String]) -> Vec<Stmt> {
    if names.is_empty() {
        return Vec::new();
    }
    let decls = names
        .iter()
        .map(|name| format!("var {name}:*;"))
        .collect::<Vec<_>>()
        .join("\n");
    ash_asc_parser::parser::parse(&decls).map_or_else(|_| Vec::new(), |program| program.statements)
}

/// Chain walk shared by the host-document and inline-region scopes:
/// inherited member names of `head`'s chain in `wanted` that
/// `declared` does not already name.
fn inherited_names(
    head: &str,
    wanted: &HashSet<String>,
    declared: &HashSet<String>,
    source_path: Option<&ash_resolve::SourcePath>,
    tables: &ash_resolve::resolve::AbcMemberTables<'_>,
) -> Vec<String> {
    use ash_asc_semantics::typed::ClassCatalog as _;
    if wanted.is_empty() {
        return Vec::new();
    }
    let mut names: Vec<String> = Vec::new();
    let mut visited: HashSet<String> = HashSet::new();
    let mut stack = vec![head.to_string()];
    while let Some(current) = stack.pop() {
        if !visited.insert(current.clone()) || visited.len() > 512 {
            continue;
        }
        let record = |member: &str, names: &mut Vec<String>| {
            if wanted.contains(member)
                && !declared.contains(member)
                && !names.iter().any(|n| n == member)
            {
                names.push(member.to_string());
            }
        };
        // Sibling source level first (source path wins over SWC);
        // `.mxml` document classes fold through the same extent
        // (their generated-class traits — script members and ids).
        let source_hit = source_path
            .and_then(|path| path.find_file(&current).ok().flatten())
            .filter(|file| {
                matches!(
                    file.extension()
                        .and_then(|ext| ext.to_str())
                        .map(str::to_ascii_lowercase)
                        .as_deref(),
                    Some("as" | "mxml")
                )
            });
        if let Some(file) = source_hit
            && let Some((info, base, interfaces)) =
                ash_resolve::resolve::source_class_extent(&file.to_string_lossy(), &current)
        {
            // Sorted: `properties` is a HashMap — its
            // iteration order is per-process random and reaches the
            // generated `var` decl order (hence ABC trait order).
            let mut props: Vec<&String> = info.properties.keys().collect();
            props.sort();
            for name in props {
                record(name, &mut names);
            }
            for name in &info.methods {
                record(name, &mut names);
            }
            if let Some(base) = base {
                stack.push(base);
            }
            stack.extend(interfaces);
            continue;
        }
        if let Some(view) = tables.class_view(&current) {
            for member in &view.members {
                record(member, &mut names);
            }
            if let Some(base) = view.base {
                stack.push(base);
            }
            stack.extend(view.interfaces);
        }
    }
    names
}

/// Wrap host scope statements in the program shape
/// `script_declared_names` reads (its input is parsed Script bodies).
fn host_program(statements: &[Stmt]) -> ash_asc_parser::ast::Program {
    ash_asc_parser::ast::Program {
        id: ash_asc_parser::ast::UNNUMBERED_NODE,
        packages: Vec::new(),
        statements: statements.to_vec(),
        span: ash_asc_parser::lexer::Span::default(),
    }
}
