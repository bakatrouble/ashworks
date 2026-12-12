//! `Declarations` children: supporting functions plus sorted calls.

use crate::dom::Node;

use super::super::exprs::attr_value;
use super::super::{Codegen, GenError, PendingBinding};

impl Codegen<'_> {
    /// Build one declaration: a supporting function plus a sorted
    /// constructor call. Numbering happens here, in document order.
    #[allow(
        clippy::too_many_lines,
        reason = "one match arm per declaration kind, mirroring the reference declaration switch"
    )]
    pub(crate) fn build_declaration(&mut self, node: &Node) -> Result<(), GenError> {
        match node {
            Node::Component {
                tag,
                attributes,
                children,
            } => {
                let id = attr_value(attributes, "id");
                let mark = self.support.len();
                let call = self.support_component(tag, attributes, children, id.clone())?;
                let fname = call.strip_suffix("()").unwrap_or(&call).to_string();
                let key = id.unwrap_or(fname);
                self.decl_calls.insert(key.clone(), format!("{call};"));
                // Move the just-built definition into the per-id buffer.
                let built: Vec<super::super::SupportEntry> = self.support.drain(mark..).collect();
                self.decl_defs.entry(key).or_default().extend(built);
                Ok(())
            }
            Node::Array {
                attributes,
                children,
            } => {
                let id = attr_value(attributes, "id");
                let tag = crate::dom::Tag {
                    prefix: String::new(),
                    local: "Array".to_string(),
                    namespace: String::new(),
                    line: 0,
                    col: 0,
                };
                let mark = self.support.len();
                let call = self.support_component(&tag, attributes, children, id.clone())?;
                let fname = call.strip_suffix("()").unwrap_or(&call).to_string();
                let key = id.unwrap_or(fname);
                self.decl_calls.insert(key.clone(), format!("{call};"));
                let built: Vec<super::super::SupportEntry> = self.support.drain(mark..).collect();
                self.decl_defs.entry(key).or_default().extend(built);
                Ok(())
            }
            Node::Vector {
                attributes,
                children,
                line,
            } => {
                let id = attr_value(attributes, "id");
                let tag = crate::dom::Tag {
                    prefix: String::new(),
                    local: "Vector".to_string(),
                    namespace: String::new(),
                    line: *line,
                    col: 0,
                };
                let mark = self.support.len();
                let call = self.support_component(&tag, attributes, children, id.clone())?;
                let fname = call.strip_suffix("()").unwrap_or(&call).to_string();
                let key = id.unwrap_or(fname);
                self.decl_calls.insert(key.clone(), format!("{call};"));
                let built: Vec<super::super::SupportEntry> = self.support.drain(mark..).collect();
                self.decl_defs.entry(key).or_default().extend(built);
                Ok(())
            }
            Node::Primitive {
                kind,
                attributes,
                text,
            } => {
                let Some(id) = attr_value(attributes, "id") else {
                    return Ok(());
                };
                let class = super::super::exprs::primitive_type(*kind);
                self.import(class);
                let expr = self.primitive_expr(*kind, text, attributes);
                // `PrimitiveBuilder` marks every primitive inspectable.
                self.declare(&id, class, false, true, 0)?;
                let n = self.next_num(class);
                let class_name = self.opts.class_name.clone();
                let fname = format!("_{class_name}_{class}{n}_i");
                self.support
                    .push(super::super::SupportEntry::Def(super::super::SupportDef {
                        name: fname.clone(),
                        ret: class.to_string(),
                        body: vec![
                            format!("var temp : {class} = {expr};"),
                            format!("{id} = temp;"),
                            format!(
                                "mx.binding.BindingManager.executeBindings(this, \"{id}\", {id});"
                            ),
                            "return temp;".to_string(),
                        ],
                    }));
                self.decl_calls.insert(id.clone(), format!("{fname}();"));
                if let Some(def) = self.support.pop() {
                    self.decl_defs.entry(id).or_default().push(def);
                }
                Ok(())
            }
            Node::HttpService {
                attributes,
                children,
                line,
            } => {
                let id = attr_value(attributes, "id");
                let Some(key) = id.clone() else {
                    return Ok(());
                };
                let tag = crate::dom::Tag {
                    prefix: "mx".to_string(),
                    local: "HTTPService".to_string(),
                    namespace: super::super::manifest::MX_NS.to_string(),
                    line: *line,
                    col: 0,
                };
                let mark = self.support.len();
                let call = self.support_component(&tag, attributes, children, id)?;
                self.decl_calls.insert(key.clone(), format!("{call};"));
                let built: Vec<super::super::SupportEntry> = self.support.drain(mark..).collect();
                self.decl_defs.entry(key).or_default().extend(built);
                Ok(())
            }
            Node::Binding { attributes } => {
                let source = super::super::values::strip_braces(
                    &attr_value(attributes, "source").unwrap_or_default(),
                );
                let dest = attr_value(attributes, "destination").unwrap_or_default();
                if !source.is_empty() && !dest.is_empty() {
                    self.has_binding_tags = true;
                    self.bindings.push(PendingBinding {
                        source,
                        dest,
                        explicit_setter: true,
                        two_way: if attr_value(attributes, "twoWay").as_deref() == Some("true") {
                            super::super::TwoWayDest::FxRootOnly
                        } else {
                            super::super::TwoWayDest::None
                        },
                    });
                }
                Ok(())
            }
            Node::Model { attributes, .. }
            | Node::Xml { attributes, .. }
            | Node::XmlList { attributes, .. }
            | Node::RemoteObject { attributes, .. }
            | Node::WebService { attributes, .. }
            | Node::Operation { attributes, .. }
            | Node::Method { attributes, .. }
            | Node::Arguments { attributes, .. }
            | Node::Definition { attributes, .. }
            | Node::Reparent { attributes, .. }
            | Node::DesignLayer { attributes, .. } => {
                // Faceless declarations with an `id` need a member so
                // bindings (`{m1.name}`, `{xdoc.a.b}`) resolve in the
                // generated AS3; the value is a stub — the reference
                // materializes real `XML`/`Model`/`Vector` objects, but
                // the port only needs a compilable declaration here
                // (tag sizes still diverge downstream, owned elsewhere).
                let Some(id) = attr_value(attributes, "id") else {
                    return Ok(());
                };
                self.declare(&id, "Object", false, false, 0)?;
                if matches!(super::super::exprs::node_kind(node), "XML" | "XMLList") {
                    self.xml_roots.insert(id.clone());
                }
                let n = self.next_num("Object");
                let class_name = self.opts.class_name.clone();
                let fname = format!("_{class_name}_Object{n}_i");
                self.support
                    .push(super::super::SupportEntry::Def(super::super::SupportDef {
                        name: fname.clone(),
                        ret: "Object".to_string(),
                        body: vec![format!("{id} = new Object();"), "return null;".to_string()],
                    }));
                self.decl_calls.insert(id.clone(), format!("{fname}();"));
                if let Some(def) = self.support.pop() {
                    self.decl_defs.entry(id).or_default().push(def);
                }
                Ok(())
            }
            Node::InlineComponent { attributes, .. } => {
                // `fx:Component` declares an inline class (`className`);
                // record the name so `ClassReference` attributes resolve.
                // The generated stub keeps the unit compilable.
                let key = attr_value(attributes, "className")
                    .or_else(|| attr_value(attributes, "id"))
                    .unwrap_or_default();
                if key.is_empty() {
                    return Ok(());
                }
                self.declare(&key, "Class", false, false, 0)?;
                Ok(())
            }
            _ => Ok(()),
        }
    }
}
