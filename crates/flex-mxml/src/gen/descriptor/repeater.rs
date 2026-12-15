//! Descriptor parenting for repeater children.

use super::super::Codegen;

impl Codegen<'_> {
    /// Whether this descriptor node's visual children ride as
    /// `childDescriptors`: halo containers (`mx.containers.*` /
    /// `mx.core.Application`, the pre-existing gate) and repeaters
    /// (`ValueInitializer` repeater branch: children become
    /// descriptors, `rep/init/ValueInitializer.java:570-585`;
    /// `DescriptorGenerator` visual children,
    /// `gen/DescriptorGenerator.java:172-196`).
    pub(super) fn is_descriptor_container(&self, class: &str) -> bool {
        class.starts_with("mx.containers.")
            || class == "mx.core.Application"
            || self.is_repeater(class)
    }
}
