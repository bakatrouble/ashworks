//! Halo-container values on the Spark factory path: a container
//! `MovieClip` with visual children takes a
//! `temp.mx_internal::_documentDescriptor` assignment instead of
//! procedural child creation (`ValueInitializer.java:533-561`:
//! `isIUIComponent && !isRepeater && isContainer && hasChildren`).
//! The top level of that descriptor carries no ordinary properties
//! (`includePropNames` empty, `propsOnly` —
//! `DescriptorGenerator.java:49-54,82-115`); child descriptors are
//! full (`:172-196`). Visual children are exactly the children the
//! builder classified via `processVisualChild`
//! (`ComponentBuilder.java:588-624`): container parent, `IUIComponent`
//! child, and (version < 4 or no default property). Shapes outside
//! that classification keep the procedural path.

use crate::dom::Node;

use super::super::manifest::child_component_class;
use super::super::{Codegen, GenError};

impl Codegen<'_> {
    /// Whether `class` is a RadioButtonGroup for the container
    /// special case (`ComponentBuilder.java:613-614`): assignable
    /// to `mx.controls.RadioButtonGroup` or
    /// `spark.components.RadioButtonGroup`.
    pub(crate) fn is_radio_button_group_class(&self, class: &str) -> bool {
        let info = self.component_info_for(class);
        super::super::names::is_assignable_to(class, info.as_ref(), "mx.controls.RadioButtonGroup")
            || super::super::names::is_assignable_to(
                class,
                info.as_ref(),
                "spark.components.RadioButtonGroup",
            )
    }

    /// Whether this factory value takes the descriptor assignment
    /// (see module docs). `defaults` are the non-named flattened
    /// children. All checks are side-effect free: the descriptor
    /// build below collects bindings/declarations exactly once, in
    /// place of `emit_default_content`.
    pub(super) fn halo_container_descriptor_eligible(
        &self,
        class: &str,
        info: Option<&super::super::model::ComponentInfo>,
        defaults: &[super::super::FlatChild<'_>],
    ) -> bool {
        // The descriptor child walk classifies halo containers by
        // the `mx.containers.` prefix (`build_descriptor_children`);
        // keep the same gate so both paths agree on the tree shape.
        if !(class.starts_with("mx.containers.") || class == "mx.core.Application") {
            return false;
        }
        let Some(info) = info else { return false };
        if !super::super::names::is_assignable_to(class, Some(info), "mx.core.IContainer")
            || super::super::names::is_assignable_to(class, Some(info), "mx.core.Repeater")
        {
            return false;
        }
        if info.default_property.is_some() && !self.is_2006 {
            return false;
        }
        if defaults.is_empty() {
            return false;
        }
        let mut has_descriptor_child = false;
        for fc in defaults {
            match fc.node {
                Node::Binding { .. } => {}
                Node::Component {
                    tag,
                    attributes,
                    children,
                } => {
                    if super::super::manifest::is_component_ns(tag)
                        && tag.local.starts_with(|c: char| c.is_ascii_lowercase())
                    {
                        return false;
                    }
                    if self.is_state_filtered(tag, attributes, children) {
                        return false;
                    }
                    let Some(child_class) =
                        child_component_class(tag, self.opts.package_classes.as_ref())
                    else {
                        return false;
                    };
                    if !self.is_radio_button_group_class(&child_class) {
                        has_descriptor_child = true;
                    }
                }
                _ => return false,
            }
        }
        has_descriptor_child
    }

    /// Descriptor assignment lines for one container value (stored
    /// form: assembly prefixes one tab per support-def line, so the
    /// descriptor indents start from one tab). Returns them in
    /// `ValueInitializer` order: assignment head, descriptor tree
    /// (`type`/`id`/`childDescriptors` only at this level), and the
    /// `.document = this` line. Inserted by `emit_id_wiring` after
    /// the id/document lines, before member assignment.
    pub(super) fn halo_container_descriptor_lines(
        &mut self,
        class: &str,
        attributes: &[crate::dom::Attribute],
        children: &[Node],
        member: Option<&str>,
        line: u32,
    ) -> Result<Vec<genco_lang_as3::Tokens>, GenError> {
        let (child_descs, default_items) =
            self.build_descriptor_children(class, attributes, children, "\t  ", member, line)?;
        // The eligibility gate guarantees the halo-container branch
        // (no default items); stay procedural-shaped if that ever
        // changes instead of dropping items.
        debug_assert!(default_items.is_none() && !child_descs.is_empty());
        let mut lines = vec![
            super::super::genco_render::raw("temp.mx_internal::_documentDescriptor = "),
            super::super::genco_render::raw("\tnew mx.core.UIComponentDescriptor({"),
            super::super::genco_render::indented("\t  ", genco::quote!(type: $class)),
        ];
        if let Some(id) = member {
            lines.push(super::super::genco_render::raw("\t  ,"));
            lines.push(super::super::genco_render::indented(
                "\t  ",
                genco::quote!(id: $(super::super::genco_render::quoted(id))),
            ));
        }
        lines.push(super::super::genco_render::raw("\t  ,"));
        lines.push(super::super::genco_render::raw(
            "\t  propertiesFactory: function():Object { return {",
        ));
        lines.push(super::super::genco_render::raw("\t    childDescriptors: ["));
        for (i, desc) in child_descs.iter().enumerate() {
            if i > 0 {
                lines.push(super::super::genco_render::raw("\t    ,"));
            }
            lines.extend(desc.iter().cloned());
        }
        lines.push(super::super::genco_render::raw("\t    ]"));
        lines.push(super::super::genco_render::raw("\t  }}"));
        lines.push(super::super::genco_render::raw("\t})"));
        lines.push(super::super::genco_render::raw(";"));
        lines.push(super::super::genco_render::raw(
            "temp.mx_internal::_documentDescriptor.document = this;",
        ));
        Ok(lines)
    }
}
