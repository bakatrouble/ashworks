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
    ) -> Result<Vec<super::super::Frag>, GenError> {
        let (child_descs, default_prop) =
            self.build_descriptor_children(class, attributes, children, "", member, line)?;
        debug_assert!(default_prop.is_none());
        let mut lines = vec!["var cd:Array = temp.childDescriptors = [".to_string()];
        for (i, desc) in child_descs.iter().enumerate() {
            if i > 0 {
                lines.push("\t,".to_string());
            }
            for line in desc {
                // Stored-form adjustment (see fn doc): swap the
                // fragment's first four spaces for one tab.
                let stripped = line.strip_prefix("    ").unwrap_or(line);
                lines.push(format!("\t{stripped}"));
            }
        }
        lines.push("];".to_string());
        lines.push("for (var i:int = 0; i < cd.length; i++) cd[i].document = this;".to_string());
        Ok(lines)
    }
}
