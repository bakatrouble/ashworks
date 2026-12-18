//! Extraction tests over the widget fixture (and inline sources for
//! association edge cases).

use flex_sdk_cli::asdoc::extract_as::extract_source;
use flex_sdk_cli::asdoc::model::{Access, Document, MemberKind, TypeKind};

fn widget_document() -> Document {
    let path = crate::fixture("widget/com/example/Widget.as");
    let src = std::fs::read_to_string(&path).unwrap();
    let program = asc_frontend::parser::parse(&src).unwrap();
    extract_source(&src, &path.display().to_string(), &program)
}

fn package<'a>(doc: &'a Document, name: &str) -> &'a flex_sdk_cli::asdoc::model::PackageDef {
    doc.packages.iter().find(|p| p.name == name).unwrap()
}

fn type_named<'a>(doc: &'a Document, name: &str) -> &'a flex_sdk_cli::asdoc::model::TypeDef {
    doc.packages
        .iter()
        .flat_map(|p| &p.types)
        .find(|t| t.name == name)
        .unwrap()
}

fn member<'a>(
    ty: &'a flex_sdk_cli::asdoc::model::TypeDef,
    name: &str,
) -> &'a flex_sdk_cli::asdoc::model::Member {
    ty.members.iter().find(|m| m.name == name).unwrap()
}

#[test]
fn package_and_class_docs_attach() {
    let doc = widget_document();
    let pkg = package(&doc, "com.example");
    assert_eq!(
        pkg.doc.description,
        "Package-level description for the example package."
    );
    let widget = type_named(&doc, "Widget");
    assert_eq!(widget.doc.description, "A widget thing.");
    assert_eq!(widget.doc.tag("since"), Some("1.0"));
    assert_eq!(widget.doc.tag("see"), Some("com.example.Widgetable"));
}

#[test]
fn type_shape_extends_implements_final() {
    let doc = widget_document();
    let widget = type_named(&doc, "Widget");
    assert_eq!(widget.kind, TypeKind::Class);
    assert_eq!(widget.access, Access::Public);
    assert!(widget.is_final);
    assert_eq!(widget.base.as_deref(), Some("com.example.Base"));
    assert_eq!(widget.interfaces, ["com.example.Widgetable"]);
    assert_eq!(widget.fullname(), "com.example:Widget");

    let iface = type_named(&doc, "Widgetable");
    assert_eq!(iface.kind, TypeKind::Interface);
    assert_eq!(iface.bases, ["com.example.BaseIface"]);
}

#[test]
fn member_access_kinds_and_flags() {
    let doc = widget_document();
    let widget = type_named(&doc, "Widget");

    let title = member(widget, "title");
    assert_eq!(title.kind, MemberKind::Field);
    assert_eq!(title.access, Access::Public);
    assert_eq!(title.ty.as_deref(), Some("String"));
    assert_eq!(title.doc.description, "The title.");

    assert_eq!(member(widget, "plain").access, Access::Internal);
    assert_eq!(member(widget, "secret").access, Access::Private);

    let max = member(widget, "MAX");
    assert!(max.is_static && max.is_const);
    assert_eq!(max.default.as_deref(), Some("1"));

    // Reference drops later bindings; this model keeps both.
    let a = member(widget, "a");
    let b = member(widget, "b");
    assert_eq!(a.doc.description, b.doc.description);
    assert_eq!(b.default.as_deref(), Some("5"));

    let bound = member(widget, "bound");
    assert_eq!(bound.doc.description, "Bound value.");
    assert_eq!(bound.metadata.len(), 1);
    assert_eq!(bound.metadata[0].name, "Bindable");
    assert_eq!(bound.default.as_deref(), Some("\"hello\""));
}

#[test]
fn functions_getters_setters_constructor_params() {
    let doc = widget_document();
    let widget = type_named(&doc, "Widget");

    let ctor = member(widget, "Widget");
    assert_eq!(ctor.kind, MemberKind::Constructor);
    assert_eq!(ctor.ty, None);
    assert_eq!(ctor.params.len(), 2);
    assert_eq!(ctor.params[1].default.as_deref(), Some("5"));
    assert_eq!(
        ctor.doc.param_description("label"),
        Some("the label text".to_string())
    );

    let do_it = member(widget, "doIt");
    assert_eq!(do_it.kind, MemberKind::Method);
    assert_eq!(do_it.ty.as_deref(), Some("int"));
    assert!(do_it.params[2].rest);
    assert_eq!(do_it.params[1].default.as_deref(), Some("\"hi\""));
    assert_eq!(do_it.doc.tag("return"), Some("the total"));

    assert_eq!(member(widget, "helper").access, Access::Protected);
    assert!(member(widget, "sneaky").doc.is_private());
}

#[test]
fn getter_setter_pair_extract() {
    let doc = widget_document();
    let widget = type_named(&doc, "Widget");
    let getter = widget
        .members
        .iter()
        .find(|m| m.name == "label" && m.kind == MemberKind::Getter)
        .unwrap();
    assert_eq!(getter.doc.description, "Label");
    assert_eq!(getter.doc.tag("return"), Some("the shown text"));
    let setter = widget
        .members
        .iter()
        .find(|m| m.name == "label" && m.kind == MemberKind::Setter)
        .unwrap();
    assert_eq!(setter.params[0].name, "v");
}

#[test]
fn interface_member_defaults_public_and_fullname_quirk() {
    let doc = widget_document();
    let iface = type_named(&doc, "Widgetable");
    let render = member(iface, "render");
    assert_eq!(render.access, Access::Public);
    assert_eq!(render.doc.description, "Render it.");
    assert_eq!(
        render.fullname(iface),
        "com.example:Widgetable/com.example:Widgetable:render"
    );
}

#[test]
fn package_level_members_extract() {
    let doc = widget_document();
    let pkg = package(&doc, "com.example");
    let top_func = pkg.members.iter().find(|m| m.name == "topFunc").unwrap();
    assert_eq!(top_func.kind, MemberKind::Method);
    assert_eq!(top_func.doc.description, "Top-level function.");
    let top_var = pkg.members.iter().find(|m| m.name == "topVar").unwrap();
    assert_eq!(top_var.kind, MemberKind::Field);
}

fn extract_inline(src: &str) -> Document {
    let program = asc_frontend::parser::parse(src).unwrap();
    extract_source(src, "inline.as", &program)
}

#[test]
fn stray_doc_comment_inside_body_does_not_attach() {
    let src = "package p { public class C {\n\
        /** Real doc. */ public var a:int;\n\
        public function f():void { /** stray */ var x:int; }\n\
        public var b:int;\n\
        } }";
    let doc = extract_inline(src);
    let c = type_named(&doc, "C");
    assert_eq!(member(c, "a").doc.description, "Real doc.");
    assert_eq!(member(c, "b").doc.description, "");
}

#[test]
fn doc_markers_inside_strings_and_empty_comments_do_not_attach() {
    let src = "package p { public class C {\n\
        /**/ public var a:int;\n\
        public var s:String = \"/** not a doc */\";\n\
        /** Actual. */ public var b:int;\n\
        } }";
    let doc = extract_inline(src);
    let c = type_named(&doc, "C");
    assert_eq!(member(c, "a").doc.description, "");
    assert_eq!(member(c, "b").doc.description, "Actual.");
}

#[test]
fn internal_type_defaults_internal_access() {
    let src = "package p { class Hidden {} }";
    let doc = extract_inline(src);
    let hidden = type_named(&doc, "Hidden");
    assert_eq!(hidden.access, Access::Internal);
    assert!(!hidden.is_public());
}

#[test]
fn extraction_is_deterministic() {
    let first = widget_document();
    let second = widget_document();
    assert_eq!(first, second);
}
