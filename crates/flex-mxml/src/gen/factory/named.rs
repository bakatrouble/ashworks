//! Named-property element emission (`emit_named_into`): split from
//! `content.rs` for the layout line cap.

use crate::dom::Node;

use super::super::{Codegen, FlatChild, GenError};

impl Codegen<'_> {
    pub(crate) fn emit_named_into(
        &mut self,
        lines: &mut Vec<String>,
        target: &str,
        node: &Node,
        class: &str,
    ) -> Result<(), GenError> {
        let info = self.component_info_for(class);
        let Node::Component {
            tag,
            attributes,
            children,
        } = node
        else {
            return Ok(());
        };
        let _ = attributes;
        if tag.local == "states" {
            return Ok(());
        }
        // Any inline `fx:Component` property value is wrapped in a
        // `ClassFactory` (`InlineComponentBuilder.java:50-54`), not
        // just `itemRenderer` (`itemEditor` included).
        if super::super::renderers::inline_factory_assignment(
            self, target, &tag.local, children, lines,
        )? {
            return Ok(());
        }
        // DesignLayer children splice into the named element too
        // (`SyntaxAnalyzer.traverse`, SyntaxAnalyzer.java:497-518).
        let elements: Vec<FlatChild<'_>> = super::super::flatten(children)
            .into_iter()
            .filter(|c| !matches!(c.node, Node::Text(_)))
            .collect();
        let text = children.iter().find_map(|c| match c {
            Node::Text(t) if !t.trim().is_empty() => Some(t.trim().to_string()),
            _ => None,
        });
        match elements.as_slice() {
            [] => {
                if let Some(t) = text {
                    // Typed named-property text (`processPropertyText`):
                    // the property keeps its declared name only when
                    // the parsed value is not a percentage
                    // (`processPropertyText` percent-proxy swap,
                    // AbstractBuilder.java:380-383); otherwise the
                    // assignment targets the percent-proxy property.
                    let ty = super::super::values::resolved_value_type(&tag.local, info.as_ref());
                    if let Some(prop) = self.attr_embed_expr(&t, ty.as_deref()) {
                        lines.push(format!("{target}.{} = {prop};", tag.local));
                    } else {
                        let (prop, expr) = super::super::values::prop_assignment(
                            &tag.local,
                            &t,
                            info.as_ref(),
                            self.is_fxg,
                        );
                        lines.push(format!("{target}.{prop} = {expr};"));
                    }
                }
            }
            [single] => {
                let expr = self.inline_value(single.node, &single.chain)?;
                if super::super::names::is_array_prop(&tag.local, info.as_ref()) {
                    // Array-typed properties wrap even one child (and the
                    // materialized array consumes a number, like the
                    // reference).
                    let _ = self.next_num("Array");
                    lines.push(format!("{target}.{} = [{expr}];", tag.local));
                } else {
                    lines.push(format!("{target}.{} = {expr};", tag.local));
                }
            }
            many => {
                // An implicit array of children consumes a number.
                let _ = self.next_num("Array");
                let mut parts = Vec::new();
                for child in many {
                    parts.push(self.inline_value(child.node, &child.chain)?);
                }
                lines.push(format!("{target}.{} = [{}];", tag.local, parts.join(", ")));
            }
        }
        Ok(())
    }
}
