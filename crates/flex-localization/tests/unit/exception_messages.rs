//! `SwcException` message texts (`SwcException.java` nested types +
//! `SwcException_en.properties`): every subtype resolves through the
//! localization catalog with its Java field placeholders substituted.
//! The Rust port carries these messages in error enums
//! (`flex-swc` archive/catalog/digest faults) and in this catalog;
//! the Java-side accessor surface (`getLevel`/`setPath`/…) has no
//! Rust counterpart (recorded in `docs/workflow/probe-adaptation.md`).

use flex_localization::format_en;

#[test]
fn swc_archive_and_catalog_fault_messages() {
    assert_swc_archive_fault_messages();
    assert_swc_catalog_fault_messages();
}

/// Archive-load faults the SWC reader throws today: missing entry,
/// not-a-SWC location, missing catalog, unreadable files
/// (`SwcException.java:184-193,265-274,307-312,471-481`).
fn assert_swc_archive_fault_messages() {
    assert_eq!(
        format_en("SwcException.MissingFile", &[("file", "lib/missing.txt")]),
        Some("could not find lib/missing.txt.".to_string())
    );
    assert_eq!(
        format_en("SwcException.NotASwcFile", &[("location", "libs/bad.swc")]),
        Some("libs/bad.swc is not a SWC file.".to_string())
    );
    assert_eq!(
        format_en("SwcException.CatalogNotFound", &[]),
        Some("could not find catalog.xml within the SWC.".to_string())
    );
    assert_eq!(
        format_en(
            "SwcException.FilesNotRead",
            &[("message", "Negative seek offset")]
        ),
        Some("unable to read files: Negative seek offset".to_string())
    );
}

/// Catalog-writer / reader faults: duplicate script, missing
/// required value, duplicate definition, bad CRC, unknown element,
/// unsupported required feature, and the unsupported-operation stub
/// `SwcFile.toByteArray` throws (`SwcFile.java:121-124`).
fn assert_swc_catalog_fault_messages() {
    assert_eq!(
        format_en(
            "SwcException.ScriptUsedMultipleTimes",
            &[("scriptName", "p/First.as")]
        ),
        Some("the script name p/First.as was used multiple times.".to_string())
    );
    assert_eq!(
        format_en(
            "SwcException.NoElementValueFound",
            &[("name", "className"), ("className", "component")]
        ),
        Some(
            "no value found for required element className in component for catalog.xml"
                .to_string()
        )
    );
    assert_eq!(
        format_en("SwcException.NoElementValue", &[("name", "id")]),
        Some("no value was found for required element id.".to_string())
    );
    assert_eq!(
        format_en(
            "SwcException.DuplicateDefinition",
            &[
                ("definition", "a.Def"),
                ("script", "a/Def.as"),
                ("source", "a/Def2.as"),
            ]
        ),
        Some("definition a.Def can not be in both a/Def.as and a/Def2.as.".to_string())
    );
    assert_eq!(
        format_en(
            "SwcException.BadCRC",
            &[("givenChecksum", "3e803e8"), ("realChecksum", "0")]
        ),
        Some("bad CRC checksum in zip file of 3e803e8 instead of 0".to_string())
    );
    assert_eq!(
        format_en(
            "SwcException.UnknownElementInCatalog",
            &[("element", "frobnicate"), ("section", "libraries")]
        ),
        Some("unknown element frobnicate found in libraries section in catalog.xml.".to_string())
    );
    assert_eq!(
        format_en(
            "SwcException.UnsupportedFeature",
            &[("name", "feature-future")]
        ),
        Some("an unsupported, required feature within a SWC was found: feature-future".to_string())
    );
    assert_eq!(
        format_en(
            "SwcException.UnsupportedOperation",
            &[
                ("operation", "toByteArray()"),
                ("className", "flex2.compiler.swc.SwcFile")
            ]
        ),
        Some("toByteArray() not supported in flex2.compiler.swc.SwcFile".to_string())
    );
}

/// Source-resolution faults (`SwcAPI.setupClasses` /
/// `setupNamespaceComponents`, `SwcAPI.java:124-135,190-201`): the
/// file-form miss (`CouldNotFindFileSource`, `.as`/`.mxml` input)
/// carries the extra sentence the class-form miss lacks.
#[test]
fn swc_source_resolution_messages() {
    assert_eq!(
        format_en(
            "SwcException.NoSourceForClass",
            &[("className", "p.q.Missing"), ("nsTarget", "uri:test")]
        ),
        Some("could not find source for class p.q.Missing in namespace uri:test.".to_string())
    );
    assert_eq!(
        format_en(
            "SwcException.CouldNotFindSource",
            &[("className", "no.such.Class")]
        ),
        Some("could not find source for class no.such.Class.".to_string())
    );
    assert_eq!(
        format_en(
            "SwcException.CouldNotFindFileSource",
            &[("className", "missing.as")]
        ),
        Some(
            "could not find source for class missing.as.  A class name should be given and not the file location."
                .to_string()
        )
    );
}

/// 1.0-library warning texts (`CatalogWriter.java:230-236,276-282`
/// logs these when metadata/digests are suppressed for a 1.0 SWC)
/// and the `AbcCompiler` error texts (`AbcCompiler.java:625-643`).
#[test]
fn swc_version_warnings_and_abc_error_messages() {
    let metadata = format_en("SwcException.MetadataNotWritten", &[]).expect("metadata warning");
    assert_eq!(
        metadata.trim_end(),
        "A 2.0.1 compatibile SWC does not support metadata names. Use the keep-as3-metadata option when compiling an application to preserve any required metadata."
    );
    let digests = format_en("SwcException.DigestsNotWritten", &[]).expect("digests warning");
    assert_eq!(
        digests.trim_end(),
        "A 2.0.1 compatibile SWC does not support digests. This swc may not be used with the -runtime-shared-library-path option."
    );
    assert_eq!(
        format_en("compiler.abc.AbcCompiler.NoBytecodeIsAvailable", &[]),
        Some("No bytecode is available.".to_string())
    );
    assert_eq!(
        format_en("compiler.abc.AbcCompiler.BytecodeDecodingFailed", &[]),
        Some("abc bytecode decoding failed.".to_string())
    );
}
