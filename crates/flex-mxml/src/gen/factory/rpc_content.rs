//! RPC default content (split from `factory/content`).

use crate::dom::Node;

use super::super::exprs::attr_value;
use super::super::values::escape_as3_string;
use super::super::{Codegen, FlatChild, GenError};

impl Codegen<'_> {
    /// RPC default content (`operations`, `request`/`arguments`);
    /// returns whether the class was handled.
    pub(super) fn emit_rpc_content(
        &mut self,
        lines: &mut Vec<String>,
        target: &str,
        class: &str,
        defaults: &[FlatChild<'_>],
    ) -> Result<bool, GenError> {
        if let Some(op_class) = super::super::manifest::rpc_operation_class(class) {
            // `operations = {name: _Class_OperationN_c(), …}` (every
            // `<mx:method>`/`<mx:operation>` child becomes a creator,
            // numbered in build order like the reference).
            let mut entries = Vec::new();
            for child in defaults.iter().map(|fc| fc.node) {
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
                    self.fn_body(op_class, "Operation", n, 0, attrs, kids, None, &[])?;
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
            for child in defaults.iter().map(|fc| fc.node) {
                if let Node::Request { children } = child {
                    let (mut stmts, expr) = self.object_value(&[], children)?;
                    lines.append(&mut stmts);
                    lines.push(format!("{target}.request = {expr};"));
                }
            }
            return Ok(true);
        }
        if class == "mx.rpc.remoting.mxml.Operation" {
            for child in defaults.iter().map(|fc| fc.node) {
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
}
