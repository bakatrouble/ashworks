//! FXG text CDATA generation: whitespace preservation and
//! newline chunk splitting.
//!
//! Java's scanner preserves whitespace in every text node
//! (`TextNode extends PreserveWhiteSpaceNode`,
//! `TextNode.java:31`; `FXGSAXScanner.characters` trims only
//! non-`TextNode` parents) and each `characters()` callback
//! becomes its own `CDATANode` push in `generateTextVariable`
//! (`FlexFXG2SWFTranscoder.java:842-847`). The reference (JDK
//! Xerces) reports text split before each newline (line
//! endings normalized first), probed for v1/v2, CDATA
//! sections, and CRLF inputs. The port previously skipped
//! whitespace-only runs outside inline leaves and merged
//! adjacent text.

use flex_media::fxg_text_wrappers;

fn only_wrapper(view: &str, class: &str) -> flex_media::FxgTextWrapper {
    let wrappers = fxg_text_wrappers(view.as_bytes(), "fxg.views", class);
    assert_eq!(wrappers.len(), 1, "wrappers: {wrappers:?}");
    wrappers.into_iter().next().unwrap()
}

fn assert_order(source: &str, needles: &[&str]) {
    let mut at = 0usize;
    for needle in needles {
        let found = source[at..]
            .find(needle)
            .unwrap_or_else(|| panic!("{needle:?} missing after offset {at}:\n{source}"));
        at += found + needle.len();
    }
}

#[test]
fn whitespace_runs_are_preserved_per_container() {
    let view = concat!(
        "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\">",
        "<RichText><content>\n<div>\n<p>\n<span>aa\nbb</span>\n</p>\n</div>\n</content></RichText></Graphic>"
    );
    let wrapper = only_wrapper(view, "xw");
    assert_order(
        &wrapper.source,
        &[
            "textContent.push(\"\\n\");",
            "var divElement1: DivElement = new DivElement();",
            "divContent1.push(\"\\n\");",
            "var paragraphElement: ParagraphElement = new ParagraphElement();",
            "paragraphContent.push(\"\\n\");",
            "var spanElement: SpanElement = new SpanElement();",
            "spanContent.push(\"aa\");",
            "spanContent.push(\"\\nbb\");",
            "spanElement.mxmlChildren = spanContent;",
            "paragraphContent.push(spanElement);",
            "paragraphContent.push(\"\\n\");",
            "paragraphElement.mxmlChildren = paragraphContent;",
            "divContent1.push(paragraphElement);",
            "divContent1.push(\"\\n\");",
            "divElement1.mxmlChildren = divContent1;",
            "textContent.push(divElement1);",
            "textContent.push(\"\\n\");",
            "textElement.content = textContent;",
        ],
    );
}

#[test]
fn crlf_and_cr_normalize_then_split() {
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><RichText><content><div><p><span>aa\r\nbb\rcc</span></p></div></content></RichText></Graphic>";
    let wrapper = only_wrapper(view, "xc");
    assert_order(
        &wrapper.source,
        &[
            "spanContent.push(\"aa\");",
            "spanContent.push(\"\\nbb\");",
            "spanContent.push(\"\\ncc\");",
        ],
    );
    // (No global CR check: generated body lines legitimately
    // end CRLF; the needles above pin CR-free push literals.)
}

#[test]
fn legacy_textgraphic_preserves_whitespace() {
    // v1 dom/text nodes are TextNodes too (reference-probed:
    // pretty-printed TextGraphic pushes whitespace runs).
    let view = concat!(
        "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"1.0\">\n",
        "  <TextGraphic>\n",
        "    <content>\n",
        "      <p>\n",
        "        <span>hi</span>\n",
        "      </p>\n",
        "    </content>\n",
        "  </TextGraphic>\n",
        "</Graphic>"
    );
    let wrapper = only_wrapper(view, "xv");
    assert_order(
        &wrapper.source,
        &[
            "textContent.push(\"\\n      \");",
            "paragraphContent.push(\"\\n        \");",
            "spanContent.push(\"hi\");",
            "paragraphContent.push(spanElement);",
            "paragraphContent.push(\"\\n      \");",
            "textContent.push(paragraphElement);",
            "textContent.push(\"\\n    \");",
        ],
    );
}

#[test]
fn richtext_direct_whitespace_outside_content_is_dropped() {
    // Direct CDATA children of the root (outside <content>):
    // ignorable whitespace is ignored in Java
    // (RichTextNode.java:700-709); content-internal whitespace
    // is preserved.
    let view = concat!(
        "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\">\n",
        "  <RichText>\n",
        "    <content>\n",
        "      <div><p><span>x</span></p></div>\n",
        "    </content>\n",
        "  </RichText>\n",
        "</Graphic>"
    );
    let wrapper = only_wrapper(view, "xo");
    assert_order(
        &wrapper.source,
        &[
            "textContent.push(\"\\n      \");",
            "divContent1.push(paragraphElement);",
            "textContent.push(divElement1);",
        ],
    );
    // Exactly the two content-internal whitespace pushes
    // survive; root-level runs before/after <content> (which
    // would add two more textContent text pushes) are dropped.
    // (Substring needles cannot distinguish them: the inner
    // after-</div> run has the same "\n    " literal.)
    let ws_pushes = wrapper.source.matches("textContent.push(\"\\n").count();
    assert_eq!(
        ws_pushes, 2,
        "root-level whitespace must drop:\n{}",
        wrapper.source
    );
}

#[test]
fn richtext_direct_nonwhitespace_text_outside_content_gates() {
    // Java throws InvalidRichTextContent at parse
    // (RichTextNode.java:712); the port validator does not model
    // placement, so generation gates instead of emitting the
    // text as content.
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><RichText>hello<content><div><p><span>x</span></p></div></content></RichText></Graphic>";
    assert!(fxg_text_wrappers(view.as_bytes(), "fxg.views", "xg").is_empty());
}

#[test]
fn cdata_section_text_splits_at_newlines() {
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><RichText><content><div><p><span><![CDATA[line1\nline2]]></span></p></div></content></RichText></Graphic>";
    let wrapper = only_wrapper(view, "xd");
    assert_order(
        &wrapper.source,
        &[
            "spanContent.push(\"line1\");",
            "spanContent.push(\"\\nline2\");",
        ],
    );
}
