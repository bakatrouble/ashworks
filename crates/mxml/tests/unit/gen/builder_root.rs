//! `DocumentBuilder` root dispatch parity: `parseRootAttributes`
//! type parsing, `checkInvalidRootAttributes`, declarations-child
//! state-attribute rejection, and `[Frame]` loader generation.
//! Public API only, synthetic inputs.

use super::builder_stub::{StubModel, code, doc, messages, opts, root_doc};
use flex_mxml::generate;

#[test]
fn root_frame_rate_parsed_as_uint() {
    let generated = code(&root_doc("frameRate=\"0x18\"", ""));
    assert!(generated.contains("[SWF( frameRate='24')]"), "{generated}");
    let msgs = messages(&root_doc("frameRate=\"fast\"", ""));
    assert_eq!(
        msgs,
        ["Initializer for 'frameRate': cannot parse value of type uint from text 'fast'."]
    );
}

#[test]
fn root_color_and_swf_specials() {
    let msgs = messages(&root_doc("backgroundColor=\"banana\"", ""));
    assert_eq!(
        msgs,
        ["Initializer for 'backgroundColor': cannot parse value of type uint from text 'banana'."]
    );
    let generated = code(&root_doc(
        "useGPU=\"true\" scriptTimeLimit=\"500\" pageTitle=\"Hi\"",
        "",
    ));
    assert!(generated.contains("pageTitle='Hi'"), "{generated}");
    assert!(generated.contains("scriptTimeLimit='500'"), "{generated}");
    assert!(generated.contains("useGPU='true'"), "{generated}");
    let page = generated.find("pageTitle=").unwrap();
    let limit = generated.find("scriptTimeLimit=").unwrap();
    let gpu = generated.find("useGPU=").unwrap();
    assert!(
        page < limit && limit < gpu,
        "SWF keys must be TreeMap-ordered:\n{generated}"
    );
    assert!(!generated.contains("this.useGPU"), "{generated}");
}

#[test]
fn root_dimensions_parsed_and_percent_consumed() {
    let generated = code(&root_doc("width=\"100.9\"", ""));
    assert!(generated.contains("width='100'"), "{generated}");
    assert!(!generated.contains("width='100.9'"), "{generated}");
    let generated = code(&root_doc("height=\"50%\"", ""));
    assert!(generated.contains("heightPercent='50%'"), "{generated}");
    assert!(!generated.contains("percentHeight"), "{generated}");
}

#[test]
fn root_theme_and_preloader_class_checks() {
    let msgs = messages(&root_doc("theme=\"halo\"", ""));
    assert!(
        msgs.iter()
            .any(|m| m.contains("'theme' attribute is no longer supported")),
        "{msgs:?}"
    );
    let msgs = messages(&root_doc("preloader=\"not a class!\"", ""));
    assert_eq!(
        msgs,
        ["Invalid class name 'not a class!' specified for 'preloader' attribute."]
    );
}

#[test]
fn root_id_and_state_attrs_rejected() {
    let msgs = messages(&root_doc("id=\"rooty\"", ""));
    assert_eq!(
        msgs,
        ["id attribute is not allowed on the root tag of a component."]
    );
    let msgs = messages(&root_doc(
        "includeIn=\"a\"",
        "<s:states><s:State name=\"a\"/></s:states>",
    ));
    assert_eq!(
        msgs,
        [
            "The includeIn and excludeFrom attributes are not allowed on the root tag of a component."
        ]
    );
    let msgs = messages(&root_doc("itemDestructionPolicy=\"auto\"", ""));
    assert_eq!(
        msgs,
        [
            "The itemCreationPolicy and itemDestructionPolicy attributes are not allowed on the root tag of a component."
        ]
    );
}

#[test]
fn declarations_child_state_attrs_rejected() {
    let msgs = messages(&doc(
        "<fx:Declarations><s:Button id=\"b1\" label=\"x\" includeIn=\"a\"/></fx:Declarations>",
    ));
    assert!(msgs.iter().any(|m| m
        == "The includeIn and excludeFrom attributes are not allowed on immediate children of the <Declarations> tag."), "{msgs:?}");
}

#[test]
fn frame_metadata_suppresses_loader_generation() {
    let model = StubModel::new(Some("mx.managers.SystemManager".into()));
    let doc = root_doc(
        "",
        "<fx:Metadata>[Frame(factoryClass=\"mine\")]</fx:Metadata>",
    );
    let generated = generate(&doc, &opts(model, "Framed"))
        .expect("must generate")
        .code;
    assert!(
        generated.contains("[Frame(extraClass=\"FlexInit\")]"),
        "{generated}"
    );
    assert!(
        !generated.contains("factoryClass=\"_Framed_"),
        "{generated}"
    );
}

#[test]
fn secondary_document_suppresses_frame_metadata() {
    // `rootPostProcess` runs only for the root unit
    // (`unit.isRoot()` gate, `DocumentBuilder.java:201-204`): a
    // secondary document (sibling `.mxml` superclass) whose root
    // class carries a loader factory emits no `[Frame]` lines and
    // references no FlexInit/Styles companions.
    let model = StubModel::new(Some("mx.managers.SystemManager".into()));
    let doc = root_doc("", "");
    let generated = generate(&doc, &opts(model, "Second").with_secondary_document())
        .expect("must generate")
        .code;
    assert!(
        !generated.contains("[Frame("),
        "secondary document carries no loader frame metadata:\n{generated}"
    );
}

#[test]
fn loader_names_are_sanitized() {
    let model = StubModel::new(Some("mx.managers.SystemManager".into()));
    let doc = root_doc("", "");
    let generated = generate(&doc, &opts(model, "My.App"))
        .expect("must generate")
        .code;
    assert!(
        generated.contains("[Frame(extraClass=\"_My_App_FlexInit\")]"),
        "{generated}"
    );
    assert!(
        generated.contains("factoryClass=\"_My_App_mx_managers_SystemManager\""),
        "{generated}"
    );
}
