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
        self.check_declaration_state_attrs(node);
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
                line,
            } => {
                let Some(id) = attr_value(attributes, "id") else {
                    return Ok(());
                };
                let class = super::super::exprs::primitive_type(*kind);
                self.import(class);
                let expr = self.primitive_expr(*kind, text, attributes, *line);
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
            } => self.service_decl("HTTPService", attributes, children, *line),
            Node::RemoteObject {
                attributes,
                children,
                line,
            } => self.service_decl("RemoteObject", attributes, children, *line),
            Node::WebService {
                attributes,
                children,
                line,
            } => self.service_decl("WebService", attributes, children, *line),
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
            Node::Xml {
                attributes,
                children,
                ..
            }
            | Node::XmlList {
                attributes,
                children,
                ..
            } => {
                let Some(id) = attr_value(attributes, "id") else {
                    return Ok(());
                };
                self.xml_roots.insert(id.clone());
                if !self.xml_literal_decl(node, &id, attributes, children)? {
                    self.stub_object_decl(&id)?;
                }
                Ok(())
            }
            Node::Model { attributes, .. }
            | Node::Operation { attributes, .. }
            | Node::Method { attributes, .. }
            | Node::Arguments { attributes, .. }
            | Node::Definition { attributes, .. }
            | Node::Reparent { attributes, .. }
            | Node::DesignLayer { attributes, .. } => {
                // Faceless declarations with an `id` need a member so
                // bindings (`{m1.name}`, `{xdoc.a.b}`) resolve in the
                // generated AS3; the value is a stub — the reference
                // materializes real `Model`/`Vector` objects, but the
                // port only needs a compilable declaration here
                // (tag sizes still diverge downstream, owned elsewhere).
                let Some(id) = attr_value(attributes, "id") else {
                    return Ok(());
                };
                self.stub_object_decl(&id)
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
    ) -> Result<(), GenError> {
        let id = attr_value(attributes, "id");
        let Some(key) = id.clone() else {
            return Ok(());
        };
        let tag = crate::dom::Tag {
            prefix: "mx".to_string(),
            local: local.to_string(),
            namespace: super::super::manifest::MX_NS.to_string(),
            line,
            col: 0,
        };
        let mark = self.support.len();
        let call = self.support_component(&tag, attributes, children, id)?;
        self.decl_calls.insert(key.clone(), format!("{call};"));
        let built: Vec<super::super::SupportEntry> = self.support.drain(mark..).collect();
        self.decl_defs.entry(key).or_default().extend(built);
        Ok(())
    }

    /// Object-stub declaration for faceless declarations whose
    /// reference initializers the port does not materialize yet.
    fn stub_object_decl(&mut self, id: &str) -> Result<(), GenError> {
        self.declare(id, "Object", false, false, 0)?;
        let n = self.next_num("Object");
        let class_name = self.opts.class_name.clone();
        let fname = format!("_{class_name}_Object{n}_i");
        self.support
            .push(super::super::SupportEntry::Def(super::super::SupportDef {
                name: fname.clone(),
                ret: "Object".to_string(),
                body: vec![format!("{id} = new Object();"), "return null;".to_string()],
            }));
        self.decl_calls
            .insert(id.to_string(), format!("{fname}();"));
        if let Some(def) = self.support.pop() {
            self.decl_defs.entry(id.to_string()).or_default().push(def);
        }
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
            (true, _) => ("XMLList", "XMLList", format!("<>{serialized}</>")),
            (false, true) => ("XML", "XML", serialized),
            (false, false) => (
                "flash.xml.XMLNode",
                "XMLNode",
                format!(
                    "mx.utils.XMLUtil.createXMLDocument(\"{}\").firstChild",
                    fixup_xml_string(&serialized)
                ),
            ),
        };
        if !e4x && !is_list {
            self.import("flash.xml.XMLNode");
            self.import("mx.utils.XMLUtil");
            self.import("mx.rpc.xml.NamespaceUtil");
        }
        self.declare(id, ty, false, false, 0)?;
        let n = self.next_num(short);
        let class_name = self.opts.class_name.clone();
        let fname = format!("_{class_name}_{short}{n}_i");
        self.support
            .push(super::super::SupportEntry::Def(super::super::SupportDef {
                name: fname.clone(),
                ret: ty.to_string(),
                body: vec![
                    format!("var temp : {ty} = {expr};"),
                    format!("{id} = temp;"),
                    format!("mx.binding.BindingManager.executeBindings(this, \"{id}\", {id});"),
                    "return temp;".to_string(),
                ],
            }));
        self.decl_calls
            .insert(id.to_string(), format!("{fname}();"));
        if let Some(def) = self.support.pop() {
            self.decl_defs.entry(id.to_string()).or_default().push(def);
        }
        Ok(true)
    }
}

/// Serialize `fx:XML` content the way the reference builders do:
/// elements as `<name attr="value">…</name>` (empty elements expand
/// to a start/end pair), text verbatim (CDATA sections arrive as
/// text). `None` for shapes outside the faithful subset: other
/// node kinds, prefixed (namespaced) elements/attributes, or any
/// binding-expression braces.
fn ser_xml_node(node: &Node) -> Option<String> {
    use std::fmt::Write as _;
    match node {
        Node::Text(t) => {
            if t.contains('{') {
                None
            } else {
                Some(t.clone())
            }
        }
        Node::Anonymous {
            tag,
            attributes,
            children,
        } => {
            if !tag.prefix.is_empty() {
                return None;
            }
            let mut out = format!("<{}", tag.local);
            for a in attributes {
                if a.name.contains(':') || a.value.contains('{') {
                    return None;
                }
                let _ = write!(out, " {}=\"{}\"", a.name, a.value);
            }
            out.push('>');
            for child in children {
                out.push_str(&ser_xml_node(child)?);
            }
            let _ = write!(out, "</{}>", tag.local);
            Some(out)
        }
        _ => None,
    }
}

/// `ValueInitializer.fixupXMLString`: drop `\r`, escape `\n`, and
/// `\"` for the `createXMLDocument` string literal.
fn fixup_xml_string(orig: &str) -> String {
    let mut out = String::with_capacity(orig.len());
    for c in orig.chars() {
        match c {
            '\r' => {}
            '\n' => out.push_str("\\n"),
            '"' => out.push_str("\\\""),
            _ => out.push(c),
        }
    }
    out
}
