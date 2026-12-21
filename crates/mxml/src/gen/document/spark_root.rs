//! Spark-root emission (`emit_spark_root`): split from `mod.rs`
//! for the layout line cap.

use genco::quote;

use crate::dom::{Attribute, Node};

use super::super::exprs::attr_value;
use super::super::{Codegen, GenError};

impl Codegen<'_> {
    /// Spark root: declarations first (numbered in document order, emitted
    /// sorted by id), then root attributes and content.
    #[expect(
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        clippy::match_same_arms,
        reason = "mirrors the reference root emitter (declarations, named props, content walk); the guard arm cannot merge without changing semantics, and splitting would obscure the port"
    )]
    pub(super) fn emit_spark_root(
        &mut self,
        attributes: &[Attribute],
        children: &[Node],
        root_line: u32,
        root_end_line: u32,
    ) -> Result<(), GenError> {
        for fc in super::super::flatten(children) {
            if let Node::Declarations { children, .. } = fc.node {
                for decl in super::super::flatten(children) {
                    self.build_declaration(decl.node, &decl.chain)?;
                }
            }
        }
        self.collect_root_state_overrides(attributes, root_line);
        for attr in attributes {
            if self.is_state_specific_attr(&attr.name) {
                continue;
            }
            self.root_attr("this", attr, root_line);
        }
        // Named property values first (the builder buffers default
        // content last), then default content: both numbering and
        // definition order follow this split.
        let mut named: Vec<genco_lang_as3::Tokens> = Vec::new();
        for fc in super::super::flatten(children) {
            let child = fc.node;
            match child {
                Node::Component { .. } if Self::is_named_property(child) => {
                    if let Node::Component {
                        tag,
                        children: states_children,
                        ..
                    } = child
                        && tag.local == "states"
                    {
                        // The `states` property value is built as a
                        // synthetic `Array` model like any other
                        // implicit array (`OkCoerceToArray`,
                        // AbstractBuilder.java:949-955), consuming one
                        // `ArrayN` number (`MxmlDocument.ensureId`,
                        // MxmlDocument.java:807-835) even though
                        // `StatesGenerator` renders the array directly.
                        // The explicit-override (2006) path builds
                        // states as ordinary components instead and
                        // is left untouched.
                        if self.explicit_states.is_none()
                            && states_children
                                .iter()
                                .any(|c| matches!(c, Node::State { .. }))
                        {
                            let _ = self.next_num("Array");
                        }
                        continue;
                    }
                    let mut lines = Vec::new();
                    let root_class = self.root_class.clone();
                    self.emit_named_into(&mut lines, "this", child, &root_class, None)?;
                    named.extend(lines.iter().map(|l| super::super::genco_render::raw(l)));
                }
                _ => {}
            }
        }
        for line in named {
            self.root_props_push(line);
        }
        let class = self.root_class.clone();
        // Version < 4 roots route default-property children to
        // `nestedDeclaration` instead of the default property
        // (`DocumentBuilder.defaultPropertyElement`,
        // DocumentBuilder.java:646-664): children are instantiated
        // directly in the constructor, with no deferred factory and
        // no `ArrayN` number consumed.
        let direct_content = self.is_2006;
        let factory = !direct_content
            && super::super::names::uses_content_factory(self.component_info_for(&class).as_ref());
        // Pre-order: the array definition precedes the element
        // definitions, so the number is reserved up front and the
        // definition is inserted before the items built below.
        let array_mark = if factory {
            let n = self.next_num("Array");
            let class_name = self.opts.class_name.clone();
            Some((format!("_{class_name}_Array{n}_c"), self.support.len()))
        } else {
            None
        };
        let mut content: Vec<genco_lang_as3::Tokens> = Vec::new();
        // Default-content siblings built so far, for `AddItems`
        // relative placement of root-level filtered children.
        let mut preceding: Vec<super::super::ContentSibling> = Vec::new();
        for fc in super::super::flatten(children) {
            let child = fc.node;
            match child {
                Node::Declarations { .. }
                | Node::Script { .. }
                | Node::Metadata { .. }
                | Node::Style { .. } => {}
                Node::Component { .. } if Self::is_named_property(child) => {}
                Node::State { .. } => {}
                Node::Library { .. }
                | Node::Definition { .. }
                | Node::Private { .. }
                | Node::DesignLayer { .. }
                | Node::Model { .. }
                | Node::Xml { .. }
                | Node::XmlList { .. }
                | Node::Vector { .. }
                | Node::RemoteObject { .. }
                | Node::WebService { .. }
                | Node::Operation { .. }
                | Node::Method { .. }
                | Node::Arguments { .. }
                | Node::InlineComponent { .. } => {}
                Node::Reparent {
                    attributes, line, ..
                } => {
                    // Root-level reparent (`DocumentBuilder.java:685-689`
                    // analyzes it like a nested declaration): filtered
                    // from the content array (`Array.java:113-122`),
                    // queued for the deferred `AddItems` pass with the
                    // document root as context (destination and
                    // propertyName both null, as for root filtered
                    // children).
                    self.queue_reparent(attributes, *line, None, None, &preceding, false);
                    preceding.push(super::super::ContentSibling {
                        id: attr_value(attributes, "target").unwrap_or_default(),
                        state_specific: true,
                        states: self.sibling_states(attributes),
                    });
                }
                Node::Binding { attributes, line } => {
                    let source = super::super::values::strip_braces(
                        &attr_value(attributes, "source").unwrap_or_default(),
                    );
                    let dest = attr_value(attributes, "destination").unwrap_or_default();
                    if !source.is_empty() && !dest.is_empty() {
                        self.has_binding_tags = true;
                        self.bindings.push(super::super::PendingBinding {
                            source,
                            dest,
                            explicit_setter: true,
                            two_way: if attr_value(attributes, "twoWay").as_deref() == Some("true")
                            {
                                super::super::TwoWayDest::FxRootOnly
                            } else {
                                super::super::TwoWayDest::None
                            },
                            line: *line,
                        });
                    }
                }
                Node::Component {
                    tag,
                    attributes,
                    children,
                } => {
                    if self.is_state_filtered(tag, attributes, children) {
                        self.emit_filtered(
                            tag, attributes, children, None, None, &preceding, false, &fc.chain,
                        )?;
                        preceding.push(super::super::ContentSibling {
                            id: self.id_value(attributes).unwrap_or_default(),
                            state_specific: true,
                            states: self.sibling_states(attributes),
                        });
                    } else {
                        let call = self.inline_value(child, &fc.chain)?;
                        if let Some(id) = super::super::content_sibling_id(self, attributes, &call)
                        {
                            preceding.push(super::super::ContentSibling {
                                id,
                                state_specific: false,
                                states: Vec::new(),
                            });
                        }
                        content.push(super::super::genco_render::raw(&call));
                    }
                }
                _ => {
                    if !matches!(child, Node::Text(_)) {
                        content.push(super::super::genco_render::raw(
                            &self.inline_value(child, &fc.chain)?,
                        ));
                    }
                }
            }
        }
        for method in std::mem::take(&mut self.pending_methods) {
            self.support
                .push(super::super::SupportEntry::Method(method));
        }
        if let Some((fname, mark)) = array_mark {
            let call = super::super::genco_render::array_tokens(&content);
            if !content.is_empty() {
                self.support.insert(
                    mark,
                    super::super::SupportEntry::Def(super::super::SupportDef {
                        name: fname.clone(),
                        ret: "Array".to_string(),
                        body: super::super::genco_render::frag_lines(&[
                            quote!(var temp : Array = $call;),
                            super::super::genco_render::raw("return temp;"),
                        ]),
                        // The synthetic root-content array anchors
                        // at the root tag's close line (bin-SDK ABC
                        // probe: `_ArrayN_c` flushes it per line).
                        line: root_end_line,
                        body_lines: Vec::new(),
                    }),
                );
                self.root_props_push(quote!(this.mxmlContentFactory = new mx.core.DeferredInstanceFromFunction($fname);));
            }
            // An empty content array materializes nothing (the reserved
            // number stays unused); state-filtered children built during
            // the walk keep their own definitions.
        } else if direct_content {
            // Version < 4 (`nestedDeclaration` routing): instantiate
            // each default-content child directly in the constructor
            // properties section, in document order.
            for call in &content {
                self.root_props_push(quote!($call;));
            }
        } else if !content.is_empty() {
            let joined = super::super::genco_render::array_tokens(&content);
            self.root_props_push(quote!(this.mxmlContent = $joined;));
        }
        Ok(())
    }
}
