//! Named-property element emission (`emit_named_into`): split from
//! `content.rs` for the layout line cap.

use genco::quote;

use crate::dom::Node;

use super::super::{Codegen, FlatChild, GenError};

impl Codegen<'_> {
    pub(crate) fn emit_named_into(
        &mut self,
        lines: &mut Vec<genco_lang_as3::Tokens>,
        target: &str,
        node: &Node,
        class: &str,
        member: Option<&str>,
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
        // State-qualified property elements (`<s:stroke.state>`):
        // Java registers a `SetProperty` override on the owner
        // (StatesModel property overrides), never a dotted
        // `temp.stroke.state = …` assignment.
        let (prop, scoped) = match super::super::manifest::analyze_scoped_name(&tag.local) {
            Some((base, state)) if self.is_state_specific_attr(&tag.local) => {
                (base.to_string(), Some(state.to_string()))
            }
            _ => (tag.local.clone(), None),
        };
        // Any inline `fx:Component` property value is wrapped in a
        // `ClassFactory` (`InlineComponentBuilder.java:50-54`), not
        // just `itemRenderer` (`itemEditor` included). Scoped inline
        // values keep the plain assignment (recorded gap: no corpus
        // case exercises them).
        if super::super::renderers::inline_factory_assignment(
            self, target, &prop, children, lines, tag.line,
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
                    let ty = super::super::values::resolved_value_type(&prop, info.as_ref());
                    if let Some(expr) = self.attr_embed_expr(&t, ty.as_deref()) {
                        self.emit_named_value(
                            lines,
                            target,
                            &prop,
                            &super::super::genco_render::raw(&expr),
                            scoped.as_ref(),
                            member,
                        );
                    } else {
                        let (name, expr) = super::super::values::prop_assignment(
                            &prop,
                            &t,
                            info.as_ref(),
                            self.is_fxg,
                        );
                        self.emit_named_value(
                            lines,
                            target,
                            &name,
                            &super::super::genco_render::raw(&expr),
                            scoped.as_ref(),
                            member,
                        );
                    }
                }
            }
            [single] => {
                let expr = self.inline_value(single.node, &single.chain)?;
                if super::super::names::is_array_prop(&prop, info.as_ref()) {
                    // Array-typed properties wrap even one child (and the
                    // materialized array consumes a number, like the
                    // reference).
                    let _ = self.next_num("Array");
                    self.emit_named_value(
                        lines,
                        target,
                        &prop,
                        &super::super::genco_render::array_tokens(&[expr]),
                        scoped.as_ref(),
                        member,
                    );
                } else {
                    self.emit_named_value(lines, target, &prop, &expr, scoped.as_ref(), member);
                }
            }
            many => {
                // An implicit array of children consumes a number.
                let _ = self.next_num("Array");
                let mut parts = Vec::new();
                for child in many {
                    parts.push(self.inline_value(child.node, &child.chain)?);
                }
                self.emit_named_value(
                    lines,
                    target,
                    &prop,
                    &super::super::genco_render::array_tokens(&parts),
                    scoped.as_ref(),
                    member,
                );
            }
        }
        Ok(())
    }

    /// Emit one named-property assignment, or — for a scoped element
    /// (`prop.state`) — one `SetProperty` override per expanded state
    /// targeting the owner component's symbol (`member`; `None` is
    /// the document root, `StatesModel.java:1674-1677`).
    fn emit_named_value(
        &mut self,
        lines: &mut Vec<genco_lang_as3::Tokens>,
        target: &str,
        prop: &str,
        expr: &genco_lang_as3::Tokens,
        scoped: Option<&String>,
        member: Option<&str>,
    ) {
        match scoped {
            Some(state) => {
                let expr_text = super::super::genco_render::render_line(expr);
                self.push_scoped_named_value(member, state, prop, &expr_text);
            }
            None => lines.push(quote!($target.$prop = $expr;)),
        }
    }
}
