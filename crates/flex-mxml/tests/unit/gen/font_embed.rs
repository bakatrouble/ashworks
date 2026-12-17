//! `@font-face` embed params with an absolute document path
//! (public API only): the reference's full param set, hash-suffixed
//! mangled name, instance var, and no document `registerFont`.

use flex_mxml::{GenOptions, generate, parse};

#[test]
fn font_face_full_params_and_suffix_for_url_and_local_sources() {
    // Both source kinds carry the full param set and the hash
    // suffix; the `url(...)` row additionally resolves against the
    // embed base and pins no document `registerFont` /
    // `flash.text.Font` (the `local(...)` row pins only its
    // Embed/var pair, as before).
    for (src, family, embed, var, pins_no_registration) in [
        (
            "url(\"f.ttf\")",
            "MfFace",
            "[Embed(_file='/tmp/x/Main.mxml', fontName='MfFace', original='f.ttf', \
             _resolvedSource='/tmp/x/f.ttf', mimeType='application/x-font', \
             source='/tmp/x/f.ttf', _line='3')]",
            "private var _embed__font_MfFace_medium_normal_4085149190: Class;",
            true,
        ),
        (
            "local(\"Arial\")",
            "LocFace",
            "[Embed(_file='/tmp/x/Main.mxml', fontName='LocFace', systemFont='Arial', \
             mimeType='application/x-font', _line='3')]",
            "private var _embed__font_LocFace_medium_normal_2018479905: Class;",
            false,
        ),
    ] {
        let doc = parse(&format!(
            "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
             xmlns:s=\"library://ns.adobe.com/flex/spark\">\n\
             <fx:Style>\n\
             @font-face {{ src: {src}; fontFamily: \"{family}\"; }}\n\
             </fx:Style><s:Label text=\"hi\"/></s:Application>"
        ))
        .unwrap();
        let opts = GenOptions::new("", "Main").with_embed_base("/tmp/x/Main.mxml");
        let out = generate(&doc, &opts).expect("font-face doc must generate");
        assert!(out.code.contains(embed), "{}", out.code);
        assert!(out.code.contains(var), "{}", out.code);
        if pins_no_registration {
            assert!(!out.code.contains("registerFont"), "{}", out.code);
            assert!(!out.code.contains("flash.text.Font"), "{}", out.code);
        }
    }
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
            .contains("private static var _embed__font_MfFace_medium_normal: Class;"),
        "{}",
        out.code
    );
    assert!(!out.code.contains("registerFont"), "{}", out.code);
}
