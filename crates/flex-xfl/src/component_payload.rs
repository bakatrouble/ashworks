//! Component payload parsing (follow-ups 78, 88):
//! `DOMComponentItem/parametersAsXML` CDATA entries
//! (`<property id><Inspectable \u2026/>`, FFDec
//! `ComponentConverter.parameterXml` vocabulary)
//! parse typed; `classProperties` CDATA rides raw
//! (FFDec `As2ComponentConverter.java:718-719`
//! `<classDefs>` write form) and `customIcon/
//! CustomIcon` attrs land verbatim (FFDec
//! `ComponentConverter.java:254-261`). Instance
//! payload text rides the element raw. Lowering
//! still gates whole-symbol (no class-binding/
//! initializer owner).

use crate::timeline::child;
use roxmltree::Node;

/// One component parameter entry as authored in
/// `parametersAsXML` CDATA.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ComponentParam {
    /// `<property id>` value.
    pub id: String,
    /// `<Inspectable>` attributes verbatim.
    pub inspectable: crate::model::RawAttrs,
}

/// Parsed definition payload children (follow-ups
/// 78/88); absent children stay `None`/empty.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct ComponentPayload {
    pub params: Vec<ComponentParam>,
    pub parameters_xml: Option<String>,
    pub class_properties_xml: Option<String>,
    pub custom_icon: Option<crate::model::RawAttrs>,
}

fn child_text(node: Node) -> String {
    node.children()
        .filter_map(|c| c.text().map(str::to_string))
        .collect()
}

/// Parse a definition root's payload children.
/// `Err` on malformed CDATA (missing id, wrong
/// shape) so callers gate at parse.
pub(crate) fn parse_component_payload(root: Node) -> Result<ComponentPayload, String> {
    let mut payload = ComponentPayload::default();
    if let Some(node) = child(root, "parametersAsXML") {
        let text = child_text(node);
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            let doc = roxmltree::Document::parse(trimmed).map_err(|e| e.to_string())?;
            for property in doc
                .root()
                .descendants()
                .filter(|n| n.is_element() && n.tag_name().name() == "property")
            {
                let id = property
                    .attributes()
                    .find(|a| a.name() == "id")
                    .map(|a| a.value().to_string())
                    .ok_or_else(|| "property without id".to_string())?;
                let inspectable = property
                    .children()
                    .find(|c| c.is_element() && c.tag_name().name() == "Inspectable")
                    .ok_or_else(|| "property without Inspectable".to_string())?;
                let attrs: crate::model::RawAttrs = inspectable
                    .attributes()
                    .map(|a| (a.name().to_string(), a.value().to_string()))
                    .collect();
                payload.params.push(ComponentParam {
                    id,
                    inspectable: attrs,
                });
            }
        }
        payload.parameters_xml = Some(text);
    }
    if let Some(node) = child(root, "classProperties") {
        let text = child_text(node);
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            roxmltree::Document::parse(trimmed).map_err(|e| e.to_string())?;
        }
        payload.class_properties_xml = Some(text);
    }
    if let Some(node) = child(root, "customIcon") {
        let icon = node
            .children()
            .find(|c| c.is_element() && c.tag_name().name() == "CustomIcon")
            .ok_or_else(|| "customIcon without CustomIcon".to_string())?;
        payload.custom_icon = Some(
            icon.attributes()
                .map(|a| (a.name().to_string(), a.value().to_string()))
                .collect(),
        );
    }
    Ok(payload)
}
