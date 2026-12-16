//! `flex_as3::metadata` scraping/attach (public API only).

use flex_as3::ast::Metadata;
use flex_as3::metadata::{attach_with_source, scrape};

#[test]
fn scrapes_plain_and_arg_forms() {
    let src =
        "[Bindable]\n[Bindable(event=\"change\")]\n[Embed(source=\"a.png\")]\npublic var x:int;";
    let found = scrape(src);
    assert_eq!(found.len(), 3);
    assert_eq!(found[0].meta.id, "Bindable");
    assert!(found[0].meta.args.is_empty());
    assert_eq!(found[1].meta.value("event"), Some("change"));
    assert_eq!(found[2].meta.value("source"), Some("a.png"));
}

#[test]
fn scrapes_positional_and_single_quotes() {
    let src =
        "[HostComponent('spark.components.Button')]\n[Style(name='color', type='uint')]\nvar x;";
    let found = scrape(src);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].meta.positional, vec!["spark.components.Button"]);
    assert_eq!(found[1].meta.value("name"), Some("color"));
    assert_eq!(found[1].meta.value("type"), Some("uint"));
}

#[test]
fn skips_array_brackets_and_unterminated() {
    let src = "var a:Array = [1, 2];\n[Bindable\nvar y;";
    let found = scrape(src);
    // `[1, 2]` is not metadata-shaped (starts with a digit).
    assert!(found.iter().all(|m| m.meta.id != "1"));
}

#[test]
fn attach_assigns_trailing_run_only() {
    let src = "[Bindable]\npublic var a:int = 1;\n[Bindable]\n[Embed(source=\"b.png\")]\npublic var icon:Class;";
    let scraped = scrape(src);
    assert_eq!(scraped.len(), 3);
    let second_var = src.find("public var icon").unwrap();
    let metas = attach_with_source(&scraped, src, second_var);
    assert_eq!(metas.len(), 2);
    assert_eq!(metas[0].id, "Bindable");
    assert_eq!(metas[1].id, "Embed");
    // The first var only sees its own block.
    let first_var = src.find("public var a").unwrap();
    let metas = attach_with_source(&scraped, src, first_var);
    assert_eq!(metas.len(), 1);
}

#[test]
fn attach_stops_at_statement_boundaries() {
    let src = "[Bindable]\npublic var a:int = 1;\npublic var b:int;";
    let scraped = scrape(src);
    let b = src.find("public var b").unwrap();
    let metas = attach_with_source(&scraped, src, b);
    assert!(metas.is_empty(), "{metas:?}");
}

#[test]
fn attach_skips_doc_comments_between_annotation_and_member() {
    // flex-mxml generated shape: `[Bindable]` then a doc comment
    // then the var — the annotation still attaches.
    let src = "[Bindable]\n/**\n * @private\n **/\npublic var ok:int;";
    let scraped = scrape(src);
    let var_at = src.find("public var ok").unwrap();
    let metas = attach_with_source(&scraped, src, var_at);
    assert_eq!(metas.len(), 1);
    assert_eq!(metas[0].id, "Bindable");
    // A statement boundary before the comment still blocks attach.
    let src = "[Bindable]\nvar a:int;\n/** note */\npublic var b:int;";
    let scraped = scrape(src);
    let b = src.find("public var b").unwrap();
    assert!(attach_with_source(&scraped, src, b).is_empty());
}

#[test]
fn scrape_skips_metadata_brackets_in_comments_and_strings() {
    // ADVStyleTestClass.as shape: a comment names `[Style]` before the
    // real `[Style(name=…)]` annotations; the lexer-invisible text must
    // not produce a nameless Style entry.
    let src = "//The possible values: [Style] metadata tag.\n\
               /* [Embed(source=\"x.png\")] */\n\
               [Style(name=\"color\", type=\"uint\")]\n\
               public class C {}\n\
               var s:String = \"[Style]\";";
    let found = scrape(src);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].meta.id, "Style");
    assert_eq!(found[0].meta.value("name"), Some("color"));
}

#[test]
fn metadata_renders_round_trip() {
    let meta = Metadata {
        id: "Bindable".into(),
        args: vec![("event".into(), "change".into())],
        positional: vec![],
    };
    assert_eq!(meta.render(), "[Bindable(event=\"change\")]");
    assert_eq!(Metadata::plain("Transient").render(), "[Transient]");
}
