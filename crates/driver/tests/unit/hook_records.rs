//! Driver failure-channel records: default SubCompiler hooks and the
//! shared adapter failure helpers carry typed records.

use ash_resolve::{
    CompilationUnit, CompileError, CompilerSlot, ReportedSeverity, Source, Stage, SubCompiler,
    SymbolTable, mime,
};

struct DefaultHookCompiler;

impl SubCompiler for DefaultHookCompiler {
    fn name(&self) -> &'static str {
        "default-hook"
    }
    fn slot(&self) -> CompilerSlot {
        CompilerSlot::Asc
    }
    fn is_supported(&self, _mime: &str) -> bool {
        true
    }
    fn preprocess(&self, _source: &Source) -> Result<(), CompileError> {
        Ok(())
    }
    fn parse1(
        &self,
        _source: &Source,
        _unit: &mut CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        Ok(())
    }
    fn parse2(&self, _source: &Source, _unit: &mut CompilationUnit) -> Result<(), CompileError> {
        Ok(())
    }
    fn analyze(
        &self,
        _source: &Source,
        _pass: u8,
        _unit: &mut CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        Ok(())
    }
    fn generate(
        &self,
        _source: &Source,
        _unit: &mut CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        Ok(())
    }
    fn postprocess(
        &self,
        _source: &Source,
        _unit: &mut CompilationUnit,
    ) -> Result<(), CompileError> {
        Ok(())
    }
}

#[test]
fn default_subcompiler_hooks_carry_typed_records() {
    let compiler = DefaultHookCompiler;
    let source = Source::inline("Hook.as", mime::AS, "package {}");
    let unit = CompilationUnit::for_source(&source);
    let mut unit_mut = CompilationUnit::for_source(&source);
    let symbols = SymbolTable::default();
    let prepared = ash_resolve::prepared::PreparedGenerate::payload_only(None);
    let errors = [
        compiler
            .generate_prepare_one(&source, &unit, &symbols)
            .expect_err("prepare default fails"),
        compiler
            .generate_emit_one(&source, &mut unit_mut, &prepared, &symbols)
            .expect_err("emit default fails"),
        compiler
            .generate_emit(&source, &mut unit_mut, prepared, &symbols)
            .expect_err("serial emit default fails"),
    ];
    for error in errors {
        let CompileError::SubCompilerFailed {
            stage,
            source: failed_source,
            records,
            ..
        } = error
        else {
            panic!("expected SubCompilerFailed");
        };
        assert_eq!(stage, Stage::Generate);
        assert_eq!(failed_source, "Hook.as");
        assert_eq!(records.len(), 1);
        let record = &records[0];
        assert_eq!(record.severity, ReportedSeverity::Error);
        assert_eq!(record.code.as_deref(), Some("compiler-failure"));
        assert_eq!(record.file.as_deref(), Some("Hook.as"));
        assert!(
            record
                .message
                .starts_with("Generate failed for Hook.as: generate_"),
            "{record:?}"
        );
    }
}

#[test]
fn generic_subcompiler_failures_carry_typed_records() {
    let source = Source::inline("A.as", mime::AS, "package {}");
    let error = ash_resolve::adapter_support::fail(&source, Stage::Preprocess, "boom".into());
    let CompileError::SubCompilerFailed {
        stage,
        records,
        message,
        ..
    } = error
    else {
        panic!("expected SubCompilerFailed");
    };
    assert_eq!(stage, Stage::Preprocess);
    assert_eq!(message, "boom");
    assert_eq!(records.len(), 1);
    let record = &records[0];
    assert_eq!(record.code.as_deref(), Some("compiler-failure"));
    assert_eq!(record.file.as_deref(), Some("A.as"));
    assert_eq!(record.message, "Preprocess failed for A.as: boom");
    assert_eq!(record.severity, ReportedSeverity::Error);
}
