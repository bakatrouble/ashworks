//! Default content and inline values for the Spark factory path.

use crate::dom::{Node, Tag};

use super::super::exprs::{attr_value, node_kind};
use super::super::manifest::{is_collection_class, is_object_literal};
use super::super::names::is_simple_document_source;
use super::super::values::escape_as3_string;
use super::super::{Codegen, ContentSibling, GenError, content_sibling_id};
impl Codegen<'_> {
    /// Default-content children of `target` with class `class`.
    #[allow(
        clippy::cognitive_complexity,
        reason = "one branch per container shape (service, collection, factory, mxmlContent), mirroring the reference content emitter"
    )]
    #[allow(
        clippy::too_many_arguments,
        reason = "threads the owning member (AddItems destination) beside the content view"
    )]
    #[allow(
        clippy::too_many_lines,
        reason = "one branch per container shape (service, collection, factory, mxmlContent), mirroring the reference content emitter"
    )]
    pub(crate) fn emit_default_content(
        &mut self,
        lines: &mut Vec<String>,
        target: &str,
        class: &str,
        defaults: Vec<&Node>,
        member: Option<&str>,
    ) -> Result<(), GenError> {
        if self.emit_rpc_content(lines, target, class, &defaults)? {
            return Ok(());
        }
        if class == "mx.rpc.http.mxml.HTTPService" {
            for child in defaults {
                if let Node::Request { children } = child {
                    let (mut stmts, expr) = self.object_value(&[], children)?;
                    lines.append(&mut stmts);
                    lines.push(format!("{target}.request = {expr};"));
                }
            }
            return Ok(());
        }
        if is_collection_class(class) || class == "Array" {
            // `ArrayCollection` et al take `source` items; a bare `Array`
            // value assigns the literal.
            let mut items: Vec<String> = Vec::new();
            let mut texts: Vec<String> = Vec::new();
            for child in defaults {
                match child {
                    Node::Text(t) if !t.trim().is_empty() => texts.push(t.trim().to_string()),
                    Node::Text(_) | Node::State { .. } => {}
                    _ => items.push(self.inline_value(child)?),
                }
            }
            if !texts.is_empty() && items.is_empty() {
                lines.push(format!(
                    "{target}.text = \"{}\";",
                    escape_as3_string(&texts.join(" "))
                ));
                return Ok(());
            }
            if is_collection_class(class) {
                if !items.is_empty() {
                    lines.push(format!("{target}.source = [{}];", items.join(", ")));
                }
            } else if !items.is_empty() {
                lines.push(format!("{target} = [{}];", items.join(", ")));
            }
        } else if super::super::names::uses_content_factory(self.component_info_for(class).as_ref())
        {
            // Pre-order: reserve the number, build items, insert the
            // definition before them.
            let n = self.next_num("Array");
            let class_name = self.opts.class_name.clone();
            let fname = format!("_{class_name}_Array{n}_c");
            let mark = self.support.len();
            let mut sub_items: Vec<String> = Vec::new();
            let mut preceding: Vec<ContentSibling> = Vec::new();
            for child in defaults {
                match child {
                    Node::Text(t) if !t.trim().is_empty() => {
                        sub_items.push(format!("\"{}\"", escape_as3_string(t.trim())));
                    }
                    Node::Text(_) | Node::State { .. } => {}
                    Node::Component {
                        tag,
                        attributes,
                        children,
                    } if self.is_state_filtered(tag, attributes, children) => {
                        // Items-component parents drop `propertyName`
                        // (StatesModel.java:254-259); the destination
                        // is the parent model itself.
                        self.emit_filtered(
                            tag,
                            attributes,
                            children,
                            member.map(str::to_string),
                            None,
                            &preceding,
                        )?;
                        preceding.push(ContentSibling {
                            id: attr_value(attributes, "id").unwrap_or_default(),
                            state_specific: true,
                        });
                    }
                    _ => {
                        let call = self.inline_value(child)?;
                        if let Node::Component { attributes, .. } = child
                            && let Some(id) = content_sibling_id(attributes, &call)
                        {
                            preceding.push(ContentSibling {
                                id,
                                state_specific: false,
                            });
                        }
                        sub_items.push(call);
                    }
                }
            }
            if sub_items.is_empty() {
                // No default content: no factory.
            } else {
                self.support.insert(
                    mark,
                    super::super::SupportEntry::Def(super::super::SupportDef {
                        name: fname.clone(),
                        ret: "Array".to_string(),
                        body: vec![
                            format!("var temp : Array = [{}];", sub_items.join(", ")),
                            "return temp;".to_string(),
                        ],
                    }),
                );
                lines.push(format!(
                    "{target}.mxmlContentFactory = new mx.core.DeferredInstanceFromFunction({fname});"
                ));
            }
        } else {
            self.emit_default_property_content(lines, target, class, defaults, member)?;
        }
        Ok(())
    }
    /// RPC default content (`operations`, `request`/`arguments`);
    /// returns whether the class was handled.
    fn emit_rpc_content(
        &mut self,
        lines: &mut Vec<String>,
        target: &str,
        class: &str,
        defaults: &[&Node],
    ) -> Result<bool, GenError> {
        if let Some(op_class) = super::super::manifest::rpc_operation_class(class) {
            // `operations = {name: _Class_OperationN_c(), …}` (every
            // `<mx:method>`/`<mx:operation>` child becomes a creator,
            // numbered in build order like the reference).
            let mut entries = Vec::new();
            for child in defaults.iter().copied() {
                let (Node::Operation {
                    attributes: attrs,
                    children: kids,
                }
                | Node::Method {
                    attributes: attrs,
                    children: kids,
                }) = child
                else {
                    continue;
                };
                let Some(name) = attr_value(attrs, "name") else {
                    continue;
                };
                self.import(op_class);
                let n = self.next_num("Operation");
                let class_name = self.opts.class_name.clone();
                let fname = format!("_{class_name}_Operation{n}_c");
                let slot = self.support.len();
                self.support
                    .push(super::super::SupportEntry::Def(super::super::SupportDef {
                        name: fname.clone(),
                        ret: op_class.to_string(),
                        body: Vec::new(),
                    }));
                let (body, methods) =
                    self.fn_body(op_class, "Operation", n, 0, attrs, kids, None)?;
                match &mut self.support[slot] {
                    super::super::SupportEntry::Def(def) => def.body = body,
                    super::super::SupportEntry::Method(_) => {
                        return Err(GenError::Unsupported {
                            element: fname,
                            production: "supportComponent",
                        });
                    }
                }
                for method in methods {
                    self.support
                        .push(super::super::SupportEntry::Method(method));
                }
                entries.push(format!("{name}: {fname}()"));
            }
            lines.push(format!("{target}.operations = {{{}}};", entries.join(", ")));
            return Ok(true);
        }
        if class == "mx.rpc.soap.mxml.Operation" {
            for child in defaults.iter().copied() {
                if let Node::Request { children } = child {
                    let (mut stmts, expr) = self.object_value(&[], children)?;
                    lines.append(&mut stmts);
                    lines.push(format!("{target}.request = {expr};"));
                }
            }
            return Ok(true);
        }
        if class == "mx.rpc.remoting.mxml.Operation" {
            for child in defaults.iter().copied() {
                if let Node::Arguments { children, .. } = child {
                    let (mut stmts, expr) = self.object_value(&[], children)?;
                    lines.append(&mut stmts);
                    lines.push(format!("{target}.arguments = {expr};"));
                    let names: Vec<String> = children
                        .iter()
                        .filter_map(|c| match c {
                            Node::Anonymous { tag, .. } | Node::Component { tag, .. } => {
                                Some(format!("\"{}\"", escape_as3_string(&tag.local)))
                            }
                            _ => None,
                        })
                        .collect();
                    lines.push(format!("{target}.argumentNames = [{}];", names.join(", ")));
                }
            }
            return Ok(true);
        }
        Ok(false)
    }
    /// Inline property value: literals, component functions, arrays
    /// (consuming an `Array` number like the reference).
    pub(crate) fn inline_value(&mut self, node: &Node) -> Result<String, GenError> {
        match node {
            Node::Component {
                tag,
                attributes,
                children,
            } => {
                if Self::is_named_property(node) {
                    return Err(GenError::Unsupported {
                        element: tag.qualified(),
                        production: "parsePropertyElement",
                    });
                }
                if is_object_literal(tag) {
                    let id = attr_value(attributes, "id");
                    if id.is_some() {
                        return self.support_component(tag, attributes, children, id);
                    }
                    // Every `fx:Object` node consumes a number (like the
                    // reference, whose 24 inline objects number the two
                    // id'd ones 25 and 26).
                    let _ = self.next_num("Object");
                    let (_, lit) = self.object_value(attributes, children)?;
                    return Ok(lit);
                }
                let id = attr_value(attributes, "id");
                self.support_component(tag, attributes, children, id)
            }
            Node::Array {
                attributes,
                children,
            } => {
                let id = attr_value(attributes, "id");
                if id.is_some() {
                    let tag = Tag {
                        prefix: String::new(),
                        local: "Array".to_string(),
                        namespace: String::new(),
                        line: 0,
                        col: 0,
                    };
                    return self.support_component(&tag, attributes, children, id);
                }
                let _ = self.next_num("Array");
                self.array_literal(children)
            }
            Node::Anonymous {
                attributes,
                children,
                ..
            } => {
                let (_, lit) = self.object_value(attributes, children)?;
                Ok(lit)
            }
            Node::Primitive {
                kind,
                attributes,
                text,
            } => Ok(self.primitive_expr(*kind, text, attributes)),
            Node::Text(t) => Ok(format!("\"{}\"", escape_as3_string(t.trim()))),
            Node::Binding { .. } => Err(GenError::Unsupported {
                element: "Binding".to_string(),
                production: "parsePropertyValue",
            }),
            // Faceless/service values lower to a stub expression so
            // documents using them stay compilable (exit 0); exact
            // runtime semantics are a later phase.
            Node::State { .. }
            | Node::Model { .. }
            | Node::Xml { .. }
            | Node::XmlList { .. }
            | Node::Vector { .. }
            | Node::RemoteObject { .. }
            | Node::WebService { .. }
            | Node::Operation { .. }
            | Node::Method { .. }
            | Node::Arguments { .. }
            | Node::Library { .. }
            | Node::Definition { .. }
            | Node::Private { .. }
            | Node::DesignLayer { .. }
            | Node::Reparent { .. }
            | Node::InlineComponent { .. } => Ok("null".to_string()),
            _ => Err(GenError::Unsupported {
                element: node_kind(node).to_string(),
                production: "parsePropertyValue",
            }),
        }
    }
    /// Whether a binding source takes the 5-argument form.
    pub(crate) fn binding_is_simple(source: &str) -> bool {
        is_simple_document_source(source)
    }

    /// Inline array literal for `<fx:Array>` (no function).
    pub(crate) fn array_literal(&mut self, children: &[Node]) -> Result<String, GenError> {
        let mut parts = Vec::new();
        for child in children {
            match child {
                Node::Text(t) if t.trim().is_empty() => {}
                Node::Text(t) => {
                    parts.push(format!("\"{}\"", escape_as3_string(t.trim())));
                }
                _ => parts.push(self.inline_value(child)?),
            }
        }
        Ok(format!("[{}]", parts.join(", ")))
    }
}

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
        if tag.local == "itemRenderer"
            && super::super::renderers::inline_factory(self, target, children, lines)?
        {
            return Ok(());
        }
        let elements: Vec<&Node> = children
            .iter()
            .filter(|c| !matches!(c, Node::Text(_)))
            .collect();
        let text = children.iter().find_map(|c| match c {
            Node::Text(t) if !t.trim().is_empty() => Some(t.trim().to_string()),
            _ => None,
        });
        match elements.as_slice() {
            [] => {
                if let Some(t) = text {
                    lines.push(format!(
                        "{target}.{} = \"{}\";",
                        tag.local,
                        escape_as3_string(&t)
                    ));
                }
            }
            [single] => {
                let expr = self.inline_value(single)?;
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
                    parts.push(self.inline_value(child)?);
                }
                lines.push(format!("{target}.{} = [{}];", tag.local, parts.join(", ")));
            }
        }
        Ok(())
    }
}
