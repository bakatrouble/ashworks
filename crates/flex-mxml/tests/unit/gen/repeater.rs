//! `mx:Repeater` main codegen: descriptor children, `Array`
//! members, `RepeatableBinding` emission, and the interface-file
//! member types (`ValueInitializer.java:544-585,960-1010`;
//! `InitializedPropertyDeclaration.java:57`;
//! `BindingExpression.java:626-658,761-763`;
//! `InterfaceCompiler.java:1097-1112,1365-1368`).

#![allow(clippy::unwrap_used, reason = "integration test: fail loudly on bugs")]

use std::sync::Arc;

use flex_mxml::r#gen::{ComponentInfo, ComponentModel, PropertyInfo};
use flex_mxml::{GenOptions, generate, generate_interface, parse};

#[derive(Debug)]
struct RepeaterModel;

fn prop(ty: &str) -> PropertyInfo {
    PropertyInfo {
        type_name: Some(ty.to_string()),
        writable: true,
        ..Default::default()
    }
}

impl ComponentModel for RepeaterModel {
    fn class_exists(&self, q: &str) -> bool {
        matches!(
            q,
            "mx.core.Application"
                | "mx.core.Repeater"
                | "mx.controls.Label"
                | "mx.containers.VBox"
                | "spark.components.Application"
                | "spark.components.Group"
                | "spark.components.Label"
        )
    }

    fn component_info(&self, q: &str) -> Option<ComponentInfo> {
        let mut info = ComponentInfo::default();
        match q {
            "mx.core.Application" | "mx.containers.VBox" => {
                info.ancestors.insert("mx.core.IContainer".to_string());
            }
            "mx.core.Repeater" => {
                info.properties
                    .insert("dataProvider".into(), prop("Object"));
                info.properties.insert("count".into(), prop("int"));
            }
            "mx.controls.Label" | "spark.components.Label" => {
                info.properties.insert("text".into(), prop("String"));
            }
            "spark.components.Application" | "spark.components.Group" => {}
            _ => return None,
        }
        Some(info)
    }
}

fn gen_code(doc_text: &str, class: &str) -> String {
    let doc = parse(doc_text).unwrap();
    let mut opts = GenOptions::new("", class);
    opts.component_model = Some(Arc::new(RepeaterModel));
    generate(&doc, &opts).unwrap().code
}

const HEAD: &str = "<mx:Application xmlns:mx=\"http://www.adobe.com/2006/mxml\" \
    layout=\"vertical\">";

#[test]
fn repeater_children_are_descriptors_with_array_members_and_repeatable_bindings() {
    let code = gen_code(
        &format!(
            "{HEAD}<mx:Repeater id=\"rep\" dataProvider=\"{{items}}\">\
             <mx:Label text=\"{{rep.currentItem}}\"/></mx:Repeater>\
             <mx:Script><![CDATA[[Bindable] public var items:Array;]]></mx:Script>\
             </mx:Application>"
        ),
        "RepeaterTests",
    );
    assert!(
        code.contains("public var _RepeaterTests_Label1 : Array;"),
        "repeater child member is Array-typed:\n{code}"
    );
    assert!(
        code.contains("public var rep : mx.core.Repeater;"),
        "the repeater itself keeps its class type:\n{code}"
    );
    assert_eq!(
        code.matches("childDescriptors: [").count(),
        2,
        "root and repeater both carry childDescriptors:\n{code}"
    );
    assert!(
        !code.contains("mxmlContent"),
        "repeater children never ride mxmlContent:\n{code}"
    );
    assert!(
        code.contains("new mx.binding.RepeatableBinding(this,"),
        "destination inside the repeater is repeatable:\n{code}"
    );
    assert!(
        code.contains("(rep.mx_internal::getItemAt(repeaterIndices[0]))"),
        "currentItem rewrites to getItemAt:\n{code}"
    );
    assert!(
        code.contains(
            "_RepeaterTests_Label1[instanceIndices[0]].text = _sourceFunctionReturnValue;"
        ),
        "destination assigns through instanceIndices:\n{code}"
    );
}

#[test]
fn repeater_interface_members_are_array_typed() {
    // `InterfaceCompiler.analyze` bumps repeaterNum before the
    // repeater's own id registers, so both members read `Array`
    // in the interface file (implementation keeps `Repeater`).
    let doc = parse(&format!(
        "{HEAD}<mx:Repeater id=\"rep\" dataProvider=\"{{items}}\">\
         <mx:Label id=\"lab\" text=\"{{rep.currentItem}}\"/></mx:Repeater>\
         </mx:Application>"
    ))
    .unwrap();
    let opts = GenOptions::new("", "RepeaterTests");
    let interface = generate_interface(&doc, &opts).unwrap();
    assert!(
        interface.contains("public var rep : Array;"),
        "interface rep is Array:\n{interface}"
    );
    assert!(
        interface.contains("public var lab : Array;"),
        "interface lab is Array:\n{interface}"
    );
}

#[test]
fn repeater_current_index_rewrites_to_repeater_indices() {
    let code = gen_code(
        &format!(
            "{HEAD}<mx:Repeater id=\"rep\" count=\"3\">\
             <mx:Label text=\"{{rep.currentIndex}}\"/></mx:Repeater></mx:Application>"
        ),
        "IndexTests",
    );
    assert!(
        code.contains("var result:* = (repeaterIndices[0]);"),
        "currentIndex source:\n{code}"
    );
    assert!(
        code.contains("_IndexTests_Label1[instanceIndices[0]].text"),
        "indexed destination:\n{code}"
    );
}

#[test]
fn nested_repeater_bindings_stack_instance_indices() {
    let code = gen_code(
        &format!(
            "{HEAD}<mx:Script><![CDATA[[Bindable] public var groups:Array;]]></mx:Script>\
             <mx:Repeater id=\"outer\" dataProvider=\"{{groups}}\">\
             <mx:Repeater id=\"inner\" dataProvider=\"{{outer.currentItem.items}}\">\
             <mx:Label text=\"{{inner.currentItem}}\"/></mx:Repeater>\
             </mx:Repeater></mx:Application>"
        ),
        "NestedTests",
    );
    assert!(
        code.contains("public var inner : Array;"),
        "inner repeater member is Array (level 1):\n{code}"
    );
    assert!(
        code.contains("public var outer : mx.core.Repeater;"),
        "outer repeater member keeps its type:\n{code}"
    );
    assert!(
        code.contains("public var _NestedTests_Repeater1 : mx.core.Repeater;"),
        "direct repeater child ensures the parent under its \
         autogenerated id (MovieClip.addChild, rep/MovieClip.java:50-58):\n{code}"
    );
    assert!(
        code.contains("return (outer.mx_internal::getItemAt(repeaterIndices[0]).items);"),
        "outer currentItem at level 0:\n{code}"
    );
    assert!(
        code.contains("inner[instanceIndices[0]].dataProvider = _sourceFunctionReturnValue;"),
        "inner destination indexed by outer instance:\n{code}"
    );
    assert!(
        code.contains("inner[instanceIndices[0]].mx_internal::getItemAt(repeaterIndices[1])"),
        "inner currentItem at level 1:\n{code}"
    );
    assert!(
        code.contains("_NestedTests_Label1[instanceIndices[0]][instanceIndices[1]].text"),
        "label destination carries both indices:\n{code}"
    );
}

#[test]
fn anonymous_container_parent_of_repeater_is_declared() {
    // Reference probe: an anonymous halo container around a
    // repeater gets an autogenerated declared member; around a
    // plain label it stays a `_c()` value.
    let code = gen_code(
        &format!(
            "{HEAD}<mx:VBox><mx:Repeater id=\"rep\" count=\"2\">\
             <mx:Label text=\"hi\"/></mx:Repeater></mx:VBox></mx:Application>"
        ),
        "ParentTests",
    );
    assert!(
        code.contains("public var _ParentTests_VBox1 : mx.containers.VBox;"),
        "repeater parent ensured:\n{code}"
    );
    assert!(
        code.contains("id: \"_ParentTests_VBox1\""),
        "descriptor id names the ensured member:\n{code}"
    );
    let plain = gen_code(
        &format!("{HEAD}<mx:VBox><mx:Label text=\"hi\"/></mx:VBox></mx:Application>"),
        "ParentTests",
    );
    assert!(
        !plain.contains("_ParentTests_VBox1 :"),
        "plain label parent stays anonymous:\n{plain}"
    );
}

#[test]
fn explicit_parent_of_repeater_also_declares_autogenerated_member() {
    // `MovieClip.addChild` (`rep/MovieClip.java:50-58`) ensures the
    // parent declaration at child-add time, before the parent's
    // explicit id registers (`AbstractBuilder.java:1647-1663`):
    // an explicit-id parent of a repeater declares twice, under
    // its constructor autogenerated id and its explicit id. The
    // root is a parent too (`_Class_Application1`).
    let code = gen_code(
        &format!(
            "{HEAD}<mx:VBox id=\"box\"><mx:Repeater id=\"rep\" count=\"2\">\
             <mx:Label text=\"hi\"/></mx:Repeater></mx:VBox></mx:Application>"
        ),
        "ParentTests",
    );
    assert!(
        code.contains("public var _ParentTests_VBox1 : mx.containers.VBox;"),
        "explicit parent autogenerated duplicate:\n{code}"
    );
    assert!(
        code.contains("public var box : mx.containers.VBox;"),
        "explicit parent member:\n{code}"
    );
    let root_code = gen_code(
        &format!(
            "{HEAD}<mx:Repeater id=\"rep\" count=\"2\">\
             <mx:Label text=\"hi\"/></mx:Repeater></mx:Application>"
        ),
        "RootTests",
    );
    assert!(
        root_code.contains("public var _RootTests_Application1 : mx.core.Application;"),
        "root parent autogenerated member:\n{root_code}"
    );
}

#[test]
fn triple_nested_repeater_parents_each_declare_autogenerated() {
    // Each direct repeater parent ensures its declaration under
    // its autogenerated id: `a` at level 0 reads `Repeater`, `b`
    // at level 1 reads `Array` (`InitializedPropertyDeclaration.
    // java:57`); `c` parents no repeater and stays single.
    let code = gen_code(
        &format!(
            "{HEAD}<mx:Script><![CDATA[[Bindable] public var groups:Array;]]></mx:Script>\
             <mx:Repeater id=\"a\" dataProvider=\"{{groups}}\">\
             <mx:Repeater id=\"b\" dataProvider=\"{{a.currentItem.items}}\">\
             <mx:Repeater id=\"c\" dataProvider=\"{{b.currentItem.items}}\">\
             <mx:Label text=\"{{c.currentItem}}\"/></mx:Repeater>\
             </mx:Repeater></mx:Repeater></mx:Application>"
        ),
        "TripleTests",
    );
    assert!(
        code.contains("public var _TripleTests_Repeater1 : mx.core.Repeater;"),
        "level-0 parent duplicate:\n{code}"
    );
    assert!(
        code.contains("public var _TripleTests_Repeater2 : Array;"),
        "level-1 parent duplicate:\n{code}"
    );
    assert!(
        !code.contains("_TripleTests_Repeater3"),
        "leaf repeater parents no repeater:\n{code}"
    );
}

#[test]
fn repeater_as_document_root_generates_child_descriptors() {
    // A `Repeater` root is a container (`StandardDefs.isContainer`,
    // `StandardDefs.java:762-766`): its label is descriptor
    // content, not a nested declaration.
    let code = gen_code(
        "<mx:Repeater xmlns:mx=\"http://www.adobe.com/2006/mxml\" count=\"3\">\
         <mx:Label text=\"hi\"/></mx:Repeater>",
        "RootRepTests",
    );
    assert!(
        code.contains("childDescriptors: ["),
        "root repeater children are descriptors:\n{code}"
    );
    assert!(
        code.contains("type: mx.core.Repeater"),
        "root descriptor type:\n{code}"
    );
}

#[test]
fn repeater_in_declarations_takes_child_descriptors_assignment() {
    // Procedural path (`ValueInitializer.java:960-1010`): the
    // declaration `_i()` assigns `childDescriptors` through `cd`.
    let code = gen_code(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:mx=\"library://ns.adobe.com/flex/mx\">\
         <fx:Declarations><mx:Repeater id=\"rep\" count=\"2\">\
         <mx:Label text=\"hi\"/></mx:Repeater></fx:Declarations></s:Application>",
        "DeclTests",
    );
    assert!(
        code.contains("var cd:Array = temp.childDescriptors = ["),
        "procedural repeater assignment:\n{code}"
    );
    assert!(
        code.contains("for (var i:int = 0; i < cd.length; i++) cd[i].document = this;"),
        "descriptor document loop:\n{code}"
    );
    assert!(
        !code.contains("temp.mxmlContent"),
        "no procedural content for repeater children:\n{code}"
    );
}
