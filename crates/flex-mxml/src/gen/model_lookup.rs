//! Component-model lookups on [`Codegen`], split from `scope.rs` for the
//! repo's 400-line cap. Java: `BindingExpression.getDestinationTypeName`
//! resolves a binding's property from `destination.getType()`; the port
//! resolves the destination object from its id'd member or the root class.

use super::Codegen;
use super::model::ComponentInfo;

impl Codegen<'_> {
    /// Resolved component view for a class, when the driver supplied a
    /// model (SWC-derived). `None` keeps the no-model default tables.
    pub(crate) fn component_info_for(&self, qname: &str) -> Option<ComponentInfo> {
        self.opts.component_model.as_ref()?.component_info(qname)
    }

    /// Destination object's view for a binding target (`msg.text`,
    /// `this.x`). Java resolves the property from `destination.getType()`
    /// (`BindingExpression.getDestinationTypeName`); the prefix is an
    /// id'd member or the document root.
    pub(crate) fn binding_dest_info(&self, dest: &str) -> Option<ComponentInfo> {
        let (prefix, _) = dest.rsplit_once('.')?;
        let qname = if prefix.is_empty() || prefix == "this" {
            self.root_class.clone()
        } else {
            self.members.get(prefix)?.ty.clone()
        };
        self.component_info_for(&qname)
    }
}
