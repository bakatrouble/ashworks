//! Java probe adaptation for `sweep-exceptions-probe` (message texts
//! only): the probe constructs the long-tail `CompilerMessage`
//! subclasses and drives `getMessage()` with and without a
//! `LocalizationManager` (`ParseError.java`, `StyleConflictException.java`,
//! `UnqualifiedTypeSelector.java`, `ElementTypeNotFound.java`,
//! `VelocityException.java`, `StyleEvaluator.java:104-122`). The Rust
//! port has no `CompilerMessage` hierarchy, so what is asserted is
//! the English text each class resolves to (`compiler_en.properties`),
//! formatted with the probe's field values. The two
//! `TranscoderException` texts are already covered in
//! `probe_as3type.rs` and are not repeated here; the missing
//! hierarchy and the `KeepGeneratedSignatureFileWritingFailed` key
//! are recorded in `docs/workflow/probe-adaptation.md`.

use flex_localization::format_en;

#[test]
fn css_parse_error_and_style_conflict_texts() {
    // `css.ParseError` (`compiler_en.properties`):
    // `compiler.css.ParseError=${message}` — the ctor's `message`
    // field is the whole text (`ParseError.java:29-37`).
    assert_eq!(
        format_en("compiler.css.ParseError", &[("message", "bad css")]),
        Some("bad css".to_string())
    );
    // `css.StyleConflictException` (`StyleConflictException.java:27-49`):
    // `source` is `""` when the `Source` is null (the probe arm), so
    // the message ends after "in ".
    assert_eq!(
        format_en(
            "compiler.css.StyleConflictException",
            &[("style", "color"), ("source", "")]
        ),
        Some("Declaration of style 'color' conflicts with previous declaration in .".to_string())
    );
    assert_eq!(
        format_en(
            "compiler.css.StyleConflictException",
            &[("style", "color"), ("source", "theme.css")]
        ),
        Some(
            "Declaration of style 'color' conflicts with previous declaration in theme.css."
                .to_string()
        )
    );
}

#[test]
fn unqualified_selector_and_element_type_texts() {
    // `css.UnqualifiedTypeSelector` is a warning
    // (`UnqualifiedTypeSelector.java:28-42`): ctor args are
    // `(path, line, type, selector)`; only `type`/`selector` reach
    // the text. Probe: type `Button`, selector `foo`.
    assert_eq!(
        format_en(
            "compiler.css.UnqualifiedTypeSelector",
            &[("type", "Button"), ("selector", "foo")]
        ),
        Some("Type 'Button' in CSS selector 'foo' must be qualified with a namespace.".to_string())
    );
    // `mxml.reflect.ElementTypeNotFound` (`ElementTypeNotFound.java:28-40`).
    assert_eq!(
        format_en(
            "compiler.mxml.reflect.ElementTypeNotFound",
            &[("metadata", "md"), ("elementTypeName", "typeName")]
        ),
        Some("[md(typeName)]: type typeName not found.".to_string())
    );
}

#[test]
fn velocity_exception_texts() {
    // `util.VelocityException.*` (`VelocityException.java:28-63`).
    assert_eq!(
        format_en(
            "compiler.util.VelocityException.TemplateNotFound",
            &[("template", "tmpl.vm")]
        ),
        Some("Unable to load template 'tmpl.vm'.".to_string())
    );
    // `GenerateException(String template, String message)`: the
    // probe passes `("gen failed", "tmpl.vm")`, so the fields land
    // swapped relative to the probe's intent — asserted as written.
    assert_eq!(
        format_en(
            "compiler.util.VelocityException.GenerateException",
            &[("template", "gen failed"), ("message", "tmpl.vm")]
        ),
        Some("Exception while generating from gen failed: tmpl.vm.".to_string())
    );
    assert_eq!(
        format_en(
            "compiler.util.VelocityException.UnableToWriteGeneratedFile",
            &[("fileName", "Out.as"), ("message", "write failed")]
        ),
        Some("Unable to write generated file (Out.as): write failed.".to_string())
    );
}

#[test]
fn style_evaluator_error_texts() {
    // `as3.StyleEvaluator.*` nested errors
    // (`StyleEvaluator.java:104-122`): parameterless ctors, fixed
    // texts. (The Rust `StyleExtension` diagnostics use different
    // wording — recorded as a gap, not asserted here.)
    assert_eq!(
        format_en("compiler.as3.StyleEvaluator.StyleHasMissingName", &[]),
        Some("[Style] metadata has missing 'name'.".to_string())
    );
    assert_eq!(
        format_en("compiler.as3.StyleEvaluator.StyleMustAnnotateAClass", &[]),
        Some("[Style] must annotate a class.".to_string())
    );
}

#[test]
fn managed_on_mxml_component_text() {
    // `ManagedExtensionError` (`ManagedExtensionError.java:38-51`)
    // reports this error for `[Managed]` on an MXML component; the
    // nested message class is parameterless.
    assert_eq!(
        format_en(
            "compiler.as3.managed.ManagedExtensionError.ManagedOnMXMLComponentError",
            &[]
        ),
        Some("[Managed] may not be used on mxml components.".to_string())
    );
}
