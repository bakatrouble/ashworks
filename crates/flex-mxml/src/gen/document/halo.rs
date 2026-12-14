//! Halo-root helpers + root-service rejection (split from `document`).

use crate::dom::{Attribute, Node};

use super::super::{Codegen, GenError};

impl Codegen<'_> {
    /// Root property lines collected here so declarations (sorted by id)
    /// and content land in the constructor's `// properties` section in
    /// reference order: named props, content line, declaration calls.
    pub(super) fn root_props_push(&mut self, line: String) {
        self.body.push(line);
    }

    /// Reject MXML 2009+ service nodes (`HTTPService`, `RemoteObject`,
    /// `WebService`) as direct document-root children: the reference
    /// (`DocumentBuilder`) requires them inside `<Declarations>` since
    /// they do not implement `mx.core.IUIComponent`. Services nested in
    /// `<Declarations>` are declarations, not root content.
    pub(super) fn reject_root_services(children: &[Node], is_2006: bool) -> Result<(), GenError> {
        if is_2006 {
            return Ok(());
        }
        for child in children {
            let (declaration, line) = match child {
                Node::HttpService { line, .. } => ("HTTPService", *line),
                Node::RemoteObject { line, .. } => ("RemoteObject", *line),
                Node::WebService { line, .. } => ("WebService", *line),
                _ => continue,
            };
            return Err(GenError::NestedDeclaration {
                declaration: declaration.to_string(),
                line,
            });
        }
        Ok(())
    }

    /// Halo root: scalar properties to the constructor, visual children
    /// to the descriptor, declarations to supporting functions.
    pub(super) fn emit_halo_root(
        &mut self,
        attributes: &[Attribute],
        children: &[Node],
        root_line: u32,
    ) -> Result<(), GenError> {
        for attr in attributes {
            self.root_attr("this", attr);
        }
        // Declarations become supporting functions (sorted by id).
        for child in children {
            if let Node::Declarations { children } = child {
                for decl in children {
                    self.build_declaration(decl)?;
                }
            }
        }
        let class = self.root_class.clone();
        let attrs = attributes.to_vec();
        let owned: Vec<Node> = children.to_vec();
        self.descriptor_lines = self.descriptor_declaration(&class, &attrs, &owned, root_line)?;
        Ok(())
    }
}
