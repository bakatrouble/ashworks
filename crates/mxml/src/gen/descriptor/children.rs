//! Descriptor children walk (split from `mod.rs` for the 400-line
//! cap): default content / visual children of one descriptor node,
//! including state-filtered child registration.

use genco::quote;

use crate::dom::{Attribute, Node};

use super::super::exprs::attr_value;
use super::super::manifest::{child_component_class, is_component_ns, is_state_filter};
use super::super::model::{ValidationError, unknown_attribute_message};
use super::super::{Codegen, GenError};

impl Codegen<'_> {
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
    #[expect(
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        clippy::type_complexity,
        reason = "one branch per child shape (filtered, descriptor, default property, Binding), mirroring the reference content walk"
    )]
    pub(crate) fn build_descriptor_children(
        &mut self,
        class: &str,
        attributes: &[Attribute],
        children: &[Node],
        indent: &str,
        destination: Option<&str>,
        line: u32,
    ) -> Result<
        (
            Vec<Vec<genco_lang_as3::Tokens>>,
            Option<(String, genco_lang_as3::Tokens)>,
        ),
        GenError,
    > {
        let halo_container = self.is_descriptor_container(class);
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
        // DesignLayer children splice into this list with their
        // layer chain (`SyntaxAnalyzer.traverse`,
        // SyntaxAnalyzer.java:497-518).
        let flat = super::super::flatten(children);
        let promoted = super::promoted::promoted_siblings(self, &flat, halo_container);
        let mut child_descs: Vec<Vec<genco_lang_as3::Tokens>> = Vec::new();
        let mut default_items: Vec<genco_lang_as3::Tokens> = Vec::new();
        // Character-data runs, resolved after the walk (`text_runs`).
        let mut texts: Vec<String> = Vec::new();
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
                            id: self.id_value(attributes).unwrap_or_default(),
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
                        let mut desc = vec![super::super::genco_render::indented(
                            &sub,
                            super::super::genco_render::raw("new mx.core.UIComponentDescriptor({"),
                        )];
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
                        desc.push(super::super::genco_render::indented(
                            &sub,
                            super::super::genco_render::raw("})"),
                        ));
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
                            super::text_runs::collect_declared_ids(self, child, &mut declared_ids);
                        }
                        let call = self.descriptor_prop_value(child, class, &fc.chain)?;
                        if let Some(sid) = super::super::content_sibling_id(
                            self,
                            attributes,
                            &super::super::genco_render::render_line(&call),
                        ) {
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
                Node::Binding { attributes, line } => {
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
                            line: *line,
                        });
                    }
                }
                Node::Text(t) if !t.trim().is_empty() => texts.push(t.trim().to_string()),
                _ => {}
            }
        }
        // Text runs take the default property when no element
        // content claimed it (`ChildNodeHandler.java:124-135`).
        let text_scalar = super::text_runs::resolve_text_runs(
            class,
            info.as_ref(),
            attributes,
            line,
            flat.len(),
            &texts,
            !default_items.is_empty() || !child_descs.is_empty(),
            &mut default_items,
            &mut self.validation_errors,
        );
        let default_prop = if default_items.is_empty() {
            None
        } else if let Some((fname, mark)) = array_def {
            let joined_items = super::super::genco_render::array_tokens(&default_items);
            self.support.insert(
                mark,
                super::super::SupportEntry::Def(super::super::SupportDef {
                    name: fname.clone(),
                    ret: "Array".to_string(),
                    body: super::super::genco_render::frag_lines(&[
                        quote!(var temp : Array = $joined_items;),
                        super::super::genco_render::raw("return temp;"),
                    ]),
                    line,
                    body_lines: Vec::new(),
                }),
            );
            let extra = if transient {
                // `ValueInitializer.java:211-212,254-258`: a transient
                // factory also takes the `_r` reset-name argument; the
                // destructor (`:671-698`) nulls every declared id in
                // the subtree right after the creator definition.
                let rname = format!("{}_r", fname.strip_suffix("_c").unwrap_or(&fname));
                let body: Vec<genco_lang_as3::Tokens> =
                    declared_ids.iter().map(|id| quote!($id = null;)).collect();
                self.support.insert(
                    mark + 1,
                    super::super::SupportEntry::Def(super::super::SupportDef {
                        name: rname.clone(),
                        ret: "void".to_string(),
                        body: super::super::genco_render::frag_lines(&body),
                        line,
                        body_lines: Vec::new(),
                    }),
                );
                format!(", {rname}")
            } else {
                String::new()
            };
            let prop = property_name.as_deref().unwrap_or("mxmlContent");
            let call = format!("{fname}{extra}");
            Some((
                prop.to_string(),
                quote!(new mx.core.DeferredInstanceFromFunction($call)),
            ))
        } else {
            let prop = property_name.as_deref().unwrap_or("mxmlContent");
            let joined = super::super::genco_render::array_tokens(&default_items);
            Some((prop.to_string(), joined))
        }
        .or(text_scalar);
        Ok((child_descs, default_prop))
    }
}
