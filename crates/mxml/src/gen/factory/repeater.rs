//! Procedural repeater values on the factory path
//! (`ValueInitializer.generateBody` repeater branch,
//! `flex2/compiler/mxml/rep/init/ValueInitializer.java:960-1010`):
//! visual children become `childDescriptors` descriptors assigned
//! through a `cd` local instead of procedural child creation.

use crate::dom::{Attribute, Node};

use super::super::{Codegen, GenError};

impl Codegen<'_> {
    /// `var cd:Array = temp.childDescriptors = [ …descriptors… ];`
    /// plus the document loop (`ValueInitializer.java:1001-1009`,
    /// `:1319-1365`), stored-form lines for the id-wiring slot
    /// (assembly prefixes one tab per support-def line, so the
    /// descriptor fragments carry the second tab themselves: the
    /// descriptor walk runs at the empty indent and each fragment
    /// line swaps its first four spaces for that tab, matching the
    /// fragment indent `\t\t` of the reference list path,
    /// `ValueInitializer.java:573-585`).
    pub(super) fn repeater_child_descriptor_lines(
        &mut self,
        class: &str,
        attributes: &[Attribute],
        children: &[Node],
        member: Option<&str>,
        line: u32,
    ) -> Result<Vec<genco_lang_as3::Tokens>, GenError> {
        let (child_descs, default_prop) =
            self.build_descriptor_children(class, attributes, children, "", member, line)?;
        debug_assert!(default_prop.is_none());
        let mut lines = vec![super::super::genco_render::raw(
            "var cd:Array = temp.childDescriptors = [",
        )];
        for (i, desc) in child_descs.iter().enumerate() {
            if i > 0 {
                lines.push(super::super::genco_render::raw("\t,"));
            }
            for line in desc {
                // Stored-form adjustment (see fn doc): swap the
                // fragment's first four spaces for one tab.
                let rendered = super::super::genco_render::render_line(line);
                let stripped = rendered.strip_prefix("    ").unwrap_or(&rendered);
                lines.push(super::super::genco_render::raw(&format!("\t{stripped}")));
            }
        }
        lines.push(super::super::genco_render::raw("];"));
        lines.push(super::super::genco_render::raw(
            "for (var i:int = 0; i < cd.length; i++) cd[i].document = this;",
        ));
        Ok(lines)
    }
}
