//! Composed attribute bindings with a single `{…}` span plus literal
//! text (`label="Go {who}"`): the reference builds one binding whose
//! source joins the literal run and the span with `+`
//! (`TextParser.parseBindingExpression`, TextParser.java:317-378),
//! never a bare-identifier source.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use flex_mxml::{GenOptions, generate, parse};

fn generate_main(source: &str) -> String {
    let doc = parse(source).unwrap();
    generate(&doc, &GenOptions::new("", "Main")).unwrap().code
}

#[test]
fn single_span_with_literal_prefix_composes() {
    let code = generate_main(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:Declarations><fx:String id=\"who\">world</fx:String></fx:Declarations>\
         <s:Button id=\"b\" label=\"Go {who}\"/>\
         </s:Application>",
    );
    assert!(
        code.contains("\"Go \" + (who)"),
        "literal prefix must compose into the binding source:\n{code}"
    );
    assert!(
        !code.contains("null,\n            null,\n            \"b.label\""),
        "composed source must not take the bare 5-argument form:\n{code}"
    );
}

#[test]
fn single_span_with_literal_suffix_composes() {
    let code = generate_main(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:Declarations><fx:String id=\"who\">world</fx:String></fx:Declarations>\
         <s:Button id=\"b\" label=\"{who} now\"/>\
         </s:Application>",
    );
    assert!(
        code.contains("(who) + \" now\""),
        "literal suffix must compose into the binding source:\n{code}"
    );
}

#[test]
fn composed_source_watcher_ids_skip_no_phantom_call() {
    // The composed `"Go " + (who)` source is an additive
    // expression, not a call: no `FunctionReturnWatcher` id is
    // consumed for it, so `who` keeps watcher id 0 and `title`
    // (first seen in the second binding) takes id 1
    // (`DataBindingFirstPassEvaluator` creation order).
    let doc = parse(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:Script><![CDATA[[Bindable] public var title:String = \"hi\";]]></fx:Script>\
         <fx:Declarations><fx:String id=\"who\">world</fx:String></fx:Declarations>\
         <s:VGroup><s:Button id=\"b\" label=\"Go {who}\"/>\
         <s:Label text=\"{title} {who}\"/></s:VGroup>\
         </s:Application>",
    )
    .unwrap();
    let generated = generate(&doc, &GenOptions::new("", "Main")).unwrap();
    let chains = generated
        .watcher_chains
        .expect("watcher chains for composed sources");
    let who = chains
        .iter()
        .find(|(_, segs)| segs.iter().any(|s| s.starts_with("who@")))
        .expect("who watcher chain");
    assert!(
        who.1.iter().any(|s| s.ends_with(":0")),
        "who must keep watcher id 0: {chains:?}"
    );
    let title = chains
        .iter()
        .find(|(_, segs)| segs.iter().any(|s| s.starts_with("title@")))
        .expect("title watcher chain");
    assert!(
        title.1.iter().any(|s| s.ends_with(":1")),
        "title must take watcher id 1: {chains:?}"
    );
}

#[test]
fn bare_single_span_stays_simple() {
    // No literal text: the source is the bare span, which keeps the
    // 5-argument `Binding(this, null, null, "dest", "source")` form.
    let code = generate_main(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:Declarations><fx:String id=\"who\">world</fx:String></fx:Declarations>\
         <s:Button id=\"b\" label=\"{who}\"/>\
         </s:Application>",
    );
    assert!(
        code.contains("\"who\""),
        "bare span keeps its bare source name:\n{code}"
    );
    assert!(
        !code.contains("\" + (who)") && !code.contains("(who) + \""),
        "bare span must not gain literal composition:\n{code}"
    );
}
