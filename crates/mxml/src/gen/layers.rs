//! `fx:DesignLayer` handling: child flattening and layer models.
//!
//! The reference splices a `DesignLayer` node's children into its
//! parent in place of the layer node (`SyntaxAnalyzer.traverse`,
//! SyntaxAnalyzer.java:490-520), so layered components join the
//! nearest non-layer ancestor's default content. Each spliced child
//! keeps a link to its layer chain (the scanner assigns
//! `layerParent` only to immediate `DesignLayer` children,
//! MxmlScanner.java:478-497); the builder resolves that chain to the
//! nearest *persisted* layer — one with attributes that is not both
//! id-less and at the default alpha/visible, unless it carries
//! state-specific attributes (`ComponentBuilder.processLayerParent`,
//! ComponentBuilder.java:209-252) — and creates its model on first
//! use, outermost ancestor first (ibid.:239-250). Layered values
//! then get their `designLayer` assignment (regular values) or
//! register with `addLayer` (nested layers) in the factory body
//! (`ValueInitializer.java:519-530,869-920`). Layers with an `id`
//! but no (flattened) children are orphans, materialized after the
//! root build (`DocumentBuilder.postProcessDesignLayers`,
//! DocumentBuilder.java:571-585).

use std::collections::BTreeMap;

use crate::dom::{Attribute, Node};

use super::exprs::attr_value;
use super::manifest::analyze_scoped_name;
use super::{Codegen, GenError, SupportDef, SupportEntry};

/// One `DesignLayer` ancestor in a flattened child's chain
/// (outermost first), cloned out of the DOM node.
#[derive(Debug, Clone)]
pub(crate) struct LayerInfo {
    /// Identity of the source node (pointer within one `generate`
    /// call), deduping layer models across walks.
    key: usize,
    id: Option<String>,
    alpha: Option<String>,
    visible: Option<String>,
    attr_count: usize,
    /// Any scoped (`name.state`) attribute
    /// (`ComponentBuilder.hasStateSpecificAttributes`, ibid.:258-269).
    stateful: bool,
    attributes: Vec<Attribute>,
    /// 1-based MXML line of the `<fx:DesignLayer>` element's `<`
    /// (its factory's element line).
    line: u32,
}

impl LayerInfo {
    fn from_node(node: &Node, attributes: &[Attribute]) -> Self {
        let line = match node {
            Node::DesignLayer { line, .. } => *line,
            _ => 0,
        };
        LayerInfo {
            line,
            key: std::ptr::from_ref(node).addr(),
            id: attr_value(attributes, "id"),
            alpha: attr_value(attributes, "alpha"),
            visible: attr_value(attributes, "visible"),
            attr_count: attributes.len(),
            stateful: attributes
                .iter()
                .any(|a| analyze_scoped_name(&a.name).is_some()),
            attributes: attributes.to_vec(),
        }
    }

    /// Whether the builder persists this layer
    /// (`ComponentBuilder.java:216-237`): attribute-bearing, and not
    /// (id-less with default opacity and visibility) unless it
    /// carries state-specific attributes.
    fn persisted(&self) -> bool {
        if self.attr_count == 0 {
            return false;
        }
        let opaque = matches!(self.alpha.as_deref(), None | Some("1.0" | "1"));
        let visible = matches!(self.visible.as_deref(), None | Some("true"));
        !(self.id.is_none() && opaque && visible) || self.stateful
    }
}

/// One child after `DesignLayer` splicing, with its layer chain
/// (empty outside any layer; reset at every non-layer node, matching
/// the scanner's immediate-parent rule).
#[derive(Debug, Clone)]
pub(crate) struct FlatChild<'a> {
    pub(crate) node: &'a Node,
    pub(crate) chain: Vec<LayerInfo>,
}

/// Splice `DesignLayer` children into the parent list
/// (`SyntaxAnalyzer.traverse`, SyntaxAnalyzer.java:497-518).
pub(crate) fn flatten(children: &[Node]) -> Vec<FlatChild<'_>> {
    let mut out = Vec::new();
    flatten_into(children, &[], &mut out);
    out
}

fn flatten_into<'a>(children: &'a [Node], chain: &[LayerInfo], out: &mut Vec<FlatChild<'a>>) {
    for child in children {
        match child {
            Node::DesignLayer {
                attributes,
                children,
                ..
            } => {
                let mut next = chain.to_vec();
                next.push(LayerInfo::from_node(child, attributes));
                flatten_into(children, &next, out);
            }
            _ => out.push(FlatChild {
                node: child,
                chain: chain.to_vec(),
            }),
        }
    }
}

/// Leaf count after splicing (orphan test, SyntaxAnalyzer.java:513).
fn flattened_leaf_count(children: &[Node]) -> usize {
    children
        .iter()
        .map(|c| match c {
            Node::DesignLayer { children, .. } => flattened_leaf_count(children),
            _ => 1,
        })
        .sum()
}

/// One created layer model (`flex2.compiler.mxml.rep.DesignLayer`).
#[derive(Debug, Clone)]
struct LayerModel {
    member: String,
}

/// Layer creation state: models by node key, creator definitions
/// and constructor initializer lines in registration order.
#[derive(Debug, Default)]
pub(crate) struct LayerState {
    models: BTreeMap<usize, LayerModel>,
    pub(crate) defs: Vec<SupportEntry>,
    pub(crate) init_lines: Vec<(super::Frag, u32)>,
}

impl Codegen<'_> {
    /// Resolve a flattened child's chain to its persisted layer
    /// (`processLayerParent`, ComponentBuilder.java:209-252),
    /// creating layer models outermost-first on demand, and return
    /// the persisted layer's member name.
    pub(crate) fn ensure_layers(
        &mut self,
        chain: &[LayerInfo],
    ) -> Result<Option<String>, GenError> {
        let Some(target) = chain.iter().rposition(LayerInfo::persisted) else {
            return Ok(None);
        };
        let mut parent: Option<String> = None;
        for (index, layer) in chain[..=target].iter().enumerate() {
            if !layer.persisted() {
                continue;
            }
            parent = Some(self.ensure_layer(layer, &chain[..index])?);
        }
        Ok(parent)
    }

    /// Create (or fetch) one layer model: member declaration,
    /// `_Class_DesignLayerN_i()` creator, and the eager constructor
    /// call (`generateDesignLayerInitializers`,
    /// ImplementationGenerator.java:2176-2188). The creator body is
    /// an ordinary `fn_body` for `mx.core.DesignLayer` with no
    /// children (layered children join the grandparent's content,
    /// never the layer's own).
    fn ensure_layer(
        &mut self,
        layer: &LayerInfo,
        prefix: &[LayerInfo],
    ) -> Result<String, GenError> {
        if let Some(model) = self.layers.models.get(&layer.key) {
            return Ok(model.member.clone());
        }
        let n = self.next_num("DesignLayer");
        let class_name = self.opts.class_name.clone();
        let fname = format!("_{class_name}_DesignLayer{n}_i");
        let member = layer
            .id
            .clone()
            .unwrap_or_else(|| format!("_{class_name}_DesignLayer{n}"));
        self.import("mx.core.DesignLayer");
        // Layer factory and ctor call lines carry the DesignLayer
        // element's line (DOM line, like every other factory).
        self.declare(
            &member,
            "mx.core.DesignLayer",
            layer.id.is_none(),
            false,
            layer.line,
        )?;
        self.record_factory(&member, &fname);
        let (body, named_spans, methods) = self.factory_function_lines(
            "mx.core.DesignLayer",
            "DesignLayer",
            n,
            layer.line,
            "",
            &layer.attributes,
            &[],
            Some(&member),
            prefix,
        )?;
        let body_lines = SupportDef::lines_for(layer.line, body.len(), &named_spans);
        self.layers.defs.push(SupportEntry::Def(SupportDef {
            name: fname.clone(),
            ret: "mx.core.DesignLayer".to_string(),
            body,
            line: layer.line,
            body_lines,
        }));
        for method in methods {
            self.layers.defs.push(SupportEntry::Method(method));
        }
        self.layers
            .init_lines
            .push((format!("{fname}();"), layer.line));
        self.layers.models.insert(
            layer.key,
            LayerModel {
                member: member.clone(),
            },
        );
        Ok(member)
    }

    /// `postProcessDesignLayers` (DocumentBuilder.java:571-585):
    /// materialize orphan layers — `id`-bearing layers whose
    /// flattened child list is empty (SyntaxAnalyzer.java:513-517) —
    /// that no layered child already created.
    pub(crate) fn process_orphan_layers(&mut self, root: &Node) -> Result<(), GenError> {
        let mut orphans: Vec<Vec<LayerInfo>> = Vec::new();
        collect_orphans(root, &[], &mut orphans);
        for chain in &orphans {
            self.ensure_layers(chain)?;
        }
        Ok(())
    }
}

/// Document-order orphan scan (post-order through nested layers:
/// `traverse` analyzes a layer's subtree before recording it).
fn collect_orphans(node: &Node, chain: &[LayerInfo], out: &mut Vec<Vec<LayerInfo>>) {
    match node {
        Node::DesignLayer {
            attributes,
            children,
            ..
        } => {
            let info = LayerInfo::from_node(node, attributes);
            let mut next = chain.to_vec();
            next.push(info.clone());
            for child in children {
                collect_orphans(child, &next, out);
            }
            if info.id.is_some() && flattened_leaf_count(children) == 0 {
                out.push(next);
            }
        }
        Node::Application { children, .. }
        | Node::Component { children, .. }
        | Node::Anonymous { children, .. }
        | Node::Declarations { children, .. }
        | Node::State { children, .. }
        | Node::Array { children, .. }
        | Node::Request { children, .. }
        | Node::Model { children, .. }
        | Node::Xml { children, .. }
        | Node::XmlList { children, .. }
        | Node::Vector { children, .. }
        | Node::Library { children, .. }
        | Node::Definition { children, .. }
        | Node::Private { children, .. }
        | Node::InlineComponent { children, .. }
        | Node::RemoteObject { children, .. }
        | Node::WebService { children, .. }
        | Node::Operation { children, .. }
        | Node::Method { children, .. }
        | Node::Arguments { children, .. }
        | Node::HttpService { children, .. } => {
            for child in children {
                collect_orphans(child, &[], out);
            }
        }
        _ => {}
    }
}
