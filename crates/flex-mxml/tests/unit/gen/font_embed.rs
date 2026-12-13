//! `@font-face` embed params with an absolute document path
//! (public API only): the reference's full param set, hash-suffixed
//! mangled name, instance var, and no document `registerFont`.

use flex_mxml::{GenOptions, generate, parse};

#[test]
fn url_font_face_full_params_and_suffix() {
    let doc = parse(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\n\
         <fx:Style>\n\
         @font-face { src: url(\"f.ttf\"); fontFamily: \"MfFace\"; }\n\
         </fx:Style><s:Label text=\"hi\"/></s:Application>",
    )
    .unwrap();
    let opts = GenOptions::new("", "Main").with_embed_base("/tmp/x/Main.mxml");
    let out = generate(&doc, &opts).expect("font-face doc must generate");
    assert!(
        out.code.contains(
            "[Embed(_file='/tmp/x/Main.mxml', fontName='MfFace', original='f.ttf', \
             _resolvedSource='/tmp/x/f.ttf', mimeType='application/x-font', \
             source='/tmp/x/f.ttf', _line='3')]"
        ),
        "{}",
        out.code
    );
    assert!(
        out.code
            .contains("private var _embed__font_MfFace_medium_normal_2058046872:Class;"),
        "{}",
        out.code
    );
    assert!(!out.code.contains("registerFont"), "{}", out.code);
    assert!(!out.code.contains("flash.text.Font"), "{}", out.code);
}

#[test]
fn local_font_face_full_params_and_suffix() {
    let doc = parse(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\n\
         <fx:Style>\n\
         @font-face { src: local(\"Arial\"); fontFamily: \"LocFace\"; }\n\
         </fx:Style><s:Label text=\"hi\"/></s:Application>",
    )
    .unwrap();
    let opts = GenOptions::new("", "Main").with_embed_base("/tmp/x/Main.mxml");
    let out = generate(&doc, &opts).expect("local font-face doc must generate");
    assert!(
        out.code.contains(
            "[Embed(_file='/tmp/x/Main.mxml', fontName='LocFace', systemFont='Arial', \
             mimeType='application/x-font', _line='3')]"
        ),
        "{}",
        out.code
    );
    assert!(
        out.code
            .contains("private var _embed__font_LocFace_medium_normal_1765999893:Class;"),
        "{}",
        out.code
    );
}

#[test]
fn pathless_font_face_keeps_legacy_reduced_params() {
    let doc = parse(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\n\
         <fx:Style>\n\
         @font-face { src: url(\"f.ttf\"); fontFamily: \"MfFace\"; }\n\
         </fx:Style><s:Label text=\"hi\"/></s:Application>",
    )
    .unwrap();
    let out = generate(&doc, &GenOptions::new("", "Main"))
        .expect("path-less font-face doc must generate");
    assert!(
        out.code
            .contains("private static var _embed__font_MfFace_medium_normal:Class;"),
        "{}",
        out.code
    );
    assert!(!out.code.contains("registerFont"), "{}", out.code);
}
