//! `CssAdapter::parse1` split (slice 12, rung a):
//! `parse1_prepare_with` is catalog-free (charset/check
//! diagnostics, stylesheet parse, style-defs, imports,
//! definition, framework deps) and returns the parsed
//! sheet as the two-phase payload; `parse1_tail_with`
//! holds the only catalog read (qualified-type check,
//! diagnostics-only — it adds no dependencies, so running
//! it after the prepare-side framework deps preserves
//! serial diagnostic/dependency order). The trait
//! `parse1` composes prepare+tail (serial/batch paths
//! unchanged); the tail reloads the source text for the
//! check, as `parse2` does elsewhere.

use super::CssAdapter;
use super::css::charset_error;
use super::{embed, fail, file_stem};
use ash_css::CheckLevel;
use ash_prelink::diag::{DiagnosticBlock, push_blocks};
use ash_resolve::{CompilationUnit, CompileError, ReportedCode, Source, Stage};

impl CssAdapter {
    /// Catalog-free parse1 half; returns the parsed sheet.
    pub(super) fn parse1_prepare_with(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
    ) -> Result<ash_css::StyleSheet, CompileError> {
        let text = source
            .load_text()
            .map_err(|message| fail(source, Stage::Parse1, message))?;
        let path = embed::display_path(source);
        // `@charset` encoding check first (aborts before any other parse,
        // with no `Error parsing stylesheet` follow-up).
        if let Some(message) = charset_error(&text, &path) {
            return Err(embed::css_diagnostics_error(
                source,
                &[DiagnosticBlock::pathless_error(&message).with_code(ReportedCode::Css)],
                1,
            ));
        }
        let check = ash_css::check_stylesheet(&text, false, 0);
        let lines: Vec<&str> = text.lines().collect();
        // File-order blocks; the abort path prints warnings too (reference
        // interleaves them with errors), the success path keeps warnings
        // as unit diagnostics.
        let mut ordered: Vec<DiagnosticBlock> = Vec::new();
        let mut errors = 0usize;
        for diag in &check.diags {
            if diag.level == CheckLevel::Error {
                errors += 1;
            }
            ordered.push(if diag.sac {
                embed::css_error_block_record(&path, &lines, diag)
            } else {
                embed::generic_block_record(&path, &lines, diag)
            });
        }
        if check.parse_error {
            errors += 1;
            ordered.push(
                DiagnosticBlock::stylesheet_parse_error(&path, None).with_code(ReportedCode::Css),
            );
        }
        if errors > 0 {
            return Err(embed::css_diagnostics_error(source, &ordered, errors));
        }
        push_blocks(&mut unit.diags, ordered);
        let sheet = ash_css::parse_stylesheet(&text);
        let defs = ash_css::r#gen::build_style_defs(&sheet, self.advanced);
        for import in ash_css::r#gen::collect_imports(&defs) {
            unit.deps.add(ash_ids::QName::parse_any(&import.path));
        }
        let stem = file_stem(&source.name);
        unit.defs
            .add_top_level(ash_ids::QName::parse_any(&format!("{stem}_StyleModule")));
        for warning in &sheet.warnings {
            unit.diags.push_diag(
                DiagnosticBlock::line_message(&path, warning.line, &warning.message)
                    .with_code(ReportedCode::Css)
                    .into_unit_diag(),
            );
        }
        // The generated `StyleModule` extends `ModuleBase` and drives
        // the style manager: record its framework references at
        for dep in ["mx.modules.ModuleBase", "mx.styles.IStyleModule"] {
            unit.deps.add_kinded(
                ash_ids::QName::parse_any(dep),
                ash_ids::DepKinds::INHERITANCE,
            );
        }
        for dep in [
            "mx.styles.CSSStyleDeclaration",
            "mx.styles.StyleManager",
            "mx.styles.IStyleManager2",
            "mx.core.mx_internal",
            "mx.styles.CSSCondition",
            "mx.styles.CSSSelector",
        ] {
            unit.deps.add(ash_ids::QName::parse_any(dep));
        }
        Ok(sheet)
    }

    /// Catalog tail: qualified-type selector check against
    /// the live symbol table (diagnostics only).
    #[expect(
        clippy::unused_self,
        reason = "mirrors prepare_with; the check is adapter-stateless"
    )]
    pub(super) fn parse1_tail_with(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        symbols: &ash_resolve::SymbolTable,
        sheet: &ash_css::StyleSheet,
    ) -> Result<(), CompileError> {
        let text = source
            .load_text()
            .map_err(|message| fail(source, Stage::Parse1, message))?;
        super::css_checks::check_qualified_types(sheet, source, &text, symbols, unit);
        Ok(())
    }
}
