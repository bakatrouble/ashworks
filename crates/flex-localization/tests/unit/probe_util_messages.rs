//! Java probe adaptation for the remaining util message texts:
//! `linker-exceptions-probe`, `extension-manager-probe` and
//! `velocity-manager-probe` error constructors, `manifest-parser-probe`
//! error classes, and the `AbstractLogger` level names plus the
//! `ThreadLocalToolkit` locale slot of `logger-probe`.
//!
//! As in `probe_exceptions.rs`, the Rust port has no corresponding
//! exception/logger type hierarchy (see
//! `docs/workflow/probe-adaptation.md`, util slice gaps), so the
//! assertions cover the localized texts each class resolves to,
//! formatted with the field values the probes pass.

use flex_localization::{format_current, format_en, lookup_en, toolkit};

/// One `(key, params, expected)` localization case.
type Params<'a> = &'a [(&'a str, &'a str)];
type Case<'a> = (&'a str, Params<'a>, &'a str);

fn check(cases: &[Case<'_>]) {
    for (key, params, expected) in cases {
        assert_eq!(
            format_en(key, params).as_deref(),
            Some(*expected),
            "{key} with {params:?}"
        );
    }
}

#[test]
fn linker_exception_messages_match_catalog() {
    // Probe ctors: DependencyException("sym") (no bundle key of its own),
    // CircularReferenceException("script"), DuplicateSymbolException("sym"),
    // MultipleDefinitionsException("sym", "loc1", "loc2"),
    // UndefinedSymbolException("sym"),
    // PartialExternsException("script", "sym", "ext"), LinkingFailed(),
    // UnableToWriteLinkReport("report.xml"),
    // UnableToWriteResourceBundleList("bundles.txt").
    check(&[
        (
            "LinkerException.CircularReferenceException",
            &[("script", "script")],
            "Prerequisites of script contain a circular reference.",
        ),
        (
            "LinkerException.DuplicateSymbolException",
            &[("symbol", "sym")],
            "Multiple symbols named 'sym'.",
        ),
        (
            "LinkerException.MultipleDefinitionsException",
            &[
                ("symbol", "sym"),
                ("location1", "loc1"),
                ("location2", "loc2"),
            ],
            "Symbol 'sym' is multiply defined in loc1 and loc2.",
        ),
        (
            "LinkerException.UndefinedSymbolException",
            &[("symbol", "sym")],
            "'sym' is undefined.",
        ),
        (
            "LinkerException.PartialExternsException",
            &[("script", "script"), ("symbol", "sym"), ("external", "ext")],
            "Inconsistant linkage in script - 'ext' is marked as extern, but 'sym' is not.",
        ),
        (
            "LinkerException.LinkingFailed",
            &[],
            "Encountered fatal link errors.",
        ),
        (
            "LinkerException.UnableToWriteLinkReport",
            &[("filename", "report.xml")],
            "Unable to write link report to report.xml.",
        ),
        (
            "LinkerException.UnableToWriteResourceBundleList",
            &[("filename", "bundles.txt")],
            "Unable to resource bundle list to bundles.txt.",
        ),
    ]);
    // The `DependencyException` base carries the `symbol` field its
    // subclasses inherit but has no localized text of its own.
    assert_eq!(lookup_en("LinkerException.DependencyException"), None);
}

#[test]
fn extension_manager_error_messages_match_catalog() {
    // Probe ctors: InvalidExtensionFileError("msg"), FailToInstanciateError("msg"),
    // UnexistentExtensionError("name"),
    // InvalidExtensionKindError(String.class, IMxmlcExtension.class) — the
    // class fields render through `Class.toString()`.
    check(&[
        (
            "extensions.ExtensionManager.InvalidExtensionFileError",
            &[("errorMessage", "msg")],
            "Invalid extension file: 'msg'",
        ),
        (
            "extensions.ExtensionManager.FailToInstanciateError",
            &[("errorMessage", "msg")],
            "Unable to create extension instance: 'msg'",
        ),
        (
            "extensions.ExtensionManager.UnexistentExtensionError",
            &[("extensionClassName", "name")],
            "Extension class 'name' not found.",
        ),
        (
            "extensions.ExtensionManager.InvalidExtensionKindError",
            &[
                ("extensionClass", "class java.lang.String"),
                (
                    "parentClass",
                    "class flex2.compiler.extensions.IMxmlcExtension",
                ),
            ],
            // The bundle line's leading space is properties-file
            // separator whitespace and is stripped on load (both sides).
            "Invalid extension class 'class java.lang.String' it should implement 'class flex2.compiler.extensions.IMxmlcExtension'.",
        ),
    ]);
}

#[test]
fn velocity_manager_error_messages_match_catalog() {
    // Probe ctors: InitializationError("init"), InvocationError("C", "m", "msg"),
    // TemplateReferenceIsNull("$x"), GetMethodNotFound("t.vm", 1, 2, "p", "C"),
    // SetMethodNotFound("t.vm", 1, 2, "p", "C").
    check(&[
        (
            "compiler.util.VelocityManager.InitializationError",
            &[("message", "init")],
            "Exception initializing velocity engine: init",
        ),
        (
            "compiler.util.VelocityManager.InvocationError",
            &[("className", "C"), ("methodName", "m"), ("message", "msg")],
            "Method 'C.m': invocation exception during codegen: msg",
        ),
        (
            "compiler.util.VelocityManager.TemplateReferenceIsNull",
            &[("s", "$x")],
            "Template reference '$x' yields null.",
        ),
        (
            "compiler.util.VelocityManager.GetMethodNotFound",
            &[
                ("template", "t.vm"),
                ("line", "1"),
                ("column", "2"),
                ("identifier", "p"),
                ("className", "C"),
            ],
            "t.vm line 1, column 2: Get method for 'p' not found on C",
        ),
        (
            "compiler.util.VelocityManager.SetMethodNotFound",
            &[
                ("template", "t.vm"),
                ("line", "1"),
                ("column", "2"),
                ("identifier", "p"),
                ("className", "C"),
            ],
            "t.vm line 1, column 2: Set method for 'p' not found on C",
        ),
    ]);
}

#[test]
fn manifest_parser_error_messages_match_catalog() {
    // `ManifestParser.Parser` logs these at the SAX locator line:
    // UndefinedClass (missing class attr), InvalidClassName (class="*"),
    // DuplicateComponentDefinition (addClass false), ManifestError
    // (warning/error/fatalError).
    check(&[
        (
            "compiler.util.ManifestParser.UndefinedClass",
            &[
                ("fileName", "manifest.xml"),
                ("line", "7"),
                ("tag", "NoClass"),
            ],
            "Manifest: Error loading namespace manifest.xml: 7 Component NoClass has undefined class!",
        ),
        (
            "compiler.util.ManifestParser.InvalidClassName",
            &[("fileName", "manifest.xml"), ("line", "7"), ("tag", "Wild")],
            "Manifest: Error loading namespace manifest.xml: 7 Component Wild can not use * as the defined class.",
        ),
        (
            "compiler.util.ManifestParser.DuplicateComponentDefinition",
            &[
                ("fileName", "manifest.xml"),
                ("line", "7"),
                ("tag", "Button"),
            ],
            "Manifest: Error loading namespace manifest.xml: 7 Component Button is defined more than once in this namespace.",
        ),
        (
            "compiler.util.ManifestParser.ManifestError",
            &[
                ("fileName", "manifest.xml"),
                ("line", "7"),
                ("message", "boom"),
            ],
            "Manifest: Error loading namespace manifest.xml: 7 boom",
        ),
    ]);
}

#[test]
fn abstract_logger_level_names_and_toolkit_locale_slot() {
    // `AbstractLogger.init` reads the seven level/keyword names from
    // the catalog (`compiler_en.properties` `util.AbstractLogger.*`),
    // falling back to the English words when the manager is absent.
    check(&[
        ("compiler.util.AbstractLogger.Info", &[], "Info"),
        ("compiler.util.AbstractLogger.Warning", &[], "Warning"),
        ("compiler.util.AbstractLogger.Error", &[], "Error"),
        ("compiler.util.AbstractLogger.col", &[], "col"),
        ("compiler.util.AbstractLogger.Recompile", &[], "Recompile"),
        ("compiler.util.AbstractLogger.Reason", &[], "Reason"),
        ("compiler.util.AbstractLogger.Updated", &[], "Updated"),
    ]);
    // `ThreadLocalToolkit`'s localization slot in Rust form: the
    // thread-local locale normalizes `-` to `_` (Java `Locale`
    // parsing) and `clear` restores the English default.
    toolkit::clear();
    assert_eq!(toolkit::locale(), "en");
    toolkit::set_locale("ja-JP");
    assert_eq!(toolkit::locale(), "ja_JP");
    assert_eq!(
        format_current(
            "LinkerException.UndefinedSymbolException",
            &[("symbol", "sym")]
        ),
        flex_localization::format_locale(
            "ja",
            "LinkerException.UndefinedSymbolException",
            &[("symbol", "sym")],
        ),
    );
    toolkit::clear();
    assert_eq!(toolkit::locale(), "en");
}
