//! Component-tag collection for `collect_component_model`
//! (`mxml_model.rs`): split out for the layout line cap.

use flex_mxml::dom::Node;
use flex_mxml::r#gen::state_tag;

use super::super::mxml_model::children_of;

/// Every component element tag in the document (root included), with a
/// flag for the document root. Lowercase elements are initializers, not
/// components. `State` nodes contribute their own tag plus their
/// children (`ComponentBuilder.analyze(StateNode)`, ComponentBuilder.java:153-164).
/// `DesignLayer` nodes contribute their children in place of the layer
/// (`SyntaxAnalyzer.traverse` replaces a `DesignLayerNode` with its
/// children, SyntaxAnalyzer.java:490-518), so a layered component
/// collects a view — and resolves — exactly like a direct child.
pub(crate) fn component_tags(doc: &flex_mxml::dom::Document) -> Vec<(flex_mxml::dom::Tag, bool)> {
    fn walk(node: &Node, root: bool, out: &mut Vec<(flex_mxml::dom::Tag, bool)>) {
        match node {
            Node::State { line, .. } => out.push((state_tag(*line), false)),
            Node::Application { tag, .. } | Node::Component { tag, .. }
                if !tag.local.starts_with(|c: char| c.is_ascii_lowercase())
                    || matches!(
                        tag.local.as_str(),
                        "operation" | "method" | "arguments" | "request"
                    ) =>
            {
                out.push((tag.clone(), root));
            }
            // `<fx:Object>` anonymous-object literals
            // (`parseAnonymousObject`): never component-resolution
            // errors; their children still walk (below).
            _ => {}
        }
        if matches!(
            node,
            Node::Application { .. } | Node::Component { .. } | Node::Anonymous { .. }
        ) || matches!(
            node,
            Node::Declarations { .. }
                    | Node::DesignLayer { .. }
                    | Node::State { .. }
                    // Generic elements downgraded inside a service lex
                    // state are ordinary components to the builder
                    // (`<mx:method>` in a WebService resolves and fails
                    // like any other component tag).
                    | Node::WebService { .. }
                    | Node::RemoteObject { .. }
                    | Node::HttpService { .. }
                    | Node::Operation { .. }
                    | Node::Method { .. }
        ) {
            for child in children_of(node) {
                walk(child, false, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(&doc.root, true, &mut out);
    out
}
