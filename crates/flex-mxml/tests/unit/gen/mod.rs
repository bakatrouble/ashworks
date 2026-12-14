//! Unit tests for the DOM → AS3 emitters (public API only).

pub mod font_embed;
pub mod header;
pub mod initialized;
mod label_model;
pub mod package_form;
pub mod state_overrides;
pub mod validate;

use flex_mxml::r#gen::{GenError, LineMapping};
use flex_mxml::{GenOptions, generate, parse};

use self::label_model::LabelModel;

#[test]
fn paren_text_is_property_only_events_listen() {
    // Regression for the `spark-form` gen rejection: `text="(ex. 123
    // Main Street)"` must be a property assignment, never an
    // `addEventListener("text", …)` body (which `asc-frontend`
    // rejects). Java resolves by type (`DeclarationHandler.invoke`:
    // `type.getEvent` first); `EVENT_ATTRS` is the stand-in, so only
    // members listen. The factory path wires properties as `temp`
    // assignments and events as named `___Class_TagN_event` methods.
    let doc = parse(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:Label text=\"(ex. 123 Main Street)\" click=\"doIt()\"/>\
         </s:Application>",
    )
    .unwrap();
    let mut opts = GenOptions::new("", "ParenText");
    opts.component_model = Some(std::sync::Arc::new(LabelModel));
    let code = generate(&doc, &opts).unwrap().code;
    assert!(
        code.contains("temp.text = \"(ex. 123 Main Street)\";"),
        "paren string must be a property assignment:\n{code}"
    );
    assert!(
        !code.contains("addEventListener(\"text\""),
        "non-event attribute must never listen:\n{code}"
    );
    assert!(
        code.contains("temp.addEventListener(\"click\", ___ParenText_Label1_click);"),
        "event-table member must listen through a named method:\n{code}"
    );
    assert!(
        code.contains(
            "public function ___ParenText_Label1_click(event:flash.events.MouseEvent):void"
        ),
        "event method must name the TagN and type the event:\n{code}"
    );
}

#[test]
fn line_maps_only_when_numbered() {
    // The spike DOM carries no line numbers, so `generate` records no
    // mappings — the public surface of the `embed_text(mxml_line > 0)`
    // rule (was: direct `Emitter` + `LineMapping` assertions).
    let doc = parse("<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\"/>").unwrap();
    let generated = generate(&doc, &GenOptions::new("", "Mapped")).unwrap();
    assert!(!generated.code.is_empty());
    assert!(
        generated
            .line_map
            .iter()
            .all(|mapping: &LineMapping| mapping.mxml_line > 0),
        "spike DOM carries no lines, so no mapping may claim one"
    );
}

#[test]
fn value_rendering_quotes_strings_keeps_numbers() {
    // Was: direct `value_expr` assertions. Same cases driven through the
    // public `parse` + `generate` path as property assignments.
    let doc = parse(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:Label width=\"800\" ratio=\"1.5\" hex=\"0x000000\" flag=\"true\" code=\"00\" label=\"OK\" quoted=\"a&quot;b\"/>\
         </s:Application>",
    )
    .unwrap();
    let code = generate(&doc, &GenOptions::new("", "Values")).unwrap().code;
    for line in [
        "temp.width = 800;",
        "temp.ratio = 1.5;",
        "temp.hex = 0x000000;",
        "temp.flag = true;",
        "temp.code = \"00\";",
        "temp.label = \"OK\";",
        "temp.quoted = \"a\\\"b\";",
    ] {
        assert!(code.contains(line), "missing {line}:\n{code}");
    }
}

#[test]
fn unresolved_namespace_is_loud() {
    // An unresolvable *root* tag is a missing base class, not a
    // missing component: the reference (`gfx-tags-testscript`)
    // reports `Unable to locate specified base class 'Foo' for
    // component class 'Foo'.`
    let doc = parse("<local:Foo xmlns:local=\"fxg.views.*\"/>").unwrap();
    let err = generate(&doc, &GenOptions::new("", "Foo")).unwrap_err();
    assert_eq!(
        err.to_string(),
        "Unable to locate specified base class 'Foo' for component class 'Foo'."
    );
}

#[test]
fn nested_state_content_rejected() {
    // Probed against the binary SDK (`mxmlc -keep`): nested `State`
    // content is a reference rejection (`State overrides may no
    // longer be explicitly declared`). The pipeline fails loudly
    // instead of emitting the old `StatesGenerator phase` deferral.
    let doc = parse(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:states><s:State name=\"a\"><s:Button label=\"x\"/></s:State></s:states>\
         </s:Application>",
    )
    .unwrap();
    let err = generate(&doc, &GenOptions::new("", "Nested")).unwrap_err();
    assert_eq!(err, GenError::InvalidOverrideDeclaration { line: 1 });
    assert_eq!(
        err.to_string(),
        "State overrides may no longer be explicitly declared. The legacy states syntax has been deprecated."
    );
}

#[test]
fn base_class_not_found_names_component_and_base() {
    // Blessed `gfx-tags-testscript` shape: component class from the
    // file stem, bare local name for the base.
    let doc =
        parse("<UnitTester xmlns:mx=\"http://www.adobe.com/2006/mxml\" xmlns=\"*\"/>").unwrap();
    let err = generate(&doc, &GenOptions::new("", "GraphicsTagsTestScript")).unwrap_err();
    assert_eq!(
        err,
        GenError::BaseClassNotFound {
            class_name: "GraphicsTagsTestScript".to_string(),
            base_class_name: "UnitTester".to_string(),
        }
    );
    assert_eq!(
        err.to_string(),
        "Unable to locate specified base class 'UnitTester' for component class 'GraphicsTagsTestScript'."
    );
}

#[test]
fn legacy_state_overrides_generate() {
    // `v05-mx-states-overrides` shape: a `State` whose children are all
    // legacy override elements (`AddChild`, `SetProperty`, …) is valid
    // and generates; only a visual child is the reference rejection
    // (covered by `nested_state_content_rejected`).
    let doc = parse(
        "<mx:Application xmlns:mx=\"http://www.adobe.com/2006/mxml\">\
         <mx:states><mx:State name=\"in\" basedOn=\"out\">\
         <mx:AddChild relativeTo=\"{p}\"><mx:Button id=\"extra\"/></mx:AddChild>\
         <mx:SetProperty target=\"{p}\" name=\"title\" value=\"hi\"/>\
         <mx:RemoveChild target=\"{bye}\"/>\
         </mx:State></mx:states>\
         <mx:Panel id=\"p\" title=\"t\"/>\
         </mx:Application>",
    )
    .unwrap();
    let code = generate(&doc, &GenOptions::new("", "LegacyStates"))
        .expect("legacy override states must generate")
        .code;
    // `StatesGenerator` emits state factories with `basedOn` plus the
    // `overrides` array, and one supporting factory per override element.
    assert!(code.contains("temp.basedOn = \"out\";"), "{code}");
    assert!(code.contains("temp.overrides = ["), "{code}");
    assert!(code.contains("new mx.states.AddChild();"), "{code}");
    assert!(
        code.contains("temp.targetFactory = new mx.core.DeferredInstanceFromFunction("),
        "{code}"
    );
    assert!(code.contains("temp.name = \"title\";"), "{code}");
    assert!(code.contains("temp.value = \"hi\";"), "{code}");
    assert!(code.contains("import mx.states.SetProperty;"), "{code}");
    // Autogenerated override members and their target bindings.
    assert!(
        code.contains("public var _LegacyStates_AddChild1"),
        "{code}"
    );
    assert!(
        code.contains("_LegacyStates_AddChild1.relativeTo"),
        "{code}"
    );
    assert!(code.contains("_LegacyStates_SetProperty1.target"), "{code}");
    assert!(
        code.contains("this.states = [_LegacyStates_State1_c()];"),
        "{code}"
    );
    // MXML 2006 does not implement `IStateClient2` (StatesModel.java:109).
    assert!(!code.contains("IStateClient2"), "{code}");
}

#[test]
fn data_declarations_generate() {
    // `v08` / `v10` shapes: `Vector`, `Model`, `XML` and `XMLList`
    // declarations lower to compilable stubs with declared members.
    let doc = parse(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:Declarations>\
         <fx:Vector type=\"String\" id=\"vec\"><fx:String>a</fx:String></fx:Vector>\
         <fx:Model id=\"m1\"><data><n>v</n></data></fx:Model>\
         <fx:XML id=\"xdoc\"><root><a>1</a></root></fx:XML>\
         <fx:XMLList id=\"xl\"><i>one</i></fx:XMLList>\
         </fx:Declarations><s:Button id=\"b1\" label=\"x\"/>\
         </s:Application>",
    )
    .unwrap();
    let code = generate(&doc, &GenOptions::new("", "DataDecls"))
        .expect("data declarations must generate")
        .code;
    for id in ["vec", "m1", "xdoc", "xl"] {
        assert!(code.contains(id), "member {id} must be declared:\n{code}");
    }
}

#[test]
fn services_and_inline_component_generate() {
    // `v11` / `v14` shapes: `RemoteObject` / `WebService` services and
    // inline `Component` declarations stay compilable.
    let doc = parse(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:mx=\"library://ns.adobe.com/flex/mx\">\
         <fx:Declarations>\
         <mx:RemoteObject id=\"ro\" destination=\"d\">\
         <mx:method name=\"m\"/></mx:RemoteObject>\
         <mx:WebService id=\"ws\" wsdl=\"u\">\
         <mx:operation name=\"op\"/></mx:WebService>\
         <fx:Component className=\"R\"><s:Button label=\"w\"/></fx:Component>\
         </fx:Declarations><s:Button id=\"b1\" label=\"x\"/>\
         </s:Application>",
    )
    .unwrap();
    generate(&doc, &GenOptions::new("", "SvcInline"))
        .expect("services and inline components must generate");
}

#[test]
fn object_property_components_fold() {
    // `v08-primitives` shape: `<fx:Object>` properties written as
    // elements (`<fx:prop1>va</fx:prop1>`) fold into the object literal
    // instead of failing codegen.
    let doc = parse(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:Declarations><fx:Object id=\"obj\">\
         <fx:prop1>va</fx:prop1><fx:prop2>2</fx:prop2>\
         </fx:Object></fx:Declarations><s:Button id=\"b1\" label=\"x\"/>\
         </s:Application>",
    )
    .unwrap();
    let code = generate(&doc, &GenOptions::new("", "ObjProps"))
        .expect("object properties must generate")
        .code;
    assert!(code.contains("prop1"), "{code}");
}

#[test]
fn invalid_id_rejected_like_reference() {
    // Fabricated `e04-bad-id` shape: `registerVariable` checks
    // `TextParser.isValidIdentifier` first
    // (`mxml.InterfaceCompiler.InvalidIdentifier`).
    let doc = parse(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:Button id=\"9lives\" label=\"x\"/>\
         </s:Application>",
    )
    .unwrap();
    let err = generate(&doc, &GenOptions::new("", "BadId")).unwrap_err();
    assert_eq!(
        err,
        GenError::InvalidIdentifier {
            id: "9lives".to_string(),
            line: 1
        }
    );
    assert_eq!(err.to_string(), "'9lives' is not a valid identifier.");
}

#[test]
fn reserved_word_id_rejected() {
    // `isValidIdentifier` also rejects AS3 reserved words
    // (`StandardDefs.as3ReservedWords`).
    let doc = parse(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:Button id=\"class\" label=\"x\"/>\
         </s:Application>",
    )
    .unwrap();
    let err = generate(&doc, &GenOptions::new("", "ReservedId")).unwrap_err();
    assert_eq!(
        err,
        GenError::InvalidIdentifier {
            id: "class".to_string(),
            line: 1
        }
    );
}

#[test]
fn duplicate_id_rejected_like_reference() {
    // Fabricated `e05-dup-id` shape: `identifier 'same' used more than
    // once (`mxml.InterfaceCompiler.IdentifierUsedMoreThanOnce`).
    let doc = parse(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:Button id=\"same\" label=\"a\"/>\
         <s:Button id=\"same\" label=\"b\"/>\
         </s:Application>",
    )
    .unwrap();
    let err = generate(&doc, &GenOptions::new("", "DupId")).unwrap_err();
    assert_eq!(
        err,
        GenError::IdentifierUsedMoreThanOnce {
            id: "same".to_string(),
            line: 1
        }
    );
    assert_eq!(err.to_string(), "identifier 'same' used more than once.");
}

#[test]
fn id_matching_class_name_rejected() {
    // `registerVariable` third arm
    // (`mxml.InterfaceCompiler.IdentifierMatchesClassName`).
    let doc = parse(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:Button id=\"SameName\" label=\"x\"/>\
         </s:Application>",
    )
    .unwrap();
    let err = generate(&doc, &GenOptions::new("", "SameName")).unwrap_err();
    assert_eq!(
        err,
        GenError::IdentifierMatchesClassName {
            name: "SameName".to_string(),
            line: 1
        }
    );
    assert_eq!(
        err.to_string(),
        "'SameName': identifier and class may not have the same name."
    );
}

#[test]
fn root_service_outside_declarations_rejected() {
    // Fabricated `e52-rpc-outside-decl` shape:
    // `DocumentBuilder.DocumentChildNodeHandler.languageNode` logs
    // `NestedDeclaration` for MXML 2009+ service nodes at the root.
    let doc = parse(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:mx=\"library://ns.adobe.com/flex/mx\">\
         <mx:HTTPService id=\"hs\" url=\"http://localhost/x\"/>\
         <s:Button id=\"b1\" label=\"x\"/>\
         </s:Application>",
    )
    .unwrap();
    let err = generate(&doc, &GenOptions::new("", "RpcOutside")).unwrap_err();
    assert_eq!(
        err,
        GenError::NestedDeclaration {
            declaration: "HTTPService".to_string(),
            line: 1
        }
    );
    assert_eq!(
        err.to_string(),
        "'HTTPService' declaration must be contained within the <Declarations> tag since it does not implement 'mx.core.IUIComponent'."
    );
}

#[test]
fn service_inside_declarations_generates() {
    // Same service inside `<Declarations>` is the valid shape (see
    // `services_and_inline_component_generate`): no `NestedDeclaration`.
    let doc = parse(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:mx=\"library://ns.adobe.com/flex/mx\">\
         <fx:Declarations>\
         <mx:HTTPService id=\"hs\" url=\"http://localhost/x\"/>\
         </fx:Declarations><s:Button id=\"b1\" label=\"x\"/>\
         </s:Application>",
    )
    .unwrap();
    let out =
        generate(&doc, &GenOptions::new("", "RpcInside")).expect("declared services must generate");
    // The mx-namespace tag resolves to the MXML-callable subclass
    // (`mx.rpc.http.mxml.HTTPService`, like RemoteObject/WebService),
    // not the AS3-only `mx.rpc.http.HTTPService`.
    assert!(
        out.code.contains("mx.rpc.http.mxml.HTTPService"),
        "{}",
        out.code
    );
    assert!(
        !out.code.contains("mx.rpc.http.HTTPService;")
            && !out.code.contains(": mx.rpc.http.HTTPService\n"),
        "{}",
        out.code
    );
}
