//! RPC default content (split from `factory/content`).

use genco::quote;

use crate::dom::Node;

use super::super::exprs::attr_value;
use super::super::values::escape_as3_string;
use super::super::{Codegen, FlatChild, GenError};

impl Codegen<'_> {
    /// RPC default content (`operations`, `request`/`arguments`);
    /// returns whether the class was handled.
    pub(super) fn emit_rpc_content(
        &mut self,
        lines: &mut Vec<genco_lang_as3::Tokens>,
        target: &str,
        class: &str,
        defaults: &[FlatChild<'_>],
    ) -> Result<bool, GenError> {
        if super::super::manifest::rpc_operation_class(class).is_some() {
            // `operations` was already emitted in the property phase
            // by `fn_body` (see `emit_rpc_operations`).
            return Ok(true);
        }
        if class == "mx.rpc.soap.mxml.Operation" {
            for child in defaults.iter().map(|fc| fc.node) {
                if let Node::Request { children, .. } = child {
                    let (stmts, expr) = self.object_value(&[], children)?;
                    lines.extend(stmts.iter().map(|s| super::super::genco_render::raw(s)));
                    lines.push(quote!($target.request = $expr;));
                }
            }
            return Ok(true);
        }
        if class == "mx.rpc.remoting.mxml.Operation" {
            for child in defaults.iter().map(|fc| fc.node) {
                if let Node::Arguments { children, .. } = child {
                    let (stmts, expr) = self.object_value(&[], children)?;
                    lines.extend(stmts.iter().map(|s| super::super::genco_render::raw(s)));
                    lines.push(quote!($target.arguments = $expr;));
                    // The builder registers `argumentNames` as an
                    // `Array` model (`RemoteObjectBuilder.java:174-176`),
                    // whose construction consumes an `Array` anon
                    // index even though no creator function is emitted
                    // for it (`Model.java:146-147` +
                    // `MxmlDocument.java:814-817,828-835`); later
                    // `Array` numbering follows that consumption.
                    let _ = self.next_num("Array");
                    let names: Vec<String> = children
                        .iter()
                        .filter_map(|c| match c {
                            Node::Anonymous { tag, .. } | Node::Component { tag, .. } => {
                                Some(format!("\"{}\"", escape_as3_string(&tag.local)))
                            }
                            _ => None,
                        })
                        .collect();
                    let joined = names.join(", ");
                    lines.push(quote!($target.argumentNames = [$joined];));
                }
            }
            return Ok(true);
        }
        Ok(false)
    }

    /// Service `operations` assignment, emitted in the property
    /// phase: the builders register the operations object as a
    /// property of the service model before processing children
    /// (`RemoteObjectBuilder.java:71-74`, `WebServiceBuilder.java:69-70`),
    /// so the reference creator body assigns it with the other
    /// properties, ahead of styles and event wiring
    /// (`ValueInitializer.java:804-821`), not in default content.
    pub(super) fn emit_rpc_operations(
        &mut self,
        lines: &mut Vec<genco_lang_as3::Tokens>,
        target: &str,
        class: &str,
        defaults: &[FlatChild<'_>],
    ) -> Result<(), GenError> {
        if let Some(op_class) = super::super::manifest::rpc_operation_class(class) {
            // `operations = {name: _Class_OperationN_c(), …}` (every
            // `<mx:method>`/`<mx:operation>` child becomes a creator,
            // numbered in build order like the reference).
            let mut entries = Vec::new();
            for child in defaults.iter().map(|fc| fc.node) {
                let (Node::Operation {
                    attributes: attrs,
                    children: kids,
                    line: op_line,
                }
                | Node::Method {
                    attributes: attrs,
                    children: kids,
                    line: op_line,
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
                        line: *op_line,
                        body_lines: Vec::new(),
                    }));
                let (body, named_spans, methods) = self.fn_body(
                    op_class,
                    "Operation",
                    n,
                    *op_line,
                    super::super::manifest::MX_NS,
                    attrs,
                    kids,
                    None,
                    &[],
                )?;
                match &mut self.support[slot] {
                    super::super::SupportEntry::Def(def) => {
                        def.body_lines =
                            super::super::SupportDef::lines_for(def.line, body.len(), &named_spans);
                        def.body = body;
                    }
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
                entries.push(quote!($name: $fname()));
            }
            let mut line = super::super::genco_render::raw(target);
            line.append(".operations = {");
            line.append(super::super::genco_render::join_tokens(&entries, ", "));
            line.append("};");
            lines.push(line);
        }
        Ok(())
    }
}
