//! Java probe adaptation for `config-exceptions-probe`: the probe
//! instantiates every nested `ConfigurationException` class and
//! drives `getMessage()` with and without a `LocalizationManager`.
//! The Rust port has no `ConfigurationException` type hierarchy
//! (see `docs/workflow/probe-adaptation.md`, util slice gaps), so
//! what can be asserted at behavior level is the localized text
//! each class resolves to — the English templates in
//! `ConfigurationException_en.properties` — formatted with the same
//! field values the probe passes (`var`, `p`, `2`/`1`, …).

use flex_localization::{format_en, lookup_en};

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
fn config_exception_argument_token_and_type_messages() {
    // Probe ctors: AmbiguousParse("default", var, …),
    // Token(id, "token", var, …) (subkeys below), IncorrectArgumentCount(2, 1, …),
    // TypeMismatch("Boolean", "bad", …), OtherThrowable(Exception("x"), …).
    check(&[
        (
            "ConfigurationException.AmbiguousParse",
            &[("var", "var"), ("defaultvar", "default")],
            "ambiguous argument list; unable to determine where 'var' parameters end, and default 'default' parameters begin.  Use '--' to terminate the parameter list, or perhaps use the '-var=val[,val]+' syntax instead.",
        ),
        (
            "ConfigurationException.Token.MissingDelimiter",
            &[("var", "var")],
            "\"configuration variable 'var' contains token sequence without closing '}'",
        ),
        (
            "ConfigurationException.Token.MultipleValues",
            &[("var", "var"), ("token", "token")],
            "configuration variable 'var' cannot use token 'token' because it resolves to multiple values",
        ),
        (
            "ConfigurationException.Token.UnknownToken",
            &[("var", "var"), ("token", "token")],
            "configuration variable 'var' value contains unknown token 'token'",
        ),
        (
            "ConfigurationException.Token.RecursionLimit",
            &[("var", "var")],
            "configuration variable 'var' value contains too many levels of recursive token indirection",
        ),
        (
            "ConfigurationException.Token.InsufficientArgs",
            &[("token", "token")],
            "no value provided for token 'token'",
        ),
        (
            "ConfigurationException.IncorrectArgumentCount",
            &[("var", "var"), ("expected", "2"), ("passed", "1")],
            "configuration variable 'var' expected 2 argument(s), got 1",
        ),
        (
            "ConfigurationException.TypeMismatch.Boolean",
            &[("var", "var"), ("value", "bad")],
            "configuration variable 'var' requires 'true' or 'false', got 'bad'",
        ),
        (
            "ConfigurationException.TypeMismatch.Integer",
            &[("var", "var"), ("value", "bad")],
            "configuration variable 'var' requires an integer, got 'bad'",
        ),
        (
            "ConfigurationException.TypeMismatch.Long",
            &[("var", "var"), ("value", "bad")],
            "configuration variable 'var' requires a long, got 'bad'",
        ),
        (
            "ConfigurationException.OtherThrowable",
            &[("var", "var"), ("throwable", "java.lang.Exception: x")],
            "exception 'java.lang.Exception: x' while setting variable 'var'",
        ),
        (
            "ConfigurationException.MissingArgument",
            &[("var", "var"), ("argument", "arg")],
            "configuration variable 'var' requires a value for 'arg'",
        ),
        (
            "ConfigurationException.UnexpectedArgument",
            &[
                ("var", "var"),
                ("expected", "expected"),
                ("argument", "arg"),
            ],
            "configuration variable 'var' expected 'expected', got 'arg'",
        ),
    ]);
}

#[test]
fn config_exception_element_and_path_messages() {
    // Probe ctors: UnexpectedElement("found", …), IncorrectElement("expected", "found", …),
    // IOError/ConfigurationIOError/CannotOpen/NotDirectory/NotAFile/NotADirectory/
    // FileTooBig/DirectoryNotEmpty/RedundantFile("p", …).
    check(&[
        (
            "ConfigurationException.UnexpectedElement",
            &[("found", "found")],
            "unexpected element 'found'",
        ),
        (
            "ConfigurationException.IncorrectElement",
            &[("expected", "expected"), ("found", "found")],
            "unexpected element 'found', expected 'expected'",
        ),
        (
            "ConfigurationException.UnexpectedCDATA",
            &[],
            "unexpected CDATA",
        ),
        (
            "ConfigurationException.IOError",
            &[("path", "p")],
            "unable to open 'p'",
        ),
        (
            "ConfigurationException.CannotOpen",
            &[("path", "p")],
            "unable to open 'p'",
        ),
        (
            "ConfigurationException.ConfigurationIOError",
            &[("path", "p"), ("var", "var")],
            "could not open 'p' while processing configuration variable 'var' ",
        ),
        (
            "ConfigurationException.NotDirectory",
            &[("path", "p")],
            "'p' is not a directory",
        ),
        (
            "ConfigurationException.NotAFile",
            &[("path", "p")],
            "'p' is not a file",
        ),
        (
            "ConfigurationException.NotADirectory",
            &[("path", "p")],
            "'p' exists but is not a directory",
        ),
        (
            "ConfigurationException.FileTooBig",
            &[("path", "p")],
            "'p' is too big to be processed. The maximum file size is 2 GB. ",
        ),
        (
            "ConfigurationException.DirectoryNotEmpty",
            &[("path", "p")],
            "directory 'p' is not empty\"",
        ),
        (
            "ConfigurationException.RedundantFile",
            &[("path", "p")],
            "a file with the name 'p' was specified more than once",
        ),
    ]);
}

#[test]
fn config_exception_variable_requirement_messages() {
    // Probe ctors: UnknownVariable/IllegalMultipleSet/UnexpectedDefaults/
    // InterspersedDefaults/BadAppendValue/
    // VariableMissingRequirement("req")/MissingRequirement("req")/
    // BadVersion("4.0")/BadDefinition("arg").
    check(&[
        (
            "ConfigurationException.UnknownVariable",
            &[("var", "var")],
            "unknown configuration variable 'var'",
        ),
        (
            "ConfigurationException.IllegalMultipleSet",
            &[("var", "var")],
            "configuration variable 'var' must only be set once",
        ),
        (
            "ConfigurationException.UnexpectedDefaults",
            &[("var", "var")],
            "no default arguments are expected",
        ),
        (
            "ConfigurationException.InterspersedDefaults",
            &[("var", "var")],
            "default arguments may not be interspersed with other options",
        ),
        (
            "ConfigurationException.BadAppendValue",
            &[("var", "var")],
            "'append' value must be 'true' or 'false'",
        ),
        (
            "ConfigurationException.VariableMissingRequirement",
            &[("var", "var"), ("required", "req")],
            "configuration variable 'req' was not set, required by 'var'",
        ),
        (
            "ConfigurationException.MissingRequirement",
            &[("required", "req")],
            "configuration variable 'req' was not set",
        ),
        (
            "ConfigurationException.BadVersion",
            &[("version", "4.0"), ("var", "var")],
            "Invalid version specified, '4.0'",
        ),
        (
            "ConfigurationException.BadDefinition",
            &[("var", "var"), ("argument", "arg")],
            "configuration variable 'var' must be of the form 'NAMESPACE::name,value', got 'arg'",
        ),
    ]);
}

#[test]
fn config_exception_frame_and_target_messages() {
    // Probe ctors: BadFrameParameters/GreaterThanZero/MustSpecifyTarget/
    // NoSwcInputs/OnlyOneSource/CouldNotCreateConfig/BadMetadataCombo/
    // IllegalDimensions(1, 2)/UnknownNamespace("ns").
    check(&[
        (
            "ConfigurationException.BadFrameParameters",
            &[("var", "var")],
            "'var' must have a label and at least one classname specified",
        ),
        (
            "ConfigurationException.GreaterThanZero",
            &[("var", "var")],
            "'var' must be greater than zero\"",
        ),
        (
            "ConfigurationException.MustSpecifyTarget",
            &[("var", "var")],
            "a target file must be specified",
        ),
        (
            "ConfigurationException.NoSwcInputs",
            &[("var", "var")],
            "nothing was specified to be included in the library",
        ),
        (
            "ConfigurationException.OnlyOneSource",
            &[("var", "var")],
            "only one source is allowed in the filespec",
        ),
        (
            "ConfigurationException.CouldNotCreateConfig",
            &[("var", "var")],
            "could not instantiate configuration",
        ),
        (
            "ConfigurationException.BadMetadataCombo",
            &[("var", "var")],
            "please specify only 'metadata' or 'raw-metadata', but not both",
        ),
        (
            "ConfigurationException.IllegalDimensions",
            &[("var", "var"), ("width", "1"), ("height", "2")],
            "variable var specifies illegal dimensions '1,2'",
        ),
        (
            "ConfigurationException.UnknownNamespace",
            &[("var", "var"), ("namespace", "ns")],
            "unknown namespace 'ns'",
        ),
    ]);
}

#[test]
fn config_exception_misc_messages() {
    // Probe ctors: ObsoleteVariable("replacement")/NoASDocInputs/
    // BadExcludeDependencies/NamespaceMissingManifest/
    // ToolsLocaleNotAvailable/MissingIncludeClasses/
    // SwcDoesNotHaveRslData("swc")/BadApplicationDomainValue("swc", "arg").
    check(&[
        (
            "ConfigurationException.ObsoleteVariable",
            &[("var", "var"), ("replacement", "replacement")],
            "'var' has been removed; please use 'replacement'",
        ),
        (
            "ConfigurationException.NoASDocInputs",
            &[],
            "must specify doc-sources, doc-classes, or doc-namespaces.",
        ),
        (
            "ConfigurationException.BadExcludeDependencies",
            &[],
            "exclude-dependencies can not be used with doc-sources.",
        ),
        (
            "ConfigurationException.NamespaceMissingManifest",
            &[("var", "var")],
            "the 'namespace' configuration variable requires at least one manifest file to be specified",
        ),
        (
            "ConfigurationException.ToolsLocaleNotAvailable",
            &[("var", "var")],
            "the tools locale, 'var', is not available.",
        ),
        (
            "ConfigurationException.MissingIncludeClasses",
            &[],
            "when using -include-inheritance-dependencies-only classes must be specified using -include-classes.",
        ),
        (
            "ConfigurationException.SwcDoesNotHaveRslData",
            &[("var", "var"), ("swcPath", "swc")],
            "swc was used in the var option without being configured in the runtime-shared-library-path option.",
        ),
        (
            "ConfigurationException.BadApplicationDomainValue",
            &[("var", "var"), ("argument", "arg"), ("swcPath", "swc")],
            "configuration variable var must be one of the following: 'current', 'default', 'parent', or 'top-level', got 'arg'. The value was specified for library swc.",
        ),
    ]);
    // The plain `BadValue`/`Token` base classes have no bundle entry of
    // their own (only the `TypeMismatch.*`/`Token.*` subkeys above), so
    // the reference `getLocalizedTextString` yields null for them and
    // `ConsoleLogger.log` falls back to the class name.
    assert_eq!(lookup_en("ConfigurationException.BadValue"), None);
    assert_eq!(lookup_en("ConfigurationException.Token"), None);
}
