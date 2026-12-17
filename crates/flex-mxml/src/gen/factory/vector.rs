//! `fx:Vector` supporting functions (`_Class__ElemT_N_i()` literal and
//! fixed-size forms, mirroring the reference `Vector` generation).

use crate::dom::{Attribute, Node, Tag};

use super::super::GenError;
use super::super::values::escape_as3_string;

impl super::super::Codegen<'_> {
    /// `fx:Vector` value: a `__AS3__.vec.Vector.<T>` supporting
    /// function named after the element type (`_Main__String_1_i`).
    /// Fixed vectors pre-size then assign per index; unfixed vectors
    /// use the `<T>[…]` literal form (reference shapes).
    pub(crate) fn support_vector(
        &mut self,
        tag: &Tag,
        attributes: &[Attribute],
        children: &[Node],
        id: Option<String>,
        state_filtered: bool,
    ) -> Result<String, GenError> {
        let elem_ty = super::super::exprs::attr_value(attributes, "type")
            .unwrap_or_else(|| "Object".to_string());
        let elem_short = elem_ty.rsplit('.').next().unwrap_or("Object").to_string();
        let ty = format!("__AS3__.vec.Vector.<{elem_ty}>");
        let fixed = super::super::exprs::attr_value(attributes, "fixed")
            .is_some_and(|v| v.eq_ignore_ascii_case("true"));
        let short = format!("_{elem_short}_");
        let n = self.next_num(&short);
        let class_name = self.opts.class_name.clone();
        let auto = id.is_none() && super::attrs::is_endpoint(attributes);
        let member = id.or_else(|| auto.then(|| format!("_{class_name}_{short}{n}")));
        let suffix = if member.is_some() { "i" } else { "c" };
        let fname = format!("_{class_name}_{short}{n}_{suffix}");
        if let Some(name) = &member {
            // Filtered vector elements are state-ensured models
            // (`StatesModel.java:227-231`); see factory/mod.rs.
            self.declare(name, &ty, auto, auto && state_filtered, tag.line)?;
        }
        let mut values: Vec<String> = Vec::new();
        for fc in super::super::flatten(children) {
            match fc.node {
                Node::Text(t) if t.trim().is_empty() => {}
                Node::Text(t) => {
                    values.push(format!("\"{}\"", escape_as3_string(t.trim())));
                }
                _ => values.push(self.inline_value(fc.node, &fc.chain)?),
            }
        }
        let mut lines: Vec<String> = Vec::new();
        if fixed {
            lines.push(format!(
                "var temp : {ty} = new {ty}({}, true);",
                values.len()
            ));
            for (index, value) in values.iter().enumerate() {
                lines.push(format!("temp[{index}] = {value};"));
            }
        } else {
            lines.push(format!(
                "var temp : {ty} = new <{elem_short}>[{}];",
                values.join(", ")
            ));
        }
        if let Some(name) = &member {
            lines.push(format!("{name} = temp;"));
            lines.push(format!(
                "mx.binding.BindingManager.executeBindings(this, \"{name}\", {name});"
            ));
        }
        lines.push("return temp;".to_string());
        self.support
            .push(super::super::SupportEntry::Def(super::super::SupportDef {
                name: fname.clone(),
                ret: ty,
                body: lines,
                line: tag.line,
                body_lines: Vec::new(),
            }));
        Ok(format!("{fname}()"))
    }
}
