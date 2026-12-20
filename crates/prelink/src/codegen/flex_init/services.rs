//! Services-block codegen for the FlexInit mixin (`ServicesDependencies`
//! port): AS3 fragments are genco-as3 tokens, the generated
//! `<services>` document is genco-xml tokens.

use genco::quote;
use genco_lang_as3::{ImportDirectiveItem, VariableItem, XmlItem, XmlPart};

use super::super::genco_render::{Tokens, line};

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
pub(super) fn services_imports(services: Option<&ServicesConfig>) -> Vec<ImportDirectiveItem> {
    let mut imports = Vec::new();
    if let Some(services) = services {
        imports.push(ImportDirectiveItem::new("mx.messaging.config.ServerConfig"));
        for channel in &services.channels {
            imports.push(ImportDirectiveItem::new(channel));
        }
    }
    imports
}

/// `ServerConfig.xml = …;` assignment at the end of `init()`: the
/// generated `<services>` document rides as an E4X markup token.
pub(super) fn services_xml_init(services: Option<&ServicesConfig>) -> Option<Tokens> {
    services.map(|services| {
        let xml = XmlItem::tokens(&[XmlPart::Markup(&services.xml)]);
        quote!(ServerConfig.xml = $xml;)
    })
}

/// Channel static-reference vars after `init()` closes.
pub(super) fn services_refs(services: Option<&ServicesConfig>) -> Tokens {
    let mut tokens = Tokens::new();
    if let Some(services) = services {
        line(
            &mut tokens,
            genco_lang_as3::CommentItem::tokens("static references for configured channels"),
        );
        for channel in &services.channels {
            let short = channel.rsplit('.').next().unwrap_or(channel);
            let name = format!("{}_ref", channel.replace('.', "_"));
            line(
                &mut tokens,
                VariableItem::tokens("private static", false, &name, Some(short), None),
            );
        }
    }
    tokens
}

/// Transform a services-config document into the generated `<services>`
/// block (`ServicesDependencies` `getServerConfigXmlInit` shape for the
/// service/destination/channel structure): destinations keep only their
/// channel refs, channel definitions become `id`/`type` channels with
/// the first endpoint `uri` and raw `<properties>` inner text.
/// `None` when the document has no `<services>` section.
#[must_use]
pub fn services_block(content: &str) -> Option<ServicesConfig> {
    use genco_lang_xml::{Attribute, Element, EmptyElement};

    let services = element_blocks(content, "service")?;
    let mut root_body = genco_lang_xml::Tokens::new();
    for (service_attrs, service_body) in &services {
        let Some(service_id) = xml_attr(service_attrs, "id") else {
            continue;
        };
        let mut service_tokens = genco_lang_xml::Tokens::new();
        for (dest_attrs, dest_body) in
            element_blocks(service_body, "destination").unwrap_or_default()
        {
            let Some(dest_id) = xml_attr(&dest_attrs, "id") else {
                continue;
            };
            let mut refs = genco_lang_xml::Tokens::new();
            for (channel_attrs, _) in element_blocks(dest_body, "channel").unwrap_or_default() {
                if let Some(reference) = xml_attr(&channel_attrs, "ref") {
                    refs.push();
                    refs.append(EmptyElement::tokens(
                        "channel",
                        &[Attribute {
                            name: "ref",
                            value: &reference,
                        }],
                    ));
                }
            }
            let channels_element = Element::tokens("channels", &[], &refs);
            service_tokens.push();
            service_tokens.append(Element::tokens(
                "destination",
                &[Attribute {
                    name: "id",
                    value: &dest_id,
                }],
                &channels_element,
            ));
        }
        root_body.push();
        root_body.append(Element::tokens(
            "service",
            &[Attribute {
                name: "id",
                value: &service_id,
            }],
            &service_tokens,
        ));
    }
    let mut channels: Vec<String> = Vec::new();
    if let Some(definitions) = element_blocks(content, "channel-definition") {
        let mut definitions_tokens = genco_lang_xml::Tokens::new();
        for (def_attrs, def_body) in &definitions {
            if let Some(token) = channel_definition_token(def_attrs, def_body, &mut channels) {
                definitions_tokens.push();
                definitions_tokens.append(token);
            }
        }
        root_body.push();
        root_body.append(Element::tokens("channels", &[], &definitions_tokens));
    }
    let root = Element::tokens("services", &[], &root_body);
    let xml = genco_lang_xml::FormatOptions::default()
        .format(&root)
        .ok()?;
    Some(ServicesConfig { xml, channels })
}

/// One `<channel-definition>` converted to a `<channel>` element
/// (`id`/`type` attributes, first endpoint `uri`, raw `<properties>`
/// inner text); `None` when id/class are absent. The channel class
/// is recorded once, in document order.
fn channel_definition_token(
    def_attrs: &str,
    def_body: &str,
    channels: &mut Vec<String>,
) -> Option<genco_lang_xml::Tokens> {
    use genco_lang_xml::{Attribute, Element, EmptyElement, Interpolated, Part};

    let (id, class) = (xml_attr(def_attrs, "id")?, xml_attr(def_attrs, "class")?);
    if !channels.contains(&class) {
        channels.push(class.clone());
    }
    let mut body_tokens = genco_lang_xml::Tokens::new();
    if let Some(endpoint_attrs) = element_open_tag(def_body, "endpoint")
        && let Some(uri) = xml_attr(endpoint_attrs, "url")
    {
        body_tokens.push();
        body_tokens.append(EmptyElement::tokens(
            "endpoint",
            &[Attribute {
                name: "uri",
                value: &uri,
            }],
        ));
    }
    // Raw `<properties>` inner markup rides as an interpolated
    // markup part (trusted source text, as before).
    let properties = element_inner(def_body, "properties").unwrap_or_default();
    let mut properties_body = genco_lang_xml::Tokens::new();
    properties_body.push();
    if !properties.is_empty() {
        properties_body.append(Interpolated::tokens(&[Part::Markup(properties)]));
        properties_body.push();
    }
    body_tokens.push();
    body_tokens.append(Element::tokens("properties", &[], &properties_body));
    Some(Element::tokens(
        "channel",
        &[
            Attribute {
                name: "id",
                value: &id,
            },
            Attribute {
                name: "type",
                value: &class,
            },
        ],
        &body_tokens,
    ))
}

/// First occurrence of `<name` followed by a tag boundary (so
/// `<service` does not match `<services>`).
fn tag_start(text: &str, name: &str) -> Option<usize> {
    let open = format!("<{name}");
    let mut from = 0;
    while let Some(rel) = text[from..].find(open.as_str()) {
        let at = from + rel;
        let next = text[at + open.len()..].chars().next();
        if next.is_none_or(|c| c.is_whitespace() || c == '>' || c == '/') {
            return Some(at);
        }
        from = at + open.len();
    }
    None
}

/// `(open-tag attrs, inner body)` per `<name …>…</name>` block.
fn element_blocks<'a>(text: &'a str, name: &str) -> Option<Vec<(String, &'a str)>> {
    let open_len = name.len() + 1;
    let close = format!("</{name}>");
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = tag_start(rest, name) {
        let start = at + open_len;
        let Some(tag_end) = rest[start..].find('>') else {
            break;
        };
        let attrs = rest[start..start + tag_end].to_string();
        let inner_start = start + tag_end + 1;
        if attrs.trim_end().ends_with('/') {
            out.push((attrs, ""));
            rest = &rest[inner_start..];
            continue;
        }
        let Some(end_rel) = rest[inner_start..].find(close.as_str()) else {
            break;
        };
        out.push((attrs, &rest[inner_start..inner_start + end_rel]));
        rest = &rest[inner_start + end_rel + close.len()..];
    }
    if name == "service" && out.is_empty() {
        None
    } else {
        Some(out)
    }
}

/// Open-tag attrs of the first `<name …>` in `text`.
fn element_open_tag<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let at = tag_start(text, name)?;
    let start = at + name.len() + 1;
    let end = text[start..].find('>')?;
    Some(&text[start..start + end])
}

/// Inner raw text of the first `<name>…</name>`, trimmed.
fn element_inner<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let (_, body) = element_blocks(text, name)?.into_iter().next()?;
    Some(body.trim())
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
