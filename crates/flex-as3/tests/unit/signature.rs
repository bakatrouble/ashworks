//! Signature fixtures through the public pass entry points.

use crate::fixtures::signature as sig_fix;
use crate::helpers::types_of;
use flex_as3::ast::render;
use flex_as3::passes::Extension;
use flex_as3::signature::SignatureExtension;

#[test]
fn fixture_signature_compact_and_checksum() {
    let mut p = sig_fix::card();
    let before = render(&p);
    let types = types_of(&p);
    let mut ext = SignatureExtension::default();
    assert!(ext.parse1(&mut p, &types).is_empty());
    // Tree untouched (signature reads, never rewrites).
    assert_eq!(render(&p), before);
    let sig = ext.signatures.get("Card").expect("signature stored");
    assert!(!sig.human_readable);
    // Compact form: class/extends/implements/imports/public members.
    for want in [
        "CCard",
        "Emx.core.UIComponent",
        "mx.core.IUIComponent",
        "Vtitle:String=...",
    ] {
        assert!(sig.text.contains(want), "missing {want} in:\n{}", sig.text);
    }
    // Private members are excluded.
    assert!(!sig.text.contains("_secret"), "{}", sig.text);
    assert_eq!(
        sig.checksum,
        flex_as3::signature::adler32(sig.text.as_bytes())
    );
    println!("--- before ---\n{before}--- sig ---\n{}", sig.text);
}

#[test]
fn fixture_signature_readable_and_file_name() {
    let mut p = sig_fix::card();
    let types = types_of(&p);
    let mut ext = SignatureExtension::new(flex_as3::signature::SignatureConfig {
        keep_signatures: true,
        signature_directory: "generated-signatures".into(),
    });
    assert!(ext.parse1(&mut p, &types).is_empty());
    let sig = ext
        .signatures
        .get("Card")
        .expect("signature stored")
        .clone();
    assert!(sig.human_readable);
    assert!(
        sig.text.contains("class Card extends mx.core.UIComponent"),
        "{}",
        sig.text
    );
    assert_eq!(
        flex_as3::signature::sig_file_name("com.example", "Card"),
        "com_example_Card.sig"
    );
    assert_eq!(flex_as3::signature::sig_file_name("", "Card"), "Card.sig");
    // generate surfaces a recorded write failure as a warning.
    ext.note_write_failure("com_example_Card.sig");
    let diags = ext.generate(&mut p, &types);
    assert_eq!(diags.len(), 1);
    println!("--- sig ---\n{}", sig.text);
}

// ---- Embed ----
