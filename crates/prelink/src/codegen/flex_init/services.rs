//! Services-block codegen for the FlexInit mixin (`ServicesDependencies`
//! port): AS3 fragments are AST statements, the generated
//! `<services>` document is a shared-printer XML tree.

use ash_ast::as3::ast::{Expr, ExprKind, Stmt, StmtKind};

use super::super::emit::{assign, ident, line_comment, member, var_stmt};

/// Transformed services configuration for the FlexInit services block
/// (`ServicesDependenciesWrapper` output): the generated `<services>`
/// document plus the channel classes it references, in document order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServicesConfig {
    /// The generated `<services>…</services>` document text.
    pub xml: String,
    /// Channel classes (`mx.messaging.channels.AMFChannel`, …).
    pub channels: Vec<String>,
}

/// Harvest roots the generated FlexInit services block contributes:
/// `mx.messaging.config.ServerConfig` plus every configured channel
/// class — exactly the imports `services_imports` emits into the
/// FlexInit source (`PreLink.java:888-889` `getImports()`; the
/// FlexInit unit is in the reference inventory before
/// `processInitClass`/`processResourceBundleNames` union its
/// closure's `[Mixin]`/`[ResourceBundle]` metadata, `:1014,848-857`).
#[must_use]
pub fn services_harvest_roots(services: &ServicesConfig) -> Vec<String> {
    let mut roots = vec!["mx.messaging.config.ServerConfig".to_string()];
    roots.extend(services.channels.iter().cloned());
    roots
}

/// Services imports after the effect-trigger imports (Java
/// `servicesDependencies.getImports()` position).
pub(super) fn services_imports(services: Option<&ServicesConfig>) -> Vec<String> {
    let mut imports = Vec::new();
    if let Some(services) = services {
        imports.push("mx.messaging.config.ServerConfig".to_string());
        imports.extend(services.channels.iter().cloned());
    }
    imports
}

/// `ServerConfig.xml = …;` assignment at the end of `init()`: the
/// generated `<services>` document rides as an E4X literal. The
/// document text is parsed to an `Xml` expression AST (it comes
/// from the XML builder below); unparsable text rides verbatim.
pub(super) fn services_xml_init(services: Option<&ServicesConfig>) -> Option<Stmt> {
    services.map(|services| {
        let xml = xml_literal(&services.xml);
        assign(member(ident("ServerConfig"), "xml"), xml)
    })
}

fn xml_literal(text: &str) -> Expr {
    let src = format!("var __services_xml = {text};");
    if let Ok(program) = ash_asc_parser::parser::parse(&src)
        && program.statements.len() == 1
        && let Some(StmtKind::Var(def)) = program.statements.first().map(|s| &s.kind)
        && let [binding] = def.bindings.as_slice()
        && let Some(init) = &binding.init
        && matches!(init.kind, ExprKind::Xml { .. })
    {
        return init.clone();
    }
    Expr::spanless(ExprKind::Placeholder(text.to_string()))
}

/// Channel static-reference vars after `init()` closes.
pub(super) fn services_refs(services: Option<&ServicesConfig>) -> Vec<Stmt> {
    let Some(services) = services else {
        return Vec::new();
    };
    let mut out = vec![line_comment("static references for configured channels")];
    for channel in &services.channels {
        let short = channel.rsplit('.').next().unwrap_or(channel);
        let name = format!("{}_ref", channel.replace('.', "_"));
        out.push(var_stmt(
            &name,
            Some(short),
            None,
            &["private", "static"],
            Vec::new(),
        ));
    }
    out
}

/// Transform a services-config document into the generated `<services>`
/// block (`ServicesDependencies` `getServerConfigXmlInit` shape for the
/// destination/channel structure): destinations keep only their
/// channel refs, channel definitions become `id`/`type` channels with
/// the first endpoint `uri` and raw `<properties>` inner text.
/// `None` when the document has no `<services>` section.
///
/// Layout mirrors the former token stream: every child element is
/// preceded by a newline text node (the old `push()`), with no
/// trailing break before a close tag.
#[must_use]
pub fn services_block(content: &str) -> Option<ServicesConfig> {
    use ash_ast::xml::XmlNode;
    use ash_print::xml::{XmlPrintOptions, element, empty_element, print_node_with_options, text};

    let options = XmlPrintOptions::standalone();
    let newline = |body: &mut Vec<XmlNode<String>>| body.push(text("\n"));
    let services = element_blocks(content, "service")?;
    let mut root_body: Vec<XmlNode<String>> = Vec::new();
    for (service_attrs, service_body) in &services {
        let Some(service_id) = xml_attr(service_attrs, "id") else {
            continue;
        };
        let mut service_nodes: Vec<XmlNode<String>> = Vec::new();
        for (dest_attrs, dest_body) in
            element_blocks(service_body, "destination").unwrap_or_default()
        {
            let Some(dest_id) = xml_attr(&dest_attrs, "id") else {
                continue;
            };
            let mut refs: Vec<XmlNode<String>> = Vec::new();
            for (channel_attrs, _) in element_blocks(&dest_body, "channel").unwrap_or_default() {
                if let Some(reference) = xml_attr(&channel_attrs, "ref") {
                    newline(&mut refs);
                    refs.push(empty_element("channel", &[("ref", &reference)], &options));
                }
            }
            let channels_element = element("channels", &[], refs, &options);
            newline(&mut service_nodes);
            service_nodes.push(element(
                "destination",
                &[("id", &dest_id)],
                vec![channels_element],
                &options,
            ));
        }
        newline(&mut root_body);
        root_body.push(element(
            "service",
            &[("id", &service_id)],
            service_nodes,
            &options,
        ));
    }
    let mut channels: Vec<String> = Vec::new();
    if let Some(definitions) = element_blocks(content, "channel-definition") {
        let mut definitions_nodes: Vec<XmlNode<String>> = Vec::new();
        for (def_attrs, def_body) in &definitions {
            if let Some(token) = channel_definition_node(def_attrs, def_body, &mut channels) {
                newline(&mut definitions_nodes);
                definitions_nodes.push(token);
            }
        }
        newline(&mut root_body);
        root_body.push(element("channels", &[], definitions_nodes, &options));
    }
    let root = element("services", &[], root_body, &options);
    let xml = print_node_with_options(&root, &|_: &String| ash_doc_ir::Doc::empty(), &options)
        .render(&ash_doc_ir::RenderOptions {
            max_width: usize::MAX,
            ..ash_doc_ir::RenderOptions::default()
        });
    Some(ServicesConfig { xml, channels })
}

/// One `<channel-definition>` converted to a `<channel>` element
/// (`id`/`type` attributes, first endpoint `uri`, raw `<properties>`
/// inner text); `None` when id/class are absent. The channel class
/// is recorded once, in document order.
fn channel_definition_node(
    def_attrs: &str,
    def_body: &str,
    channels: &mut Vec<String>,
) -> Option<ash_ast::xml::XmlNode<String>> {
    use ash_ast::xml::XmlNode;
    use ash_print::xml::{XmlPrintOptions, element, empty_element, raw, text};

    let options = XmlPrintOptions::standalone();
    let (id, class) = (xml_attr(def_attrs, "id")?, xml_attr(def_attrs, "class")?);
    if !channels.contains(&class) {
        channels.push(class.clone());
    }
    let mut body: Vec<XmlNode<String>> = Vec::new();
    if let Some(endpoint_attrs) = element_open_tag(def_body, "endpoint")
        && let Some(uri) = xml_attr(&endpoint_attrs, "url")
    {
        body.push(text("\n"));
        body.push(empty_element("endpoint", &[("uri", &uri)], &options));
    }
    // Raw `<properties>` inner markup rides as a verbatim node
    // (trusted source text, as before).
    let properties = first_element_text(def_body, "properties").unwrap_or_default();
    let mut properties_body: Vec<XmlNode<String>> = vec![text("\n")];
    if !properties.is_empty() {
        properties_body.push(raw(&properties));
        properties_body.push(text("\n"));
    }
    body.push(text("\n"));
    body.push(element("properties", &[], properties_body, &options));
    Some(element(
        "channel",
        &[("id", &id), ("type", &class)],
        body,
        &options,
    ))
}

/// `(open-tag attrs, inner body)` per `<name …>…</name>` block,
/// via quick-xml events. The inner body is the raw slice up to
/// the first `</name>` (nested same-name opens do not extend
/// it, as the old scanner behaved); an unclosed trailing block
/// is discarded and ends the scan. `None` only for an empty
/// `service` result, mirroring the old shape.
fn element_blocks(text: &str, name: &str) -> Option<Vec<(String, String)>> {
    use quick_xml::events::Event;
    use quick_xml::reader::Reader;
    let mut reader = Reader::from_str(text);
    reader.config_mut().check_end_names = false;
    let mut out = Vec::new();
    'outer: loop {
        match reader.read_event() {
            Ok(Event::Start(e)) if e.name().as_ref() == name => {
                let attrs = e[name.len()..].to_string();
                let body_start = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
                loop {
                    let end_start = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
                    match reader.read_event() {
                        Ok(Event::End(en)) if en.name().as_ref() == name => {
                            out.push((attrs, text[body_start..end_start].to_string()));
                            continue 'outer;
                        }
                        Ok(Event::Eof) | Err(_) => break 'outer,
                        Ok(_) => {}
                    }
                }
            }
            Ok(Event::Empty(e)) if e.name().as_ref() == name => {
                out.push((e[name.len()..].to_string(), String::new()));
            }
            Ok(Event::Eof) | Err(_) => break,
            Ok(_) => {}
        }
    }
    if name == "service" && out.is_empty() {
        None
    } else {
        Some(out)
    }
}

/// Open-tag attrs of the first `<name …>` in `text`.
fn element_open_tag(text: &str, name: &str) -> Option<String> {
    element_blocks(text, name)?
        .into_iter()
        .next()
        .map(|(attrs, _)| attrs)
}

/// Inner raw text of the first `<name>…</name>`, trimmed.
fn first_element_text(text: &str, name: &str) -> Option<String> {
    let (_, body) = element_blocks(text, name)?.into_iter().next()?;
    Some(body.trim().to_string())
}

/// `name="value"` (either quote) from an open-tag attr string.
fn xml_attr(attrs: &str, name: &str) -> Option<String> {
    let needle = format!("{name}=");
    let at = attrs.find(&needle)?;
    let rest = attrs[at + needle.len()..].trim_start();
    let quote = rest.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let value = &rest[1..];
    value.find(quote).map(|end| value[..end].to_string())
}
