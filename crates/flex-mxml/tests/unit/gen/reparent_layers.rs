//! `fx:Reparent` deferred AddItems and `fx:DesignLayer` flattening
//! (`StatesModel.processReparents`, `SyntaxAnalyzer.traverse`).
//!
//! Rules: `Array.getElementInitializerIterator`
//! (Array.java:113-122), `processReparentNode` /
//! `buildRelativeSiblingList` (StatesModel.java:275-342,702-742),
//! empty-array assignment for filtered-only content
//! (`OkCoerceToArray`, AbstractBuilder.java:949-955),
//! `ComponentBuilder.processLayerParent`
//! (ComponentBuilder.java:209-252), layer wiring
//! (`ValueInitializer.java:519-530,872-894`), orphan layers
//! (SyntaxAnalyzer.java:513-517; DocumentBuilder.java:571-585).

#![allow(
    clippy::unwrap_used,
    reason = "test helper: parse/generate must succeed for synthetic input"
)]

use std::sync::Arc;

use flex_mxml::r#gen::{ComponentInfo, ComponentModel, PropertyInfo};
use flex_mxml::{GenOptions, generate, parse};

fn generated(source: &str, class: &str) -> String {
    let doc = parse(source).unwrap();
    generate(&doc, &GenOptions::new("", class)).unwrap().code
}

#[test]
fn reparent_moves_target_via_additems_and_leaves_content() {
    // `fx:Reparent` inside the destination group: the reparent entry
    // is filtered from the destination's content array
    // (`Array.getElementInitializerIterator`, Array.java:113-122),
    // the target gains a deferred `AddItems` override in the
    // reparent's states (`processReparentNode` /
    // `constructAddItems`, StatesModel.java:275-342,838-873), and a
    // group whose only child is state-filtered to another state
    // still assigns the empty content array (the synthetic `Array`
    // model exists, `OkCoerceToArray`, AbstractBuilder.java:949-955).
    let code = generated(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:states><s:State name=\"a\"/><s:State name=\"b\" basedOn=\"a\"/></s:states>\
         <s:Group id=\"g1\"><s:Button id=\"moving\" label=\"m\" includeIn=\"a\"/></s:Group>\
         <s:Group id=\"g2\" includeIn=\"b\">\
         <fx:Reparent target=\"moving\" includeIn=\"b\"/></s:Group>\
         </s:Application>",
        "ReparentCase",
    );
    assert!(
        code.contains("temp.mxmlContent = [];"),
        "empty content array assignment missing:\n{code}"
    );
    assert!(
        !code.contains("[null]"),
        "reparent leaked into a content array as null:\n{code}"
    );
    let reparent = code
        .find(
            "{itemsFactory: _ReparentCase_Button1_factory, destination: \"g2\", \
             propertyName: \"mxmlContent\", position: \"first\"}",
        )
        .expect("reparent AddItems wiring");
    let own = code
        .find("_ReparentCase_Group2_factory, destination: null")
        .expect("g2 own AddItems");
    assert!(
        reparent < own,
        "reparent override must lead the state's AddItems list \
         (deferred registration, StatesModel.java:1108-1111):\n{code}"
    );
}

#[test]
fn reparent_after_persistent_sibling_uses_relative_to() {
    // `buildRelativeSiblingList` (StatesModel.java:702-742) stops at
    // the first persistent preceding sibling in the destination:
    // the reparent lands `after` it instead of `first`.
    let code = generated(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:states><s:State name=\"a\"/><s:State name=\"b\" basedOn=\"a\"/></s:states>\
         <s:Group id=\"g1\"><s:Button id=\"moving\" label=\"m\" includeIn=\"a\"/></s:Group>\
         <s:Group id=\"g2\" includeIn=\"b\"><s:Button id=\"anchor\" label=\"x\"/>\
         <fx:Reparent target=\"moving\" includeIn=\"b\"/></s:Group>\
         </s:Application>",
        "ReparentAfter",
    );
    assert!(
        code.contains(
            "{itemsFactory: _ReparentAfter_Button1_factory, destination: \"g2\", \
             propertyName: \"mxmlContent\", position: \"after\", relativeTo: [\"anchor\"]}"
        ),
        "relative reparent AddItems missing:\n{code}"
    );
}

#[test]
fn design_layer_flattens_children_and_assigns() {
    // `SyntaxAnalyzer.traverse` splices DesignLayer children into
    // the grandparent's default content (SyntaxAnalyzer.java:
    // 497-518); each layered child assigns `designLayer` to its
    // nearest persisted layer and nested layers register through
    // `addLayer` (`ValueInitializer.java:519-530,872-894`), with the
    // layer creators called eagerly in the constructor
    // (`generateDesignLayerInitializers`,
    // ImplementationGenerator.java:2176-2188).
    let code = generated(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:Group id=\"box\">\
         <fx:DesignLayer id=\"layerA\">\
         <s:Button id=\"inner\" label=\"x\"/>\
         <fx:DesignLayer id=\"layerB\"><s:Label id=\"deep\" text=\"t\"/></fx:DesignLayer>\
         </fx:DesignLayer>\
         <s:Button id=\"outer\" label=\"y\"/>\
         </s:Group></s:Application>",
        "Layers",
    );
    assert!(
        code.contains(
            "temp.mxmlContent = [_Layers_Button1_i(), _Layers_Label1_i(), _Layers_Button2_i()];"
        ),
        "layered children must flatten into the group content:\n{code}"
    );
    assert!(
        code.contains("_Layers_DesignLayer1_i();") && code.contains("_Layers_DesignLayer2_i();"),
        "layer initializers missing from constructor:\n{code}"
    );
    assert!(
        code.contains("layerA.addLayer(temp);"),
        "nested layer must register with its parent layer:\n{code}"
    );
    assert!(
        code.contains("temp.designLayer = layerA;") && code.contains("temp.designLayer = layerB;"),
        "layered children must assign their design layer:\n{code}"
    );
    assert!(
        code.contains("layerA : mx.core.DesignLayer")
            && code.contains("layerB : mx.core.DesignLayer"),
        "layer members must be declared as DesignLayer:\n{code}"
    );
    assert!(
        !code.contains("[null]"),
        "design layer leaked into content as null:\n{code}"
    );
    let layer_def = code.find("_Layers_DesignLayer1_i() : mx.core.DesignLayer");
    let group_def = code.find("_Layers_Group1_i() : spark.components.Group");
    assert!(
        layer_def.is_some() && group_def.is_some_and(|g| layer_def.unwrap() < g),
        "layer creators must lead the support stream:\n{code}"
    );
}

#[test]
fn orphan_design_layer_materializes() {
    // An id'd layer with no children is an orphan declaration
    // (`SyntaxAnalyzer.java:513-517`) materialized after the root
    // build (`DocumentBuilder.postProcessDesignLayers`,
    // DocumentBuilder.java:571-585).
    let code = generated(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:Group id=\"box\"><fx:DesignLayer id=\"orphan\"/></s:Group>\
         </s:Application>",
        "Orphan",
    );
    assert!(
        code.contains("_Orphan_DesignLayer1_i() : mx.core.DesignLayer")
            && code.contains("_Orphan_DesignLayer1_i();"),
        "orphan layer creator/initializer missing:\n{code}"
    );
    assert!(
        code.contains("orphan : mx.core.DesignLayer"),
        "orphan layer member not declared:\n{code}"
    );
}

#[test]
fn unpersisted_design_layer_is_transparent() {
    // A layer with no attributes (or only default alpha/visible and
    // no id) is optimized away: children flatten without any
    // designLayer assignment (`ComponentBuilder.processLayerParent`,
    // ComponentBuilder.java:209-252).
    let code = generated(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:Group id=\"box\">\
         <fx:DesignLayer><s:Button id=\"b\" label=\"x\"/></fx:DesignLayer>\
         </s:Group></s:Application>",
        "PlainLayer",
    );
    assert!(
        code.contains("temp.mxmlContent = [_PlainLayer_Button1_i()];"),
        "child must flatten into group content:\n{code}"
    );
    assert!(
        !code.contains(".designLayer") && !code.contains("DesignLayer1_i"),
        "unpersisted layer must not materialize:\n{code}"
    );
}

/// Root-default-property probe model: `Group` carries
/// `mxmlContent: Array[mx.core.IVisualElement]`; the `Button` view is
/// present only when `button_view`, and visual only when
/// `button_visual`. Existence (`class_exists`) is always true for
/// both classes, so a missing view is the "known class, unknown
/// type" shape.
#[derive(Debug)]
struct LayerProbeModel {
    button_view: bool,
    button_visual: bool,
}

impl ComponentModel for LayerProbeModel {
    fn class_exists(&self, q: &str) -> bool {
        matches!(q, "spark.components.Group" | "spark.components.Button")
    }

    fn component_info(&self, q: &str) -> Option<ComponentInfo> {
        let mut info = ComponentInfo::default();
        match q {
            "spark.components.Group" => {
                info.default_property = Some("mxmlContent".to_string());
                info.properties.insert(
                    "mxmlContent".into(),
                    PropertyInfo {
                        type_name: Some("Array".into()),
                        writable: true,
                        array_element_type: Some("mx.core.IVisualElement".into()),
                        ..Default::default()
                    },
                );
                Some(info)
            }
            "spark.components.Button" if self.button_view => {
                if self.button_visual {
                    info.ancestors.insert("mx.core.IVisualElement".into());
                }
                Some(info)
            }
            _ => None,
        }
    }
}

fn gen_layer_probe(body: &str, model: LayerProbeModel) -> Result<String, String> {
    let text = format!(
        "<s:Group xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">{body}</s:Group>"
    );
    let doc = parse(&text).map_err(|e| e.to_string())?;
    let mut opts = GenOptions::new("", "LayerProbe");
    opts.component_model = Some(Arc::new(model));
    generate(&doc, &opts)
        .map(|g| g.code)
        .map_err(|e| e.to_string())
}

#[test]
fn layered_child_without_type_view_stays_lenient() {
    // Regression: root default-property validation
    // (`DocumentBuilder.defaultPropertyElement`, DocumentBuilder.java:
    // 646-656) decides from the child's resolved type
    // (`AbstractBuilder.java:1210-1215`). A known class with no
    // collected view is unknown-assignable, not non-assignable:
    // direct and DesignLayer-spliced (`SyntaxAnalyzer.java:497-506`)
    // children alike must generate.
    let layered = "<fx:DesignLayer id='outer' visible='false'>\
        <fx:DesignLayer id='inner'><s:Button id='b'/></fx:DesignLayer>\
        </fx:DesignLayer>";
    for body in [layered, "<s:Button id='b'/>"] {
        let code = gen_layer_probe(
            body,
            LayerProbeModel {
                button_view: false,
                button_visual: false,
            },
        )
        .unwrap_or_else(|e| panic!("{body} must generate: {e}"));
        assert!(
            code.contains("_LayerProbe_Button1_i()"),
            "button factory missing:\n{code}"
        );
    }
}

#[test]
fn layered_nonvisual_child_with_view_rejected() {
    // With a type view the same spliced child is checked like a
    // direct one: non-assignable to `Array`/`IVisualElement` logs
    // the single-rvalue nested-declaration wording
    // (`DocumentBuilder.java:428-434`); visual assignability passes.
    let layered = "<fx:DesignLayer id='outer'>\
        <fx:DesignLayer id='inner'><s:Button id='b'/></fx:DesignLayer>\
        </fx:DesignLayer>";
    let err = gen_layer_probe(
        layered,
        LayerProbeModel {
            button_view: true,
            button_visual: false,
        },
    )
    .unwrap_err();
    assert!(
        err.contains(
            "'Button' declaration must be contained within the <Declarations> tag, \
             since it is not assignable to the default property's type 'Array' \
             or element type 'mx.core.IVisualElement'."
        ),
        "{err}"
    );
    gen_layer_probe(
        layered,
        LayerProbeModel {
            button_view: true,
            button_visual: true,
        },
    )
    .expect("visual layered child must generate");
}
