//! Attribute initializers, value literals, and small helpers.

use crate::dom::{Attribute, Node, PrimitiveKind};

use super::manifest::{EVENT_ATTRS, is_component_ns};
use super::values::{escape_as3_string, is_binding_value, value_expr};
use super::{Codegen, GenError};

impl Codegen<'_> {
    /// `fx:Object` / `request` → `{k: v, …}` literal.
    pub(crate) fn object_value(
        &mut self,
        attributes: &[Attribute],
        children: &[Node],
    ) -> Result<(Vec<genco_as3::Tokens>, String), GenError> {
        let mut stmts = Vec::new();
        let mut pairs: Vec<(String, String)> = Vec::new();
        for attr in attributes {
            if self.is_id_attr(attr) {
                continue;
            }
            if is_binding_value(&attr.value) {
                self.comment(&format!(
                    "binding {}=\"{}\" deferred (DataBinding phase)",
                    attr.name, attr.value
                ));
                continue;
            }
            // `@Embed(...)` on `Object` lvalues registers a `:Class`
            // carrier (`AbstractBuilder.embed:171-188`; dynamic
            // property type is `Object`, `AbstractBuilder.java:420`).
            let expr = self
                .attr_embed_expr(&attr.value, Some("Object"))
                .unwrap_or_else(|| value_expr(&attr.value));
            pairs.push((attr.name.clone(), expr));
        }
        for child in children {
            match child {
                Node::Text(t) if t.trim().is_empty() => {}
                Node::Text(t) => {
                    // `<q>flex</q>` text keyed by element name is handled
                    // by the caller; here it can only be stray.
                    self.comment(&format!(
                        "stray text in object deferred: \"{}\"",
                        escape_as3_string(t.trim())
                    ));
                }
                Node::Anonymous {
                    tag,
                    attributes,
                    children,
                } => {
                    // `<q>flex</q>` / nested `<a><b>x</b></a>`.
                    let v = self.anonymous_child_value(attributes, children)?;
                    push_pair(&mut pairs, tag.local.clone(), v.1);
                    stmts.extend(v.0);
                }
                Node::Component {
                    tag,
                    attributes,
                    children,
                } => {
                    // `fx:Object` properties (`<fx:prop1>va</fx:prop1>`)
                    // parse as generic components; fold them as
                    // anonymous key/value pairs.
                    let v = self.anonymous_child_value(attributes, children)?;
                    push_pair(&mut pairs, tag.local.clone(), v.1);
                    stmts.extend(v.0);
                }
                Node::Primitive {
                    kind,
                    attributes,
                    text,
                    line,
                } => {
                    // Typed primitive child of an anonymous object
                    // (`<fx:String>2</fx:String>` inside `<fx:b>`):
                    // handled through `anonymous_child_value` below
                    // (the enclosing element supplies the key); a
                    // bare primitive here keys by its type name.
                    let v = self.primitive_expr(*kind, text, attributes, *line);
                    push_pair(&mut pairs, primitive_type(*kind).to_string(), v);
                }
                // Rvalue kinds are dynamic properties by kind name
                // (`processRValueNodes`, `AbstractBuilder.java:917-1050`).
                _ => {
                    let kind = node_kind(child);
                    if matches!(kind, "Array" | "XML" | "XMLList" | "Model" | "Vector") {
                        let v = self.inline_value(child, &[])?;
                        push_pair(&mut pairs, kind.to_string(), v);
                    } else {
                        return Err(GenError::Unsupported {
                            element: kind.to_string(),
                            production: "parseAnonymousObject",
                        });
                    }
                }
            }
        }
        let lit = pairs
            .iter()
            .map(|(k, v)| format!("{k}: {v}"))
            .collect::<Vec<_>>()
            .join(", ");
        Ok((stmts, format!("{{{lit}}}")))
    }

    /// Value of one anonymous child: text → string, else nested literal.
    pub(crate) fn anonymous_child_value(
        &mut self,
        attributes: &[Attribute],
        children: &[Node],
    ) -> Result<(Vec<genco_as3::Tokens>, String), GenError> {
        let elements: Vec<&Node> = children
            .iter()
            .filter(|c| !matches!(c, Node::Text(_)))
            .collect();
        let text = children.iter().find_map(|c| match c {
            Node::Text(t) if !t.trim().is_empty() => Some(t.trim().to_string()),
            _ => None,
        });
        let anon_free = !elements.iter().any(|e| matches!(e, Node::Anonymous { .. }));
        match (elements.as_slice(), text.as_deref()) {
            ([], Some(t)) if attributes.is_empty() => {
                // Text leaves are `Object`-typed values
                // (`AnonymousObjectGraphBuilder.java:67` via
                // `TextParser.parse`, `TextParser.java:201-208`).
                let expr = self
                    .attr_embed_expr(t, Some("Object"))
                    .unwrap_or_else(|| value_expr(t));
                Ok((Vec::new(), expr))
            }
            // A single typed primitive child (`<fx:b><fx:String>2
            // </fx:String></fx:b>`): the enclosing element's key
            // takes the primitive literal as its value.
            (
                [
                    Node::Primitive {
                        kind,
                        attributes: pattrs,
                        text: ptext,
                        line,
                    },
                ],
                _,
            ) if attributes.is_empty() => {
                Ok((Vec::new(), self.primitive_expr(*kind, ptext, pattrs, *line)))
            }
            // Rvalue route (`processRValueNodes`): element
            // grandchildren are values, array-coerced when several.
            ([head, ..], _) if attributes.is_empty() && anon_free => {
                if elements.len() == 1 && text.is_none() {
                    Ok((Vec::new(), self.inline_value(head, &[])?))
                } else {
                    let mut items = Vec::new();
                    for c in children {
                        match c {
                            Node::Text(t) if !t.trim().is_empty() => {
                                items.push(value_expr(t.trim()));
                            }
                            Node::Text(_) => {}
                            other => items.push(self.inline_value(other, &[])?),
                        }
                    }
                    Ok((Vec::new(), format!("[{}]", items.join(", "))))
                }
            }
            _ => self.object_value(attributes, children),
        }
    }

    /// `parsePrimitive` leaves → AS3 literals: the typed
    /// `TextParser.parseValue` dispatch (`PrimitiveBuilder.java:214-230`
    /// — flags are CDATA-only there, desc is the type name) rendered
    /// through `ValueInitializer.formatExpr`; failures log the same
    /// diagnostics and fall back to the legacy literal so emission
    /// stays total. Empty text keeps the legacy default (Java splits
    /// `<fx:int/>` InitializerRequired from `<fx:int></fx:int>`
    /// InvalidTextForType, and the DOM keeps no text-node presence).
    pub(crate) fn primitive_expr(
        &mut self,
        kind: PrimitiveKind,
        text: &str,
        attributes: &[Attribute],
        line: u32,
    ) -> String {
        let _ = attributes;
        let t = text.trim();
        let ty = primitive_type(kind);
        match super::values::parse_typed_value(t, ty, super::values::TextFlags::default()) {
            Ok(parsed) => {
                // Class-typed values name a class (`ImportGenerator`
                // picks the import up during DOM processing in Java;
                // here, directly).
                if let super::values::ParsedValue::Bare(s) = &parsed
                    && s.contains('.')
                {
                    self.import(s);
                }
                parsed.format_for(ty)
            }
            Err(diags) => {
                if !t.is_empty() {
                    for diag in &diags {
                        self.validation_errors.push(super::model::ValidationError {
                            line,
                            message: diag.message(ty),
                        });
                    }
                }
                match kind {
                    PrimitiveKind::String => format!("\"{}\"", escape_as3_string(t)),
                    PrimitiveKind::Number | PrimitiveKind::Int | PrimitiveKind::UInt => {
                        if t.is_empty() {
                            "0".to_string()
                        } else {
                            t.to_string()
                        }
                    }
                    PrimitiveKind::Boolean => {
                        if t.is_empty() {
                            "false".to_string()
                        } else {
                            t.to_string()
                        }
                    }
                    PrimitiveKind::Class => {
                        if t.contains('.') {
                            self.import(t);
                        }
                        t.to_string()
                    }
                    PrimitiveKind::Function => t.to_string(),
                }
            }
        }
    }
}

/// One pre-scanned `<s:State>` declaration.
#[derive(Debug, Clone)]
pub(crate) struct StateDecl {
    pub(crate) name: String,
    /// Rendered "other" property initializers in document order
    /// (`StatesModel.State.generateDefinitionBody`,
    /// StatesModel.java:1194-1211): every attribute except `name`,
    /// `stateGroups`, `overrides`, `id`, and event attributes
    /// (event initializers are a separate iterator, ibid.:1316-1319).
    pub(crate) props: Vec<(String, String)>,
    /// `stateGroups=` memberships (`InterfaceCompiler.java:1618-1624`
    /// via `TextParser.parseStringList`).
    pub(crate) groups: Vec<String>,
}

/// Pre-scan `<s:states>` property elements for their `State` names, in
/// document order. Runs before the emit walk so `includeIn` and
/// `excludeFrom` resolve even when `<s:states>` comes after the
/// filtered children. Each entry also carries the state's other
/// property initializers (`basedOn`, …) and `stateGroups` memberships
/// (`StatesModel.State.generateDefinitionBody`,
/// StatesModel.java:1194-1227).
pub(crate) fn declared_states(children: &[Node]) -> Vec<StateDecl> {
    fn push_new(states: &mut Vec<StateDecl>, decl: StateDecl) {
        if !states.iter().any(|d| d.name == decl.name) {
            states.push(decl);
        }
    }
    let mut names = Vec::new();
    for child in children {
        match child {
            Node::Component { tag, children, .. }
                if tag.local == "states" && is_component_ns(tag) =>
            {
                for state in children {
                    if let Node::State { attributes, .. } = state {
                        let name = attr_value(attributes, "name").unwrap_or_default();
                        let props = attributes
                            .iter()
                            .filter(|a| {
                                !matches!(
                                    a.name.as_str(),
                                    "name" | "stateGroups" | "overrides" | "id"
                                ) && !EVENT_ATTRS.contains(&a.name.as_str())
                                    && !a.name.contains('.')
                            })
                            .map(|a| (a.name.clone(), value_expr(&a.value)))
                            .collect();
                        let groups = attr_value(attributes, "stateGroups").map_or_default(|v| {
                            v.split(',')
                                .map(|s| s.trim().to_string())
                                .filter(|s| !s.is_empty())
                                .collect()
                        });
                        push_new(
                            &mut names,
                            StateDecl {
                                name,
                                props,
                                groups,
                            },
                        );
                    }
                }
            }
            Node::Component { children, .. }
            | Node::Anonymous { children, .. }
            | Node::Declarations { children, .. }
            | Node::State { children, .. }
            | Node::Array { children, .. }
            | Node::Request { children, .. }
            | Node::HttpService { children, .. }
            | Node::RemoteObject { children, .. }
            | Node::WebService { children, .. }
            | Node::Operation { children, .. }
            | Node::Method { children, .. }
            | Node::Arguments { children, .. }
            | Node::Model { children, .. }
            | Node::Xml { children, .. }
            | Node::XmlList { children, .. }
            | Node::Vector { children, .. }
            | Node::Library { children, .. }
            | Node::Definition { children, .. }
            | Node::Private { children, .. }
            | Node::DesignLayer { children, .. }
            | Node::InlineComponent { children, .. } => {
                for decl in declared_states(children) {
                    push_new(&mut names, decl);
                }
            }
            _ => {}
        }
    }
    names
}

pub(crate) fn attr_value(attributes: &[Attribute], name: &str) -> Option<String> {
    attributes
        .iter()
        .find(|a| a.name == name)
        .map(|a| a.value.clone())
}

pub(crate) fn primitive_type(kind: PrimitiveKind) -> &'static str {
    match kind {
        PrimitiveKind::String => "String",
        PrimitiveKind::Number => "Number",
        PrimitiveKind::Int => "int",
        PrimitiveKind::UInt => "uint",
        PrimitiveKind::Boolean => "Boolean",
        PrimitiveKind::Class => "Class",
        PrimitiveKind::Function => "Function",
    }
}

pub(crate) fn node_kind(node: &Node) -> &'static str {
    match node {
        Node::Application { .. } => "Application",
        Node::Component { .. } | Node::InlineComponent { .. } => "Component",
        Node::Anonymous { .. } => "Anonymous",
        Node::Script { .. } => "Script",
        Node::Style { .. } => "Style",
        Node::Metadata { .. } => "Metadata",
        Node::Declarations { .. } => "Declarations",
        Node::State { .. } => "State",
        Node::Array { .. } => "Array",
        Node::Primitive { .. } => "Primitive",
        Node::Binding { .. } => "Binding",
        Node::HttpService { .. } => "HTTPService",
        Node::RemoteObject { .. } => "RemoteObject",
        Node::WebService { .. } => "WebService",
        Node::Operation { .. } => "operation",
        Node::Method { .. } => "method",
        Node::Arguments { .. } => "arguments",
        Node::Model { .. } => "Model",
        Node::Xml { .. } => "XML",
        Node::XmlList { .. } => "XMLList",
        Node::Vector { .. } => "Vector",
        Node::Library { .. } => "Library",
        Node::Definition { .. } => "Definition",
        Node::Private { .. } => "Private",
        Node::DesignLayer { .. } => "DesignLayer",
        Node::Reparent { .. } => "Reparent",
        Node::Request { .. } => "request",
        Node::Text(_) => "Text",
    }
}

fn push_pair(pairs: &mut Vec<(String, String)>, key: String, value: String) {
    if let Some(existing) = pairs.iter_mut().find(|(k, _)| *k == key) {
        if existing.1.starts_with('[') {
            let len = existing.1.len();
            existing.1.insert_str(len - 1, &format!(", {value}"));
        } else {
            let old = std::mem::take(&mut existing.1);
            existing.1 = format!("[{old}, {value}]");
        }
    } else {
        pairs.push((key, value));
    }
}
