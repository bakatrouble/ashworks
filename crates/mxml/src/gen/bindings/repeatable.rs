//! `RepeatableBinding` entries (`ClassDefLib.vm` repeatable macro;
//! `ImplementationGenerator.generateRepeatableBinding`,
//! `flex2/compiler/mxml/ImplementationGenerator.java:2207-2240`):
//! a binding whose destination model sits inside one or more
//! repeaters (`BindingExpression.isRepeatable`,
//! `flex2/compiler/mxml/rep/BindingExpression.java:761-763`) takes
//! the two-function form with `instanceIndices` destinations and a
//! `repeaterIndices`-rewritten source
//! (`getRepeatableSourceExpression`, `:626-658`).

use super::super::render::{indented, quoted};
use std::fmt::Write as _;

use super::super::names::binding_dest_type;
use super::super::{Codegen, Emitter, PendingBinding};
use super::style_dest::binding_dest_is_style;

impl Codegen<'_> {
    /// Repeater parents of a binding destination, when the
    /// destination model's member was declared inside repeaters
    /// (the stack recorded at declaration,
    /// `Model.getRepeaterParents`, `Model.java:289-305`).
    pub(super) fn repeatable_parents(&self, dest: &str) -> Option<Vec<String>> {
        let first = dest.split('.').next()?;
        if first.is_empty() || first == "this" {
            return None;
        }
        let parents = self.member_rep_parents.get(first)?;
        (!parents.is_empty()).then(|| parents.clone())
    }

    /// `getRepeatableSourceExpression` (`BindingExpression.java:
    /// 626-658`): each repeater parent at level `i` rewrites
    /// `{rep}.currentItem` to
    /// `{rep}[instanceIndices[0]]…[instanceIndices[i-1]]` +
    /// `.mx_internal::getItemAt(repeaterIndices[i])` and
    /// `{rep}.currentIndex` to `repeaterIndices[i]` (literal
    /// replacement, like the Java `replaceAll` over identifier ids).
    fn repeatable_source(source: &str, parents: &[String]) -> String {
        let mut out = source.to_string();
        for (i, rep) in parents.iter().enumerate() {
            let mut buffer = String::new();
            for j in 0..i {
                let _ = write!(buffer, "[instanceIndices[{j}]]");
            }
            let _ = write!(buffer, ".mx_internal::getItemAt(repeaterIndices[{i}])");
            out = out.replace(&format!("{rep}.currentItem"), &format!("{rep}{buffer}"));
            out = out.replace(
                &format!("{rep}.currentIndex"),
                &format!("repeaterIndices[{i}]"),
            );
        }
        out
    }

    /// Destination path root with repeater indices
    /// (`getDestinationPathRoot(true)`,
    /// `BindingExpression.java:411-482`): the indices append after
    /// the destination model's id (the first path segment here),
    /// one per repeater parent in stack order.
    fn dest_with_indices(dest: &str, parents: &[String]) -> String {
        let mut indices = String::new();
        for i in 0..parents.len() {
            let _ = write!(indices, "[instanceIndices[{i}]]");
        }
        match dest.split_once('.') {
            Some((first, rest)) => format!("{first}{indices}.{rest}"),
            None => format!("{dest}{indices}"),
        }
    }

    /// One `RepeatableBinding` entry. Source-function bodies reuse
    /// the destination-type conversions of the plain form
    /// (`generateRepeatableSourceFunction`,
    /// `ImplementationGenerator.java:2292-2330`); the destination
    /// function assigns through the indexed root, or `setStyle`
    /// for style destinations (`:2243-2290`). No blank line
    /// follows the entry (the vm macro shape).
    pub(super) fn emit_repeatable_entry(
        &self,
        e: &mut Emitter,
        idx: usize,
        b: &PendingBinding,
        parents: &[String],
    ) {
        let dest_text = b.dest_text();
        let dest_prop = dest_text
            .rsplit('.')
            .next()
            .unwrap_or(&dest_text)
            .to_string();
        let dest_info = self.binding_dest_info(&dest_text);
        let dest_ty = binding_dest_type(&dest_prop, dest_info.as_ref());
        let source = Self::repeatable_source(&b.source_text(), parents);
        e.push_line(&super::super::render::binding_head(
            "        ",
            "mx.binding.RepeatableBinding",
            idx,
        ));
        e.push_line(&indented("            ", "function(instanceIndices:Array,"));
        let sig2 = format!("repeaterIndices:Array):{dest_ty}");
        e.push_line(&indented("                     ", &sig2));
        e.push_line(&super::super::render::open_brace("            "));
        if dest_ty == "String" {
            e.push_line(&indented(
                "                ",
                format!("var result:* = ({source});"),
            ));
            e.push_line(&super::super::render::indented(
                "                ",
                "return (result == undefined ? null : String(result));",
            ));
        } else if dest_ty == "Array" {
            e.push_line(&indented(
                "                ",
                format!("var result:* = ({source});"),
            ));
            e.push_line(&indented(
                "                ",
                "return ((result == null) || (result is Array) || (result is flash.utils.Proxy) ? result : [result]);",
            ));
        } else {
            e.push_line(&indented("                ", format!("return ({source});")));
        }
        e.push_line(&super::super::render::punct_line("            ", "},"));
        e.push_line(&indented(
            "            ",
            format!("function(_sourceFunctionReturnValue:{dest_ty},"),
        ));
        e.push_line(&indented(
            "                     ",
            "instanceIndices:Array):void",
        ));
        e.push_line(&super::super::render::open_brace("            "));
        if binding_dest_is_style(&dest_prop, dest_info.as_ref())
            && let Some((root, name)) = dest_text.rsplit_once('.')
        {
            let root = Self::dest_with_indices(root, parents);
            e.push_line(&indented(
                "                ",
                format!(
                    "{root}.setStyle({}, _sourceFunctionReturnValue);",
                    quoted(name)
                ),
            ));
        } else {
            let dest = Self::dest_with_indices(&dest_text, parents);
            e.push_line(&indented(
                "                ",
                format!("{dest} = _sourceFunctionReturnValue;"),
            ));
        }
        e.push_line(&super::super::render::punct_line("            ", "},"));
        let close = format!("{});", quoted(&dest_text));
        e.push_line(&indented("            ", &close));
    }
}
