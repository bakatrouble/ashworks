//! `fx:Model` / SERVICE `request`/`arguments` builder checks
//! (`ModelBuilder.java:56-112`, `ServiceRequestBuilder.java:61-104`,
//! `XMLBuilder.java:85-155`) plus the `SyntaxAnalyzer`
//! extra-attribute pass that pre-empts them
//! (`SyntaxAnalyzer.java:460-470,532-587`) and the service analyzers
//! (`HTTPServiceAnalyzer.java:43-50`). Runs in the `mxml_builder_checks`
//! walk (parse1 collect): the reference builders reject these shapes
//! after the grammar layer, before codegen.
//!
//! Child counting mirrors the Java DOM: adjacent character-data runs
//! coalesce into one CDATA child (the scanner accumulates SAX
//! `characters`/`GeneralRef` callbacks into a single token), and
//! whitespace-only text never becomes a child (dropped in tokenize).

use flex_mxml::dom::{Attribute, Node};
use flex_mxml::r#gen::ValidationError;

use super::states_checks::attr_value;

/// One effective child after adjacent-text coalescing.
enum Eff {
    Text(String),
    Elem,
}

fn effective(children: &[Node]) -> Vec<Eff> {
    let mut out: Vec<Eff> = Vec::new();
    for child in children {
        match child {
            Node::Text(t) => match out.last_mut() {
                Some(Eff::Text(prev)) => prev.push_str(t),
                _ => out.push(Eff::Text(t.clone())),
            },
            _ => out.push(Eff::Elem),
        }
    }
    out
}

/// The single-CDATA shape (`childCount == 1 && child instanceof
/// CDATANode`): joined text when it is the only effective child.
fn scalar_text(children: &[Node]) -> Option<String> {
    let eff = effective(children);
    match eff.as_slice() {
        [Eff::Text(t)] if !t.is_empty() => Some(t.clone()),
        _ => None,
    }
}

fn push(out: &mut Vec<ValidationError>, line: u32, message: String) {
    out.push(ValidationError { line, message });
}

fn only_scalar(out: &mut Vec<ValidationError>, line: u32, id: &str) {
    push(
        out,
        line,
        format!("Model '{id}' contains only scalar content - this is currently unsupported."),
    );
}

/// `ServiceRequestBuilder.processRequest` scalar arm (:65-92):
/// a lone CDATA body is a binding destination when it parses as a
/// binding expression (two-way rejected here), otherwise scalar-only.
fn service_scalar(
    out: &mut Vec<ValidationError>,
    line: u32,
    request_name: &str,
    children: &[Node],
) -> bool {
    let Some(text) = scalar_text(children) else {
        return false;
    };
    if flex_mxml::r#gen::is_two_way_binding_expression(&text) {
        push(
            out,
            line,
            "Inline two-way data binding expression not allowed here.".to_string(),
        );
        return true;
    }
    if flex_mxml::r#gen::is_binding_expression(&text) {
        return true;
    }
    only_scalar(out, line, request_name);
    true
}

/// `SyntaxAnalyzer.checkForExtraAttributes` for the request/
/// arguments allowed sets (`RequestNode.attributes = {format}`,
/// `ArgumentsNode.attributes = {}`; `SyntaxAnalyzer.java:532-587`).
/// Returns true when any diagnostic fired (the analyzer pass aborts
/// the builder phase downstream). Qualified attributes are handled
/// only for the includeIn/excludeFrom arm: the walk carries no
/// prefix->URI scope map, so namespace-exact matching stays with the
/// unqualified shapes every service tag is authored in.
fn syntax_extra_attrs(
    attributes: &[Attribute],
    allowed: &[&str],
    tag_local: &str,
    tag_image: &str,
    line: u32,
    out: &mut Vec<ValidationError>,
) -> bool {
    let mut had = false;
    for attr in attributes {
        let local = attr.name.rsplit(':').next().unwrap_or(&attr.name);
        if local == "includeIn" || local == "excludeFrom" {
            push(
                out,
                line,
                format!(
                    "The includeIn and excludeFrom attributes are not allowed on MXML language tag '{tag_local}'."
                ),
            );
            had = true;
            continue;
        }
        if attr.name.contains(':') {
            continue;
        }
        let base = local.split('.').next().unwrap_or(local);
        if allowed.contains(&base) {
            if base != local {
                push(
                    out,
                    line,
                    format!(
                        "Cannot specify state-specific value for MXML language attribute '{base}'."
                    ),
                );
                had = true;
            }
            continue;
        }
        push(
            out,
            line,
            format!("Unknown attribute: {} on <{tag_image}>", attr.name),
        );
        had = true;
    }
    had
}

/// `ModelBuilder.analyze` (`ModelBuilder.java:56-112`): a lone CDATA
/// body scalar-errors (binding bodies bind), more than one child is
/// `OnlyOneRootTag`. External `source=` models are owned by the
/// external-XML analyzer (`ScalarContentOnlyUnsupportedInExternalModel`),
/// not this inline shape.
fn check_model(
    attributes: &[Attribute],
    children: &[Node],
    line: u32,
    out: &mut Vec<ValidationError>,
) {
    if attr_value(attributes, "source").is_some() {
        return;
    }
    if let Some(text) = scalar_text(children) {
        if !flex_mxml::r#gen::is_binding_expression(&text) {
            let id = attr_value(attributes, "id").unwrap_or("");
            only_scalar(out, line, id);
        }
        return;
    }
    if effective(children).len() > 1 {
        push(out, line, "Only one root tag is allowed.".to_string());
    }
}

fn request_parts(node: &Node) -> Option<(&[Attribute], &[Node], u32)> {
    match node {
        Node::Request {
            attributes,
            children,
            line,
        } => Some((attributes, children, *line)),
        _ => None,
    }
}

/// The scanner's `format="xml"` split (`MxmlScanner.java:449-457`):
/// the attribute value is exactly `xml` on the unqualified name.
fn is_format_xml(attributes: &[Attribute]) -> bool {
    attr_value(attributes, "format") == Some("xml")
}

/// `HTTPServiceBuilder` child handling (`HTTPServiceBuilder.java:
/// 69-102`): the `format="xml"` request arrives as an `XMLNode`,
/// which this handler never intercepts, so the generic nested-
/// declaration rule fires (`ComponentBuilder.java:631-644`). Plain
/// requests run the HTTP analyzer (no attributes at all,
/// `HTTPServiceAnalyzer.java:43-50`) then `ServiceRequestBuilder`.
/// A second plain request is `IllegalLanguageNode`
/// (`ComponentBuilder.java:663-671`).
fn check_http_service(children: &[Node], out: &mut Vec<ValidationError>) {
    let mut seen_plain = false;
    let mut aborted = false;
    for child in children {
        let Some((attributes, kids, line)) = request_parts(child) else {
            continue;
        };
        if is_format_xml(attributes) {
            if !aborted {
                push(
                    out,
                    line,
                    "Component declarations are not allowed here.".to_string(),
                );
            }
            continue;
        }
        if seen_plain {
            if !aborted {
                push(out, line, "<mx:request> is not allowed here.".to_string());
            }
            continue;
        }
        seen_plain = true;
        if syntax_extra_attrs(attributes, &["format"], "request", "mx:request", line, out) {
            aborted = true;
            continue;
        }
        if !attributes.is_empty() {
            push(out, line, "Request may not have attributes.".to_string());
            aborted = true;
            continue;
        }
        service_scalar(out, line, "request", kids);
    }
}

/// `WebServiceBuilder.RequestChildNodeHandler` (`WebServiceBuilder.java:
/// 133-208`): plain requests go through `ServiceRequestBuilder`;
/// `format="xml"` requests arrive as `XMLNode`s and take the
/// `XMLBuilder` path (`XMLBuilder.java:85-155`: root count,
/// binding-not-allowed at the top level under an operation parent,
/// XML content required for a lone non-binding CDATA body).
fn check_operation(children: &[Node], out: &mut Vec<ValidationError>) {
    let mut seen = false;
    let mut aborted = false;
    for child in children {
        let Some((attributes, kids, line)) = request_parts(child) else {
            continue;
        };
        if seen {
            if !aborted {
                push(out, line, "<mx:request> is not allowed here.".to_string());
            }
            continue;
        }
        seen = true;
        if is_format_xml(attributes) {
            if syntax_extra_attrs(
                attributes,
                &["id", "source", "format"],
                "request",
                "mx:request",
                line,
                out,
            ) {
                aborted = true;
                continue;
            }
            check_xml_request(kids, line, out);
            continue;
        }
        if syntax_extra_attrs(attributes, &["format"], "request", "mx:request", line, out) {
            aborted = true;
            continue;
        }
        service_scalar(out, line, "request", kids);
    }
}

/// `XMLBuilder.analyze` under an operation parent
/// (`allowTopLevelBinding = false`, `XMLBuilder.java:71-77`).
fn check_xml_request(children: &[Node], line: u32, out: &mut Vec<ValidationError>) {
    if effective(children).len() > 1 {
        push(out, line, "Only one root tag is allowed.".to_string());
        return;
    }
    if let Some(text) = scalar_text(children) {
        if flex_mxml::r#gen::is_binding_expression(&text) {
            push(
                out,
                line,
                "Data binding expression not allowed here.".to_string(),
            );
        } else {
            push(out, line, "XML content is required.".to_string());
        }
    }
}

/// `RemoteObjectBuilder.MethodChildNodeHandler` + `ServiceRequestBuilder`
/// (`RemoteObjectBuilder.java:137-183`): the first `arguments` child
/// scalar-checks as `arguments`; a second is `IllegalLanguageNode`.
fn check_method(children: &[Node], out: &mut Vec<ValidationError>) {
    let mut seen = false;
    for child in children {
        let Node::Arguments {
            attributes,
            children: kids,
            line,
        } = child
        else {
            continue;
        };
        if seen {
            push(
                out,
                *line,
                "<mx:arguments> is not allowed here.".to_string(),
            );
            continue;
        }
        seen = true;
        if syntax_extra_attrs(attributes, &[], "arguments", "mx:arguments", *line, out) {
            continue;
        }
        service_scalar(out, *line, "arguments", kids);
    }
}

/// `IgnoringCDATA` warnings (`AnonymousObjectGraphBuilder.
/// processChildren`, `AnonymousObjectGraphBuilder.java:125-137`;
/// `compilerWarning` catalog :200): character-data children of an
/// anonymous-graph element are dropped with a warning whenever the
/// element is processed through `processChildren` — unconditionally
/// for the `fx:Model` root element (`ModelBuilder.analyze` calls
/// `processChildren` on it directly, `ModelBuilder.java:95-106`),
/// and for nested/request/arguments anonymous elements only when
/// they also carry element children (`processNode` takes the value
/// arm for a lone CDATA child, ibid.:62-66). The DOM carries no text
/// line, so warnings report at the parent element's line.
pub(super) fn check_cdata_warnings(node: &Node, warnings: &mut Vec<(u32, String)>) {
    match node {
        Node::Model { children, .. } => {
            if let Some(root) = children.iter().find(|c| !matches!(c, Node::Text(_))) {
                warn_subtree(root, true, warnings);
            }
        }
        Node::Request { children, .. } | Node::Arguments { children, .. } => {
            for child in children {
                warn_subtree(child, false, warnings);
            }
        }
        _ => {}
    }
}

fn warn_subtree(node: &Node, unconditional: bool, warnings: &mut Vec<(u32, String)>) {
    let Some((kids, line)) = element_children(node) else {
        return;
    };
    if unconditional || kids.iter().any(|k| !matches!(k, Node::Text(_))) {
        for kid in kids {
            if let Node::Text(t) = kid
                && !t.is_empty()
            {
                warnings.push((
                    line,
                    format!("Ignoring {t} CDATA because other XML elements exist..."),
                ));
            }
        }
    }
    for kid in kids {
        warn_subtree(kid, false, warnings);
    }
}

fn element_children(node: &Node) -> Option<(&[Node], u32)> {
    match node {
        Node::Anonymous { tag, children, .. } | Node::Component { tag, children, .. } => {
            Some((children, tag.line))
        }
        _ => None,
    }
}

/// Walk dispatch for the four node kinds (`mxml_builder_checks`).
pub(super) fn check_service_node(node: &Node, out: &mut Vec<ValidationError>) {
    match node {
        Node::Model {
            attributes,
            children,
            line,
        } => check_model(attributes, children, *line, out),
        Node::HttpService { children, .. } => check_http_service(children, out),
        Node::Operation { children, .. } => check_operation(children, out),
        Node::Method { children, .. } => check_method(children, out),
        _ => {}
    }
}
