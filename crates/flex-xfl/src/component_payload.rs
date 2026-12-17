//! Component payload parsing (follow-up 78):
//! `DOMComponentItem/parametersAsXML` CDATA entries
//! (`<property id><Inspectable …/>`, FFDec
//! `ComponentConverter.parameterXml` vocabulary)
//! parse typed; instance payload text rides the
//! element raw. Lowering still gates whole-symbol
//! (no class-binding/initializer owner).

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

/// Parse a definition root's payload children.
/// `Err` on malformed CDATA (missing id, wrong
/// shape) so callers gate at parse.
pub(crate) fn parse_component_payload(
    root: Node,
) -> Result<(Vec<ComponentParam>, Option<String>), String> {
    let Some(node) = child(root, "parametersAsXML") else {
        return Ok((Vec::new(), None));
    };
    let text: String = node
        .children()
        .filter_map(|c| c.text().map(str::to_string))
        .collect();
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok((Vec::new(), Some(String::new())));
    }
    let doc = roxmltree::Document::parse(trimmed).map_err(|e| e.to_string())?;
    let mut params = Vec::new();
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
        params.push(ComponentParam {
            id,
            inspectable: attrs,
        });
    }
    Ok((params, Some(text)))
}
