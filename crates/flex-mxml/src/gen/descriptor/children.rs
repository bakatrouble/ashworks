//! Descriptor children walk (split from `mod.rs` for the 400-line
//! cap): default content / visual children of one descriptor node,
//! including state-filtered child registration.

use crate::dom::Node;

use super::super::exprs::attr_value;
use super::super::manifest::{child_component_class, is_component_ns, is_state_filter};
use super::super::model::{ValidationError, unknown_attribute_message};
use super::super::{Codegen, GenError};

impl Codegen<'_> {
    /// Default-content text runs against the default property
    /// (`processPropertyNodes` on the CDATA/text children,
    /// AbstractBuilder.java:917-970): each non-whitespace run is an
    /// initializer. Two or more runs are multiple initializers for
    /// the (non-serializable) default type; one run against a
    /// concrete `Array[element]` default logs the `parseArray` pair.
    /// Descriptor children never reach the factory `validate_element`
    /// walk, so the check lives here (model-free fallback:
    /// `mxmlContent`/`text` defaults keep the same wording with the
    /// harvest supplying the element type when present).
    pub(super) fn check_descriptor_text_runs(&mut self, class: &str, children: &[Node], line: u32) {
        let runs: Vec<String> = children
            .iter()
            .filter_map(|child| match child {
                Node::Text(t) if !t.trim().is_empty() => Some(t.trim().to_string()),
                _ => None,
            })
            .collect();
        if runs.is_empty() {
            return;
        }
        let info = self.component_info_for(class);
        let default = info
            .as_ref()
            .and_then(|i| i.default_property.clone())
            .or_else(|| {
                super::super::explicit_states::framework_default_property(class).map(str::to_string)
            });
        // `mxmlContent` is the implicit default of every
        // `GroupBase` descendant (Spark components without an
        // explicit `[DefaultProperty]` fall back to it in
        // `DescriptorGenerator`); the check only fires when the
        // event model proves a default exists, except the
        // framework-known `Label.text` shape below.
        let (name, ty, elem) = match (&default, &info) {
            (Some(d), Some(i)) => {
                let prop = i.properties.get(d);
                (
                    d.clone(),
                    prop.and_then(|p| p.type_name.clone())
                        .unwrap_or_else(|| "String".to_string()),
                    prop.and_then(|p| p.array_element_type.clone()),
                )
            }
            (Some(d), None) => (d.clone(), "String".to_string(), None),
            (None, _) => {
                // No harvested default: the text-bearing framework
                // classes (`spark.components.Label` etc.) carry
                // `text` as their default in the reference type
                // table; stay silent for everything else.
                if !matches!(
                    class,
                    "spark.components.Label"
                        | "spark.components.TextArea"
                        | "spark.components.TextInput"
                        | "mx.controls.Label"
                        | "mx.controls.Text"
                        | "mx.controls.TextArea"
                        | "mx.controls.TextInput"
                ) {
                    return;
                }
                ("text".to_string(), "String".to_string(), None)
            }
        };
        let errs = super::super::text_runs::text_run_errors_for(
            &name,
            &ty,
            elem.as_deref(),
            true,
            &runs,
            line,
        );
        self.validation_errors.extend(errs);
    }

    /// Default content and visual children (Halo containers nest
    /// descriptors; other components take the default property).
    ///
    /// State-filtered children are excluded from the descriptor
    /// (`setDescriptorInit(false)`, StatesModel.java:247;
    /// `DescriptorGenerator.java:182`) but still wired through the
    /// shared states model (`registerStateSpecificNode` /
    /// `constructAddItems`, StatesModel.java:178-268, 838-873): a
    /// MovieClip (halo container) parent carries no `propertyName`
    /// (only array/vector contexts do, ibid.:216-222), while a
    /// default-property parent names its property. Nearest preceding persistent
    /// sibling is force-declared (`buildRelativeSiblingList`, ibid.:702-742).
    #[allow(
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        reason = "one branch per child shape (filtered, descriptor, default property, Binding), mirroring the reference content walk"
    )]
    pub(crate) fn build_descriptor_children(
        &mut self,
        class: &str,
        children: &[Node],
        indent: &str,
        destination: Option<&str>,
    ) -> Result<(Vec<Vec<String>>, Option<String>), GenError> {
        let halo_container = class.starts_with("mx.containers.") || class == "mx.core.Application";
        // Default-property name for non-MovieClip parents (the
        // array-context `parentProperty`, StatesModel.java:216-222).
        let info = self.component_info_for(class);
        let property_name = if halo_container {
            None
        } else {
            Some(
                info.as_ref()
                    .and_then(|i| i.default_property.as_deref())
                    .or_else(|| super::super::explicit_states::framework_default_property(class))
                    .unwrap_or("mxmlContent")
                    .to_string(),
            )
        };
        // Deferred default content (`ValueInitializer.java:203-213`):
        // an `IDeferredInstance`/`ITransientDeferredInstance`-typed
        // default property (the lvalue type is the property type,
        // `StandardDefs.java:844-849`) wraps the synthetic array in
        // `DeferredInstanceFromFunction` instead of assigning the
        // inline array; without a harvested property type the
        // `[DefaultProperty("mxmlContentFactory")]` census decides
        // (`names::uses_content_factory`).
        let prop_ty = property_name.as_deref().and_then(|p| {
            info.as_ref()
                .and_then(|i| i.properties.get(p))
                .and_then(|pr| pr.type_name.as_deref())
        });
        let transient = prop_ty == Some("mx.core.ITransientDeferredInstance");
        let deferred = prop_ty == Some("mx.core.IDeferredInstance")
            || transient
            || (prop_ty.is_none() && super::super::names::uses_content_factory(info.as_ref()));
        // Child indices a filtered sibling's relative placement will
        // name: walk backwards to the first persistent sibling
        // (`buildRelativeSiblingList` stops there).
        let is_candidate = |child: &Node| {
            matches!(child, Node::Component { tag, .. }
                if !(Self::is_named_property(child)
                    || is_component_ns(tag)
                        && tag.local.starts_with(|c: char| c.is_ascii_lowercase())))
        };
        // DesignLayer children splice into this list with their
        // layer chain (`SyntaxAnalyzer.traverse`,
        // SyntaxAnalyzer.java:497-518).
        let flat = super::super::flatten(children);
        let mut promoted: std::collections::HashSet<usize> = std::collections::HashSet::new();
        if halo_container {
            let candidates: Vec<usize> = flat
                .iter()
                .enumerate()
                .filter(|(_, fc)| is_candidate(fc.node))
                .map(|(i, _)| i)
                .collect();
            for (pos, &idx) in candidates.iter().enumerate() {
                let Node::Component {
                    tag,
                    attributes,
                    children: kids,
                } = flat[idx].node
                else {
                    continue;
                };
                if !self.is_state_filtered(tag, attributes, kids) {
                    continue;
                }
                for &prev in candidates[..pos].iter().rev() {
                    let Node::Component {
                        tag: ptag,
                        attributes: pattrs,
                        children: pkids,
                    } = flat[prev].node
                    else {
                        continue;
                    };
                    if !self.is_state_filtered(ptag, pattrs, pkids) {
                        promoted.insert(prev);
                        break;
                    }
                }
            }
        }
        let mut child_descs: Vec<Vec<String>> = Vec::new();
        let mut default_items: Vec<String> = Vec::new();
        let mut array_def: Option<(String, usize)> = None;
        let mut declared_ids: Vec<String> = Vec::new();
        let mut preceding: Vec<super::super::ContentSibling> = Vec::new();
        for (idx, fc) in flat.iter().enumerate() {
            let child = fc.node;
            match child {
                Node::Component { .. } if Self::is_named_property(child) => {}
                Node::Component {
                    tag,
                    attributes,
                    children,
                } => {
                    if is_component_ns(tag)
                        && tag.local.starts_with(|c: char| c.is_ascii_lowercase())
                    {
                        continue;
                    }
                    if self.is_state_filtered(tag, attributes, children) {
                        // `isStyle` when the parent property is a
                        // style (`constructAddItems`,
                        // StatesModel.java:843-848).
                        let parent_is_style = property_name.as_deref().is_some_and(|p| {
                            self.component_info_for(class)
                                .as_ref()
                                .is_some_and(|i| i.styles.contains_key(p))
                        });
                        self.emit_filtered(
                            tag,
                            attributes,
                            children,
                            destination.map(str::to_string),
                            property_name.clone(),
                            &preceding,
                            parent_is_style,
                            &fc.chain,
                        )?;
                        preceding.push(super::super::ContentSibling {
                            id: attr_value(attributes, "id").unwrap_or_default(),
                            state_specific: true,
                            states: self.sibling_states(attributes),
                        });
                        continue;
                    }
                    let child_class =
                        child_component_class(tag, self.opts.package_classes.as_ref()).ok_or_else(
                            || GenError::UnresolvedType {
                                qualified: tag.qualified(),
                            },
                        )?;
                    // MXML 2006 (version < 4): state filters are not
                    // special attributes (`ComponentBuilder.
                    // isSpecialAttribute`, ComponentBuilder.java:
                    // 855-862), so they fail attribute resolution
                    // like any unknown attribute; scoped names are
                    // the 2009-only syntax (`ComponentAttributeHandler.
                    // invoke`, ComponentBuilder.java:408-412), checked
                    // here because descriptor children never reach the
                    // factory `validate_element` walk.
                    if self.is_2006 && self.opts.component_model.is_some() {
                        for attr in attributes {
                            if is_state_filter(&attr.name) {
                                self.validation_errors.push(ValidationError {
                                    line: tag.line,
                                    message: unknown_attribute_message(
                                        &attr.name,
                                        &self.prefix_ns,
                                        &child_class,
                                    ),
                                });
                            } else if attr.name.contains('.') {
                                self.validation_errors.push(ValidationError {
                                    line: tag.line,
                                    message: format!(
                                        "State-specific property syntax '{}' is unsupported for MXML language versions earlier than 2009.",
                                        attr.name
                                    ),
                                });
                            }
                        }
                    }
                    self.import(&child_class);
                    // RadioButtonGroup special case
                    // (`ComponentBuilder.java:588-624`, duplicated for
                    // the document root in
                    // `DocumentBuilder.java:690-698`): a container
                    // parent analyzes an `mx.controls.RadioButtonGroup`
                    // / `spark.components.RadioButtonGroup` child as a
                    // top-level declaration (`topLevelChild=true`), so
                    // it is instantiated by the constructor's
                    // declaration calls and never appears in
                    // `childDescriptors` (it is not a `MovieClip`, hence
                    // never a visual child). Halo navigators
                    // (`StandardDefs.isHaloNavigator`, :807-811) take
                    // the error branch instead and skip this case.
                    let parent_info = self.component_info_for(class);
                    let parent_is_navigator = super::super::names::is_assignable_to(
                        class,
                        parent_info.as_ref(),
                        "mx.containers.ViewStack",
                    ) || super::super::names::is_assignable_to(
                        class,
                        parent_info.as_ref(),
                        "mx.containers.Accordion",
                    );
                    if halo_container
                        && !parent_is_navigator
                        && self.is_radio_button_group_class(&child_class)
                    {
                        self.build_declaration(child, &fc.chain)?;
                        continue;
                    }
                    if halo_container {
                        let sub = format!("{indent}    ");
                        let mut desc = vec![format!("{sub}new mx.core.UIComponentDescriptor({{")];
                        let (entries, sibling_id) = self.descriptor_entries(
                            &child_class,
                            attributes,
                            children,
                            &format!("{sub}  "),
                            false,
                            tag.line,
                            promoted.contains(&idx),
                            &fc.chain,
                        )?;
                        desc.extend(entries);
                        desc.push(format!("{sub}}})"));
                        child_descs.push(desc);
                        preceding.push(super::super::ContentSibling {
                            id: sibling_id.unwrap_or_default(),
                            state_specific: false,
                            states: Vec::new(),
                        });
                    } else {
                        // Pre-order for deferred content: reserve the
                        // `ArrayN` number and the definition slot
                        // before the first item's own definitions
                        // (`ValueInitializer.getDefinitionBody`,
                        // ValueInitializer.java:418-477).
                        if deferred && array_def.is_none() {
                            let n = self.next_num("Array");
                            let class_name = self.opts.class_name.clone();
                            array_def =
                                Some((format!("_{class_name}_Array{n}_c"), self.support.len()));
                            self.import("mx.core.DeferredInstanceFromFunction");
                        }
                        if transient {
                            collect_declared_ids(child, &mut declared_ids);
                        }
                        let call = self.descriptor_prop_value(child, class, &fc.chain)?;
                        if let Some(sid) = super::super::content_sibling_id(attributes, &call) {
                            preceding.push(super::super::ContentSibling {
                                id: sid,
                                state_specific: false,
                                states: Vec::new(),
                            });
                        }
                        default_items.push(call);
                    }
                }
                Node::Reparent {
                    attributes, line, ..
                } => {
                    // Filtered from descriptor content like any array
                    // element (`Array.java:113-122`); queue the
                    // deferred `AddItems` override resolved after the
                    // walk (`processReparents`, StatesModel.java:
                    // 653-681) with this node's destination/property
                    // context.
                    let parent_is_style = property_name.as_deref().is_some_and(|p| {
                        self.component_info_for(class)
                            .as_ref()
                            .is_some_and(|i| i.styles.contains_key(p))
                    });
                    self.queue_reparent(
                        attributes,
                        *line,
                        destination.map(str::to_string),
                        property_name.clone(),
                        &preceding,
                        parent_is_style,
                    );
                    preceding.push(super::super::ContentSibling {
                        id: attr_value(attributes, "target").unwrap_or_default(),
                        state_specific: true,
                        states: self.sibling_states(attributes),
                    });
                }
                Node::Binding { attributes, .. } => {
                    let source = super::super::values::strip_braces(
                        &super::super::exprs::attr_value(attributes, "source").unwrap_or_default(),
                    );
                    let dest = super::super::exprs::attr_value(attributes, "destination")
                        .unwrap_or_default();
                    if !source.is_empty() && !dest.is_empty() {
                        self.has_binding_tags = true;
                        self.bindings.push(super::super::PendingBinding {
                            source,
                            dest,
                            explicit_setter: true,
                            two_way: if super::super::exprs::attr_value(attributes, "twoWay")
                                .as_deref()
                                == Some("true")
                            {
                                super::super::TwoWayDest::FxRootOnly
                            } else {
                                super::super::TwoWayDest::None
                            },
                        });
                    }
                }
                _ => {}
            }
        }
        let default_prop = if default_items.is_empty() {
            None
        } else if let Some((fname, mark)) = array_def {
            self.support.insert(
                mark,
                super::super::SupportEntry::Def(super::super::SupportDef {
                    name: fname.clone(),
                    ret: "Array".to_string(),
                    body: vec![
                        format!("var temp : Array = [{}];", default_items.join(", ")),
                        "return temp;".to_string(),
                    ],
                }),
            );
            let extra = if transient {
                // `ValueInitializer.java:211-212,254-258`: a transient
                // factory also takes the `_r` reset-name argument; the
                // destructor (`:671-698`) nulls every declared id in
                // the subtree right after the creator definition.
                let rname = format!("{}_r", fname.strip_suffix("_c").unwrap_or(&fname));
                let body: Vec<String> = declared_ids
                    .iter()
                    .map(|id| format!("{id} = null;"))
                    .collect();
                self.support.insert(
                    mark + 1,
                    super::super::SupportEntry::Def(super::super::SupportDef {
                        name: rname.clone(),
                        ret: "void".to_string(),
                        body,
                    }),
                );
                format!(", {rname}")
            } else {
                String::new()
            };
            let prop = property_name.as_deref().unwrap_or("mxmlContent");
            Some(format!(
                "{prop}: new mx.core.DeferredInstanceFromFunction({fname}{extra})"
            ))
        } else {
            let prop = property_name.as_deref().unwrap_or("mxmlContent");
            Some(format!("{prop}: [{}]", default_items.join(", ")))
        };
        Ok((child_descs, default_prop))
    }
}

/// Declared ids in a default-content subtree, document order, deduped
/// (`ValueInitializer.collectDeclarations`, ValueInitializer.java:
/// 652-669).
fn collect_declared_ids(node: &Node, out: &mut Vec<String>) {
    let attrs = match node {
        Node::Component { attributes, .. }
        | Node::Application { attributes, .. }
        | Node::Anonymous { attributes, .. } => Some(attributes),
        _ => None,
    };
    if let Some(attrs) = attrs
        && let Some(id) = attr_value(attrs, "id")
        && !out.contains(&id)
    {
        out.push(id);
    }
    for child in super::super::builder_dispatch::children_of(node) {
        collect_declared_ids(child, out);
    }
}
