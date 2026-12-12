//! `ComponentBuilder.SparkPrimitiveInHalo` (split from `mxml_model`
//! for the line cap): spark graphic elements nested under halo
//! containers with no default property are rejected.

use std::collections::HashMap;

use flex_mxml::dom::Node;
use flex_mxml::gen::ComponentInfo;

use super::mxml_model::{children_of, class_info};
use crate::resolve::{AbcCache, AbcMemberTables};

/// `ComponentBuilder.SparkPrimitiveInHalo`: a spark graphic element
/// (`spark.core.IGraphicElement`) nested under a component with no
/// default property (halo containers such as `mx:Canvas`) is rejected —
/// it is not a visual child (not `mx.core.IUIComponent`) and cannot
/// ride a default property (none exists). Halo navigators report their
/// own error instead, so they are skipped here.
pub(crate) fn halo_primitive_errors(
    doc: &flex_mxml::dom::Document,
    tables: &AbcMemberTables,
    cache: &AbcCache,
    check: Option<&flex_mxml::gen::PackageClassCheck>,
    views: &HashMap<String, ComponentInfo>,
) -> Vec<flex_mxml::gen::ValidationError> {
    let info_of = |tag: &flex_mxml::dom::Tag| class_info(tag, tables, cache, check, views);
    let mut errors = Vec::new();
    walk_halo(&doc.root, &info_of, &mut errors);
    errors
}

fn walk_halo(
    node: &Node,
    info_of: &dyn Fn(&flex_mxml::dom::Tag) -> Option<(String, ComponentInfo)>,
    out: &mut Vec<flex_mxml::gen::ValidationError>,
) {
    if let Node::Application { tag, children, .. } | Node::Component { tag, children, .. } = node {
        if !tag.local.starts_with(|c: char| c.is_ascii_lowercase()) {
            if let Some((parent_class, parent_info)) = info_of(tag) {
                let navigator = parent_class.rsplit('.').next().is_some_and(|local| {
                    matches!(local, "Accordion" | "TabNavigator" | "ViewStack")
                });
                if parent_info.default_property.is_none() && !navigator {
                    for child in children {
                        let child_tag = match child {
                            Node::Application { tag, .. }
                            | Node::Component { tag, .. }
                            | Node::Anonymous { tag, .. }
                                if !tag.local.starts_with(|c: char| c.is_ascii_lowercase()) =>
                            {
                                tag
                            }
                            _ => continue,
                        };
                        if let Some((_, child_info)) = info_of(child_tag) {
                            if child_info.ancestors.contains("spark.core.IGraphicElement")
                                && !child_info.ancestors.contains("mx.core.IUIComponent")
                            {
                                out.push(flex_mxml::gen::ValidationError {
                                    line: child_tag.line,
                                    message: format!(
                                        "'{}' is a graphic primitive that should be wrapped in a Group in order to be added to '{}'.",
                                        child_tag.local, tag.local
                                    ),
                                });
                            }
                        }
                    }
                }
            }
        }
    }
    for child in children_of(node) {
        walk_halo(child, info_of, out);
    }
}
