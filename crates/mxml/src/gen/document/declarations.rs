//! `Declarations` children: supporting functions plus sorted calls.

use genco::quote;

use super::declarations_xml::{fixup_xml_string, ser_xml_node};
use crate::dom::Node;

use super::super::exprs::attr_value;
use super::super::{Codegen, GenError, LayerInfo, PendingBinding};

impl Codegen<'_> {
    /// Build one declaration: a supporting function plus a sorted
    /// constructor call. Numbering happens here, in document order.
    #[expect(
        clippy::too_many_lines,
        reason = "one match arm per declaration kind, mirroring the reference declaration switch"
    )]
    pub(crate) fn build_declaration(
        &mut self,
        node: &Node,
        chain: &[LayerInfo],
    ) -> Result<(), GenError> {
        self.check_declaration_state_attrs(node);
        match node {
            Node::Component {
                tag,
                attributes,
                children,
            } => {
                let id = self.id_value(attributes);
                let mark = self.support.len();
                let call =
                    self.support_component(tag, attributes, children, id.clone(), false, chain)?;
                let call_text = super::super::genco_render::render_line(&call);
                let fname = call_text
                    .strip_suffix("()")
                    .unwrap_or(&call_text)
                    .to_string();
                let key = id.unwrap_or(fname);
                self.decl_calls.insert(key.clone(), quote!($call;));
                // Move the just-built definition into the per-id buffer.
                // Declaration factories map exactly like visual-content
                // factories in the reference AST mode (default;
                // `CompilerConfiguration.java:3132`): every factory
                // line and the ctor declaration call carry the
                // declaring element's line (bin-SDK ABC probe:
                // `_ProbeDecl_Button1_i` flushes the element line per
                // statement, ctor call flushes it too). The earlier
                // root-line/unmapped reading came from a
                // Velocity-text-mode probe
                // (`-compiler.generate-abstract-syntax-tree=false`),
                // whose DualMode map never sees factory bodies.
                let built: Vec<super::super::SupportEntry> = self.support.drain(mark..).collect();
                self.decl_defs.entry(key).or_default().extend(built);
                Ok(())
            }
            Node::Array {
                attributes,
                children,
                line,
            } => {
                let id = self.id_value(attributes);
                let tag = crate::dom::Tag {
                    prefix: String::new(),
                    local: "Array".to_string(),
                    namespace: String::new(),
                    line: *line,
                    col: 0,
                    end_line: *line,
                };
                let mark = self.support.len();
                let call =
                    self.support_component(&tag, attributes, children, id.clone(), false, chain)?;
                let call_text = super::super::genco_render::render_line(&call);
                let fname = call_text
                    .strip_suffix("()")
                    .unwrap_or(&call_text)
                    .to_string();
                let key = id.unwrap_or(fname);
                self.decl_calls.insert(key.clone(), quote!($call;));
                let built: Vec<super::super::SupportEntry> = self.support.drain(mark..).collect();
                self.decl_defs.entry(key).or_default().extend(built);
                Ok(())
            }
            Node::Vector {
                attributes,
                children,
                line,
            } => {
                let id = self.id_value(attributes);
                let tag = crate::dom::Tag {
                    prefix: String::new(),
                    local: "Vector".to_string(),
                    namespace: String::new(),
                    line: *line,
                    col: 0,
                    end_line: *line,
                };
                let mark = self.support.len();
                let call =
                    self.support_component(&tag, attributes, children, id.clone(), false, chain)?;
                let call_text = super::super::genco_render::render_line(&call);
                let fname = call_text
                    .strip_suffix("()")
                    .unwrap_or(&call_text)
                    .to_string();
                let key = id.unwrap_or(fname);
                self.decl_calls.insert(key.clone(), quote!($call;));
                let built: Vec<super::super::SupportEntry> = self.support.drain(mark..).collect();
                self.decl_defs.entry(key).or_default().extend(built);
                Ok(())
            }
            Node::Primitive {
                kind,
                attributes,
                text,
                line,
            } => {
                let Some(id) = self.id_value(attributes) else {
                    return Ok(());
                };
                let class = super::super::exprs::primitive_type(*kind);
                self.import(class);
                let expr = self.primitive_expr(*kind, text, attributes, *line);
                // `PrimitiveBuilder` marks every primitive inspectable.
                // The ctor declaration call maps to the primitive
                // element's line (bin-SDK ABC probe, `_String1_i` ctor
                // flush at the element line).
                self.declare(&id, class, false, true, *line)?;
                let n = self.next_num(class);
                let class_name = self.opts.class_name.clone();
                let fname = format!("_{class_name}_{class}{n}_i");
                let id_ref = &id;
                self.support
                    .push(super::super::SupportEntry::Def(super::super::SupportDef {
                        name: fname.clone(),
                        ret: class.to_string(),
                        line: *line,
                        body_lines: Vec::new(),
                        body: vec![
                            quote!(var temp : $class = $expr;),
                            quote!($id_ref = temp;),
                            quote!(mx.binding.BindingManager.executeBindings(this, $(super::super::genco_render::quoted(&id)), $id_ref);),
                            super::super::genco_render::raw("return temp;"),
                        ],
                    }));
                self.decl_calls.insert(id.clone(), quote!($fname();));
                if let Some(def) = self.support.pop() {
                    self.decl_defs.entry(id).or_default().push(def);
                }
                Ok(())
            }
            Node::HttpService {
                attributes,
                children,
                line,
            } => self.service_decl("HTTPService", attributes, children, *line, chain),
            Node::RemoteObject {
                attributes,
                children,
                line,
            } => self.service_decl("RemoteObject", attributes, children, *line, chain),
            Node::WebService {
                attributes,
                children,
                line,
            } => self.service_decl("WebService", attributes, children, *line, chain),
            Node::Binding { attributes, line } => {
                let source = super::super::values::strip_braces(
                    &attr_value(attributes, "source").unwrap_or_default(),
                );
                let dest = attr_value(attributes, "destination").unwrap_or_default();
                if !source.is_empty() && !dest.is_empty() {
                    self.has_binding_tags = true;
                    self.bindings.push(PendingBinding {
                        source: super::super::genco_render::raw(&source),
                        dest: super::super::genco_render::raw(&dest),
                        explicit_setter: true,
                        two_way: if attr_value(attributes, "twoWay").as_deref() == Some("true") {
                            super::super::TwoWayDest::FxRootOnly
                        } else {
                            super::super::TwoWayDest::None
                        },
                        line: *line,
                    });
                }
                Ok(())
            }
            Node::Xml {
                attributes,
                children,
                line,
            }
            | Node::XmlList {
                attributes,
                children,
                line,
            } => {
                let Some(id) = self.id_value(attributes) else {
                    return Ok(());
                };
                self.xml_roots.insert(id.clone());
                if !self.xml_literal_decl(node, &id, attributes, children, *line)? {
                    self.stub_object_decl(&id, *line)?;
                }
                Ok(())
            }
            Node::Model {
                attributes,
                children,
                line,
            } => self.model_decl(attributes, children, *line),
            Node::Operation {
                attributes, line, ..
            }
            | Node::Method {
                attributes, line, ..
            }
            | Node::Arguments {
                attributes, line, ..
            }
            | Node::Definition {
                attributes, line, ..
            }
            | Node::Reparent {
                attributes, line, ..
            }
            | Node::DesignLayer {
                attributes, line, ..
            } => {
                // Faceless declarations with an `id` need a member so
                // bindings (`{xdoc.a.b}`) resolve in the generated
                // AS3; the value is a stub — the reference
                // materializes real objects, but the port only needs
                // a compilable declaration here (tag sizes still
                // diverge downstream, owned elsewhere).
                let Some(id) = self.id_value(attributes) else {
                    return Ok(());
                };
                self.stub_object_decl(&id, *line)
            }
            Node::InlineComponent {
                attributes,
                children,
                line,
            } => {
                super::super::renderers::declaration_inline_unit(self, attributes, children, *line)
            }
            _ => Ok(()),
        }
    }

    /// RPC service declaration (`HTTPService` / `RemoteObject` /
    /// `WebService`): materialized through the component factory
    /// path like any id'd component (real class, attributes, and —
    /// for the latter two — the `operations` object built by
    /// `emit_default_content`).
    fn service_decl(
        &mut self,
        local: &str,
        attributes: &[crate::dom::Attribute],
        children: &[Node],
        line: u32,
        chain: &[LayerInfo],
    ) -> Result<(), GenError> {
        let id = self.id_value(attributes);
        let Some(key) = id.clone() else {
            return Ok(());
        };
        let tag = crate::dom::Tag {
            prefix: "mx".to_string(),
            local: local.to_string(),
            namespace: super::super::manifest::MX_NS.to_string(),
            line,
            col: 0,
            end_line: line,
        };
        let mark = self.support.len();
        let call = self.support_component(&tag, attributes, children, id, false, chain)?;
        self.decl_calls.insert(key.clone(), quote!($call;));
        let built: Vec<super::super::SupportEntry> = self.support.drain(mark..).collect();
        self.decl_defs.entry(key).or_default().extend(built);
        Ok(())
    }

    /// Materialized `fx:XML`/`fx:XMLList` initializer (reference
    /// `ValueInitializer.asXmlLiteral`/`asXMLList`): E4X format
    /// (absent or `e4x`) emits an AS3 XML literal typed `XML`; any
    /// other `format` emits `flash.xml.XMLNode` via
    /// `XMLUtil.createXMLDocument("...").firstChild`; lists emit
    /// `<><value></>` literals. Returns `false` (caller keeps the
    /// stub) for external `source` content, unexpected attributes,
    /// or content the serializer cannot reproduce faithfully
    /// (namespaced markup, binding expressions).
    fn xml_literal_decl(
        &mut self,
        node: &Node,
        id: &str,
        attributes: &[crate::dom::Attribute],
        children: &[Node],
        line: u32,
    ) -> Result<bool, GenError> {
        let is_list = matches!(node, Node::XmlList { .. });
        if attr_value(attributes, "source").is_some() {
            return Ok(false);
        }
        let allowed: &[&str] = if is_list { &["id"] } else { &["id", "format"] };
        if attributes
            .iter()
            .any(|a| !allowed.contains(&a.name.as_str()))
        {
            return Ok(false);
        }
        let serialized = if is_list {
            if children.is_empty() {
                return Ok(false);
            }
            let mut out = String::new();
            for child in children {
                match ser_xml_node(child) {
                    Some(s) => out.push_str(&s),
                    None => return Ok(false),
                }
            }
            out
        } else {
            if children.len() != 1 || !matches!(children[0], Node::Anonymous { .. }) {
                return Ok(false);
            }
            match ser_xml_node(&children[0]) {
                Some(s) => s,
                None => return Ok(false),
            }
        };
        let e4x = attr_value(attributes, "format").is_none_or(|f| f.eq_ignore_ascii_case("e4x"));
        let (ty, short, expr) = match (is_list, e4x) {
            (true, _) => {
                let mut tokens = super::super::genco_render::raw("<>");
                tokens.append(serialized.as_str());
                tokens.append("</>");
                ("XMLList", "XMLList", tokens)
            }
            (false, true) => ("XML", "XML", super::super::genco_render::raw(&serialized)),
            (false, false) => {
                let mut tokens =
                    super::super::genco_render::raw("mx.utils.XMLUtil.createXMLDocument(\"");
                tokens.append(fixup_xml_string(&serialized).as_str());
                tokens.append("\").firstChild");
                ("flash.xml.XMLNode", "XMLNode", tokens)
            }
        };
        if !e4x && !is_list {
            self.import("flash.xml.XMLNode");
            self.import("mx.utils.XMLUtil");
            self.import("mx.rpc.xml.NamespaceUtil");
        }
        // Factory and ctor-call lines map to the XML element's line
        // (bin-SDK ABC probe, `_XML1_i`).
        self.declare(id, ty, false, false, line)?;
        let n = self.next_num(short);
        let class_name = self.opts.class_name.clone();
        let fname = format!("_{class_name}_{short}{n}_i");
        self.support
            .push(super::super::SupportEntry::Def(super::super::SupportDef {
                name: fname.clone(),
                ret: ty.to_string(),
                body: vec![
                    quote!(var temp : $ty = $expr;),
                    quote!($id = temp;),
                    quote!(mx.binding.BindingManager.executeBindings(this, $(super::super::genco_render::quoted(id)), $id);),
                    super::super::genco_render::raw("return temp;"),
                ],
                line,
                body_lines: Vec::new(),
            }));
        self.decl_calls.insert(id.to_string(), quote!($fname();));
        if let Some(def) = self.support.pop() {
            self.decl_defs.entry(id.to_string()).or_default().push(def);
        }
        Ok(true)
    }
}
