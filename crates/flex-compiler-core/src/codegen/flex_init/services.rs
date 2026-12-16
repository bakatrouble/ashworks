//! Services-block codegen for the FlexInit mixin (`ServicesDependencies` port).

use std::fmt::Write as _;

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
pub(super) fn services_imports(out: &mut String, services: Option<&ServicesConfig>) {
    if let Some(services) = services {
        out.push_str("import mx.messaging.config.ServerConfig;\n");
        for channel in &services.channels {
            let _ = writeln!(out, "import {channel};");
        }
    }
}

/// `ServerConfig.xml = …;` assignment at the end of `init()`.
pub(super) fn services_xml_init(out: &mut String, services: Option<&ServicesConfig>) {
    if let Some(services) = services {
        out.push_str("     ServerConfig.xml =\n");
        out.push_str(&services.xml);
        out.push_str(";\n");
    }
}

/// Channel static-reference vars after `init()` closes.
pub(super) fn services_refs(out: &mut String, services: Option<&ServicesConfig>) {
    if let Some(services) = services {
        out.push_str("   // static references for configured channels\n");
        for channel in &services.channels {
            let short = channel.rsplit('.').next().unwrap_or(channel);
            let _ = writeln!(
                out,
                "   private static var {}_ref:{short};",
                channel.replace('.', "_")
            );
        }
    }
}

/// Transform a services-config document into the generated `<services>`
/// block (`ServicesDependencies` `getServerConfigXmlInit` shape for the
/// service/destination/channel structure): destinations keep only their
/// channel refs, channel definitions become `id`/`type` channels with
/// the first endpoint `uri` and raw `<properties>` inner text.
/// `None` when the document has no `<services>` section.
#[must_use]
pub fn services_block(content: &str) -> Option<ServicesConfig> {
    let services = element_blocks(content, "service")?;
    let mut xml = String::from("<services>\n");
    for (service_attrs, service_body) in &services {
        let Some(service_id) = xml_attr(service_attrs, "id") else {
            continue;
        };
        let _ = writeln!(xml, "\t<service id=\"{service_id}\">");
        for (dest_attrs, dest_body) in
            element_blocks(service_body, "destination").unwrap_or_default()
        {
            let Some(dest_id) = xml_attr(&dest_attrs, "id") else {
                continue;
            };
            let _ = writeln!(xml, "\t\t<destination id=\"{dest_id}\">");
            xml.push_str("\t\t\t<channels>\n");
            for (channel_attrs, _) in element_blocks(dest_body, "channel").unwrap_or_default() {
                if let Some(reference) = xml_attr(&channel_attrs, "ref") {
                    let _ = writeln!(xml, "\t\t\t\t<channel ref=\"{reference}\"/>");
                }
            }
            xml.push_str("\t\t\t</channels>\n\t\t</destination>\n");
        }
        xml.push_str("\t</service>\n");
    }
    let mut channels: Vec<String> = Vec::new();
    let definitions = element_blocks(content, "channel-definition");
    if let Some(definitions) = &definitions {
        xml.push_str("\t<channels>\n");
        for (def_attrs, def_body) in definitions {
            let (Some(id), Some(class)) = (xml_attr(def_attrs, "id"), xml_attr(def_attrs, "class"))
            else {
                continue;
            };
            if !channels.contains(&class) {
                channels.push(class.clone());
            }
            let _ = writeln!(xml, "\t\t<channel id=\"{id}\" type=\"{class}\">");
            if let Some(endpoint_attrs) = element_open_tag(def_body, "endpoint")
                && let Some(uri) = xml_attr(endpoint_attrs, "url")
            {
                let _ = writeln!(xml, "\t\t\t<endpoint uri=\"{uri}\"/>");
            }
            let properties = element_inner(def_body, "properties").unwrap_or_default();
            xml.push_str("\t\t\t<properties>\n");
            if !properties.is_empty() {
                let _ = writeln!(xml, "{properties}");
            }
            xml.push_str("\t\t\t</properties>\n\t\t</channel>\n");
        }
        xml.push_str("\t</channels>\n");
    }
    xml.push_str("</services>");
    Some(ServicesConfig { xml, channels })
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
