//! Unit tests for the DOM → AS3 emitters (public API only).
pub mod as_genco;
pub mod attr_embed;
pub mod binding_array_dest;
pub mod binding_exprs;
pub mod binding_exprs_states;
pub mod binding_style_dest;
pub mod builder_dispatch;
pub mod builder_root;
mod builder_stub;
pub mod class_tables;
pub mod composed_binding;
pub mod descriptor_deferred;
pub mod descriptor_lines;
pub mod descriptor_text;
pub mod event_braces;
pub mod font_embed;
pub mod grammar_residue;
mod halo_container_descriptor;
pub mod halo_descriptor_scoped;
pub mod halo_root_declarations;
pub mod halo_states;
pub mod header;
pub mod inherited_id;
pub mod initialized;
pub mod inline_factory;
mod label_model;
pub mod language_version;
pub mod manifest_families;
mod model_decl;
pub mod mxml_codegen_audit;
pub mod package_form;
pub mod probe_miscres;
pub mod reparent_layers;
pub mod repeater;
pub mod rpc_services;
mod skin_state;
pub mod state_model;
pub mod state_overrides;
pub mod style_decl_ns;
pub mod text_parser;
pub mod typed_refs;
pub mod typereflect;
pub mod validate;
mod watcher_casts;
mod watcher_compound;
mod watcher_extended;
mod watcher_identity;
mod watcher_midindex;
mod watcher_ops;
mod watcher_packaged;
mod watcher_remain;
mod watcher_repeater;
mod watcher_root_events;
mod watcher_suppressed;
mod watcher_xml;
pub mod xml_genco;
use self::label_model::LabelModel;
use flex_mxml::r#gen::{GenError, LineMapping};
use flex_mxml::{GenOptions, generate, parse};
#[test]
fn paren_text_is_property_only_events_listen() {
    // Regression for the `spark-form` gen rejection: parenthesized text
    // must stay a property assignment, never an event listener body
    // (Java resolves by type; `EVENT_ATTRS` stands in, members only).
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
            "public function ___ParenText_Label1_click(event: flash.events.MouseEvent): void"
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
        // `0x000000` parses through `Integer.decode`
        // (`TextParser.java:626-647`) and renders as the canonical
        // `Integer.toString` form.
        "temp.hex = 0;",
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
fn invalid_and_reserved_word_ids_rejected() {
    // `registerVariable` checks `TextParser.isValidIdentifier` first
    // (`mxml.InterfaceCompiler.InvalidIdentifier`): a leading-digit
    // id (`e04-bad-id` shape) and an AS3 reserved word
    // (`StandardDefs.as3ReservedWords`) reject with the same error
    // variant and line. Only the leading-digit row pins the rendered
    // message, as before.
    for (id, class_name, message) in [
        (
            "9lives",
            "BadId",
            Some("'9lives' is not a valid identifier."),
        ),
        ("class", "ReservedId", None),
    ] {
        let doc = parse(&format!(
            "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\">\
             <s:Button id=\"{id}\" label=\"x\"/>\
             </s:Application>"
        ))
        .unwrap();
        let err = generate(&doc, &GenOptions::new("", class_name)).unwrap_err();
        assert_eq!(
            err,
            GenError::InvalidIdentifier {
                id: id.to_string(),
                line: 1
            }
        );
        if let Some(message) = message {
            assert_eq!(err.to_string(), message);
        }
    }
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
