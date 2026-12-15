//! Factory-body id/design-layer wiring (`ValueInitializer` tail:
//! id, designLayer/addLayer, document, initialized, member assign,
//! bindings — ValueInitializer.java:511-542,601-628,855-943).
//!
//! Split from `factory/mod` for the 400-line cap.

use super::super::model::ComponentInfo;
use super::super::names::uses_initialized;
use super::super::{Codegen, GenError, LayerInfo};

impl Codegen<'_> {
    /// Tail wiring of one factory body, after default content: the
    /// layer parent resolves here (`analyze(LayeredNode)` runs
    /// `processLayerParent` after children,
    /// ComponentBuilder.java:103-107,209-252), then the id /
    /// designLayer / document / initialized lines in
    /// `ValueInitializer` order, then member assignment and
    /// binding execution.
    pub(crate) fn emit_id_wiring(
        &mut self,
        lines: &mut Vec<String>,
        class: &str,
        info: Option<&ComponentInfo>,
        member: Option<&str>,
        chain: &[LayerInfo],
        pre_member: &[String],
    ) -> Result<(), GenError> {
        let layer_parent_id = self.ensure_layers(chain)?;
        let is_layer_self = class == "mx.core.DesignLayer";
        let design_line = if !is_layer_self
            && layer_parent_id.is_some()
            && Self::is_visual_element(class, info)
        {
            layer_parent_id
                .as_deref()
                .map(|parent| format!("temp.designLayer = {parent};"))
        } else {
            None
        };
        if let Some(id) = member {
            if is_layer_self && let Some(parent) = &layer_parent_id {
                // Nested layers register with their parent layer
                // (`ValueInitializer.java:522-525,872-894`).
                lines.push(format!("{parent}.addLayer(temp);"));
            }
            // `mx.core.DesignLayer` implements `IMXMLObject`
            // (DesignLayer.as:49), so it publishes through
            // `initialized` even without harvested metadata.
            if uses_initialized(info) || is_layer_self {
                if let Some(line) = &design_line {
                    lines.push(line.clone());
                }
                // No trailing semicolon, like the reference.
                lines.push(format!("temp.initialized(this, \"{id}\")"));
            } else {
                // Java tests id and document independently
                // (`ValueInitializer.java:511-542`): the id line needs
                // `IDeferredInstantiationUIComponent`, the document
                // line needs `IUIComponent`; the designLayer line
                // sits between them (`ValueInitializer.java:519-530`).
                if Self::publishes_id(class, info) {
                    lines.push(format!("temp.id = \"{id}\";"));
                }
                if let Some(line) = &design_line {
                    lines.push(line.clone());
                }
                if Self::uses_document(class, info) {
                    lines.push("if (!temp.document) temp.document = this;".to_string());
                }
            }
            // Halo-container `_documentDescriptor` assignment
            // (`ValueInitializer.java:533-561`): after the id /
            // document lines, before member assignment.
            lines.extend(pre_member.iter().cloned());
            lines.push(format!("{id} = temp;"));
            lines.push(format!(
                "mx.binding.BindingManager.executeBindings(this, \"{id}\", {id});"
            ));
        } else {
            if let Some(line) = &design_line {
                lines.push(line.clone());
            }
            if class.starts_with("fxg.views.") {
                // FXG graphic elements publish via `initialized` even
                // without an id (no trailing semicolon, like the reference).
                lines.push("temp.initialized(this, null)".to_string());
            } else if Self::uses_document(class, info) {
                lines.push("if (!temp.document) temp.document = this;".to_string());
            }
            // Anonymous halo-container values take the descriptor
            // assignment at the same position.
            lines.extend(pre_member.iter().cloned());
        }
        Ok(())
    }
}
