//! Java probe adaptations (as3type slice), message texts only:
//! the `LocalLogger` rendering keys the `CodeFragmentLogAdapter`
//! forwards fragment diagnostics through
//! (`CodeFragmentLogAdapter.java:31-122`, `LocalLogger.java`
//! message bundle `compiler.util.LocalLogger.*`), the
//! `NodeMagic.metaDataOnly` error
//! (`NodeMagic.java:775-799,943`), the flex2 `PropertyText`
//! warning/error texts (`PropertyText.java:148-232`) and the
//! `TranscoderException` texts `EmbedUtil` logs
//! (`EmbedUtil.java:214,228,296-302`). The adapter/logger logic
//! itself (line offset `-1`, column/source dropping, warning and
//! error counting) has no Rust type — recorded as a gap in
//! `docs/workflow/probe-adaptation.md`.

use flex_localization::{format_en, lookup_en};

#[test]
fn local_logger_fragment_message_keys_resolve() {
    // `LocalLogger` report fragments (`compiler_en.properties`
    // `util.LocalLogger.*`): path/line/column/message/source and
    // error-code lines, each with its `${file…}` placeholder.
    assert_eq!(
        format_en(
            "compiler.util.LocalLogger.PathInfo",
            &[("filepath", "Main.mxml")]
        ),
        Some("Path: Main.mxml".to_string())
    );
    assert_eq!(
        format_en("compiler.util.LocalLogger.LineInfo", &[("fileline", "10")]),
        Some("Line: 10".to_string())
    );
    assert_eq!(
        format_en("compiler.util.LocalLogger.ColumnInfo", &[("filecol", "3")]),
        Some("Column: 3".to_string())
    );
    assert_eq!(
        format_en(
            "compiler.util.LocalLogger.MessageInfo",
            &[("filemsg", "boom")]
        ),
        Some("Message: boom".to_string())
    );
    assert_eq!(
        format_en(
            "compiler.util.LocalLogger.SourceInfo",
            &[("filesource", "a.as")]
        ),
        Some("Source: a.as".to_string())
    );
    assert_eq!(
        format_en(
            "compiler.util.LocalLogger.ErrorCodeInfo",
            &[("fileerrorCode", "42")]
        ),
        Some("Error Code: 42".to_string())
    );
    assert_eq!(
        lookup_en("compiler.util.LocalLogger.GeneratedCodeMarker"),
        Some("Generated code (use -keep to save)")
    );
    assert_eq!(
        lookup_en("compiler.util.LocalLogger.StackTraceInfo"),
        Some("stack trace")
    );
    assert_eq!(
        lookup_en("compiler.util.LocalLogger.ErrMsgBug"),
        Some("Flex Compiler Error Reporting Bug")
    );
}

#[test]
fn property_text_and_node_magic_message_keys_resolve() {
    // Flex2 bad-char warning (`OrderedProperties.java` via
    // `PropertyText.removeBadChars`, `PropertyText.java:182-186`):
    // `${string}` is the removed token, `${property}` the whole line.
    assert_eq!(
        format_en(
            "compiler.util.OrderedProperties.RemovedFromProperty",
            &[("string", "\""), ("property", "greeting=a\"b\"c")]
        ),
        Some(
            "'\"' can not be contained in a property and was removed from 'greeting=a\"b\"c'"
                .to_string()
        )
    );
    assert_eq!(
        lookup_en("compiler.i18n.PropertyText.InvalidClassReference"),
        Some(
            "Invalid ClassReference directive in resource bundle.  It must contain a single String parameter."
        )
    );
    // `NodeMagic.metaDataOnly` error class text (`NodeMagic.java:943`).
    assert_eq!(
        lookup_en("compiler.as3.reflect.NodeMagic.OnlyMetadataIsAllowed"),
        Some("Only metadata is allowed.")
    );
}

#[test]
fn transcoder_exception_message_keys_resolve() {
    // The two `EmbedUtil` log sites (`EmbedUtil.java:214,228`) plus
    // the associated-class failure (`AbstractTranscoder.java:206-252`
    // via `TranscoderException.NoAssociatedClass`).
    assert_eq!(
        format_en(
            "compiler.TranscoderException.UnrecognizedExtension",
            &[("source", "missing.zzz")]
        ),
        Some(
            "'missing.zzz' does not have a recognized extension, and a mimeType was not provided"
                .to_string()
        )
    );
    assert_eq!(
        format_en(
            "compiler.TranscoderException.NoMatchingTranscoder",
            &[("mimeType", "application/x-probe")]
        ),
        Some("no transcoder registered for mimeType 'application/x-probe'".to_string())
    );
    assert_eq!(
        format_en(
            "compiler.TranscoderException.NoAssociatedClass",
            &[("transcoder", "flex2.compiler.media.SoundTranscoder"), ("tag", "DefineSound")]
        ),
        Some(
            "no class associated with 'DefineSound' when using flex2.compiler.media.SoundTranscoder"
                .to_string()
        )
    );
}
