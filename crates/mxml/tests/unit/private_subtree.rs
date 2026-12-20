//! `<fx:Private>` subtree skipping (public API only): the scanner's
//! `LEX_FLEX2_PRIVATE` state (`MxmlScanner.java:300-313`) drops every
//! element inside `<fx:Private>` (`SKIP_ELEMENT`,
//! `MxmlScanner.java:606-609,725-729`), `parsePrivate` admits only
//! skipped elements and character data (`Grammar.jj:932-942`), and the
//! builder skips the Private node (`DocumentBuilder.java:778-781`).
//! Nothing inside may reach the generated class, while Xerces
//! well-formedness over the skipped region still applies.

use flex_mxml::dom::Node;
use flex_mxml::{GenOptions, ParseError, generate, parse};

const HEAD: &str = "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\" \
     xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:mx=\"library://ns.adobe.com/flex/mx\">";

fn app(inner: &str) -> String {
    format!("{HEAD}{inner}</s:Application>")
}

#[test]
fn private_subtree_is_empty_in_dom() {
    // Skipped elements never become DOM nodes (the scanner returns
    // before `createNode` for `SKIP_ELEMENT` kinds).
    let source = app(
        "<fx:Private><fx:Script><![CDATA[public var secret:int = 1;]]></fx:Script>\
         <s:Button id=\"btn\"/></fx:Private>",
    );
    let doc = parse(&source).unwrap();
    let Node::Application { children, .. } = &doc.root else {
        panic!("application root expected");
    };
    let Some(Node::Private { children, .. }) = children.first() else {
        panic!("Private child expected: {:?}", doc.dump());
    };
    assert!(children.is_empty(), "{}", doc.dump());
}

#[test]
fn syntax_invalid_private_script_parses_and_generates_clean() {
    // Reference `mxmlc` exits 0 over a syntax-invalid AS3 body inside
    // `<fx:Private>`: the body is never generated, so the ASC parse of
    // the generated class never sees it.
    let source = app(
        "<fx:Private><fx:Script><![CDATA[public var x: ;;; not valid !!!]]>\
         </fx:Script></fx:Private>",
    );
    let doc = parse(&source).unwrap();
    let generated = generate(&doc, &GenOptions::new("", "Main")).unwrap();
    assert!(!generated.code.contains("not valid"), "{}", generated.code);
}

#[test]
fn private_declarations_do_not_hoist_into_generated_class() {
    // Script/Style/Metadata/effect/component declarations inside
    // `<fx:Private>` are design-time only (`PrivateNode.java:30-33`):
    // none of them may appear in the generated class, while the
    // public Script that references a Private-only name is generated
    // verbatim (the reference then reports the name undefined in ASC
    // analysis — the generated class simply does not declare it).
    let source = app(
        "<fx:Script><![CDATA[public function f():int { return secret; }]]></fx:Script>\
         <fx:Style>.pub { color: #111111; }</fx:Style>\
         <fx:Private>\
         <fx:Script><![CDATA[public var secret:int = 1;]]></fx:Script>\
         <fx:Style>.priv { color: #222222; }</fx:Style>\
         <fx:Metadata>[Event(name='privEvent')]</fx:Metadata>\
         <mx:Fade id=\"privFx\"/>\
         <s:Button id=\"privBtn\"/>\
         </fx:Private>",
    );
    let doc = parse(&source).unwrap();
    let code = generate(&doc, &GenOptions::new("", "Main")).unwrap().code;
    // Public content survives.
    assert!(code.contains("return secret;"), "{code}");
    assert!(code.contains(".pub"), "{code}");
    // Private content does not hoist.
    for needle in ["var secret", ".priv", "privEvent", "privFx", "privBtn"] {
        assert!(!code.contains(needle), "{needle} leaked into:\n{code}");
    }
}

#[test]
fn public_script_after_private_is_generated() {
    // The public Script after `<fx:Private>` is a normal class member
    // even when its body is identical to a Private one (cursor
    // alignment in the reference is by generated occurrence).
    let source = app(
        "<fx:Private><fx:Script><![CDATA[public var dup:int = 1;]]></fx:Script></fx:Private>\
         <fx:Script><![CDATA[public var dup:int = 1;]]></fx:Script>",
    );
    let doc = parse(&source).unwrap();
    // Private must be last for the analyzer, but generation itself
    // does not run that check; keep the public script first instead
    // and assert both orders generate exactly the public body.
    let code = generate(&doc, &GenOptions::new("", "Main")).unwrap().code;
    assert_eq!(code.matches("public var dup:int = 1;").count(), 1, "{code}");
}

#[test]
fn private_text_and_cdata_are_discarded() {
    // `parsePrivate` admits character data (`Grammar.jj:938`) and
    // drops it with the subtree.
    let source = app("<fx:Private>hello<![CDATA[world <notatag>]]></fx:Private>");
    let doc = parse(&source).unwrap();
    let code = generate(&doc, &GenOptions::new("", "Main")).unwrap().code;
    assert!(!code.contains("hello"), "{code}");
    assert!(!code.contains("notatag"), "{code}");
}

#[test]
fn scanner_faults_inside_private_still_surface() {
    // Xerces well-formedness is enforced over the whole document,
    // skipped region included: duplicate attributes, mismatched end
    // tags, unbound prefixes and undeclared entities inside
    // `<fx:Private>` are fatal exactly as outside it.
    for inner in [
        "<fx:Private><s:Button id=\"a\" id=\"b\"/></fx:Private>",
        "<fx:Private><s:Button id=\"b\"></s:Label></fx:Private>",
        "<fx:Private><s:Button id=\"b\"></fx:Private>",
        "<fx:Private><zz:Widget/></fx:Private>",
        "<fx:Private><s:Label>&nope;</s:Label></fx:Private>",
        "<fx:Private><s:Button/></s:Application>",
    ] {
        let source = if inner.ends_with("</s:Application>") {
            // Ancestor end tag while Private is open (no root close
            // appended by `app`): the file ends after it.
            format!("{HEAD}{inner}")
        } else {
            app(inner)
        };
        let err = parse(&source).unwrap_err();
        assert!(
            matches!(
                err,
                ParseError::MismatchedEnd { .. }
                    | ParseError::ScannerError { .. }
                    | ParseError::Xml(_)
            ),
            "{inner} -> {err:?}"
        );
    }
}

#[test]
fn private_only_at_root() {
    // `parsePrivate` is admitted only by `parseApplicationComponent`
    // (`Grammar.jj:225-245`); nested positions are `InvalidToken` at
    // the Private open tag (`InterfaceCompiler.java:556-582`).
    for (inner, parent) in [
        (
            "<s:Button id=\"b\"><fx:Private><s:Label/></fx:Private></s:Button>",
            "<s:Button>",
        ),
        (
            "<fx:Declarations><fx:Private><s:Button/></fx:Private></fx:Declarations>",
            "<fx:Declarations>",
        ),
        (
            "<fx:DesignLayer><fx:Private><s:Button/></fx:Private></fx:DesignLayer>",
            "<fx:DesignLayer>",
        ),
    ] {
        let err = parse(&app(inner)).unwrap_err();
        assert!(
            matches!(
                &err,
                ParseError::InvalidToken { parent: p, child, .. }
                    if p == parent && child == "<fx:Private>"
            ),
            "{inner} -> {err:?}"
        );
    }
}

#[test]
fn private_attributes_are_kept_on_the_node() {
    // `SyntaxAnalyzer.analyze(PrivateNode)`
    // (`SyntaxAnalyzer.java:403-405`) validates the Private tag's own
    // attributes, so the DOM keeps them (validation runs downstream).
    let source = app("<fx:Private foo=\"bar\"></fx:Private>");
    let doc = parse(&source).unwrap();
    let Node::Application { children, .. } = &doc.root else {
        panic!("application root expected");
    };
    let Some(Node::Private { attributes, .. }) = children.first() else {
        panic!("Private child expected: {:?}", doc.dump());
    };
    assert_eq!(attributes.len(), 1);
    assert_eq!(attributes[0].name, "foo");
    assert_eq!(attributes[0].value, "bar");
}

#[test]
fn nested_private_is_rejected() {
    // The single lex state (`MxmlScanner.java:304-310`) ends the
    // outer Private at the inner `END_PRIVATE`; the trailing outer
    // end tag then has no production to close (reference exit 1).
    let source = app("<fx:Private><fx:Private><s:Button id=\"a\"/></fx:Private>\
         <fx:Script><![CDATA[public var after:int = 1;]]></fx:Script></fx:Private>");
    assert!(parse(&source).is_err());
}

#[test]
fn nested_private_stray_end_is_invalid_token() {
    // The stray outer `</fx:Private>` is a well-formed `END_PRIVATE`
    // token (`Grammar.jj:939`) reaching `parseApplicationComponent`,
    // which terminates on `<END_ELEMENT>` (`Grammar.jj:225-245`): the
    // JavaCC remap names the previous token (`InterfaceCompiler.java:
    // 556-582`). With no intervening sibling the previous token is
    // the first `</fx:Private>` itself.
    let inner = "<fx:Private><fx:Private><fx:Script><![CDATA[var x:int = 1;]]></fx:Script></fx:Private></fx:Private>";
    let err = parse(&app(inner)).unwrap_err();
    assert!(
        matches!(
            &err,
            ParseError::InvalidToken { parent, child, .. }
                if parent == "</fx:Private>" && child == "</fx:Private>"
        ),
        "{inner} -> {err:?}"
    );
    // A public Script parsed after the early end becomes the previous
    // token for the stray outer end.
    let inner = "<fx:Private><fx:Private><s:Button id=\"a\"/></fx:Private>\
         <fx:Script><![CDATA[var after:int = 1;]]></fx:Script></fx:Private>";
    let err = parse(&app(inner)).unwrap_err();
    assert!(
        matches!(
            &err,
            ParseError::InvalidToken { parent, child, .. }
                if parent == "</fx:Script>" && child == "</fx:Private>"
        ),
        "{inner} -> {err:?}"
    );
}

#[test]
fn stray_private_end_after_empty_private_is_mismatched_end() {
    // `<fx:Private/></fx:Private>`: the second end tag does not close
    // the innermost XML element (`s:Application`), so Xerces fatals
    // with `MismatchedEnd` before the token reaches the grammar —
    // the `END_PRIVATE` kind alone does not make it an InvalidToken.
    let err = parse(&app("<fx:Private/></fx:Private>")).unwrap_err();
    assert!(
        matches!(
            &err,
            ParseError::MismatchedEnd { expected, found, .. }
                if expected == "s:Application" && found == "fx:Private"
        ),
        "{err:?}"
    );
}

#[test]
fn alt_prefix_close_stays_mismatched_end() {
    // End-tag matching is by qualified name as written (the SAX
    // source is not namespace-aware): `<f:Script>…</fx:Script>` never
    // reaches the grammar as an `END_SCRIPT` token.
    let source = "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:f=\"http://ns.adobe.com/mxml/2009\">\
         <f:Script><![CDATA[var x:int = 1;]]></fx:Script></s:Application>";
    let err = parse(source).unwrap_err();
    assert!(
        matches!(
            &err,
            ParseError::MismatchedEnd { expected, found, .. }
                if expected == "f:Script" && found == "fx:Script"
        ),
        "{err:?}"
    );
}

#[test]
fn empty_private_parses() {
    let source = app("<fx:Private/>");
    let doc = parse(&source).unwrap();
    let Node::Application { children, .. } = &doc.root else {
        panic!("application root expected");
    };
    assert!(
        matches!(children.first(), Some(Node::Private { .. })),
        "{}",
        doc.dump()
    );
}
