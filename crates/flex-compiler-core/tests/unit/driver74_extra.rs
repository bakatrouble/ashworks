//! FLEX-74 residue slice 3: `getExtraSources` frame-class pull
//! and error surfacing (`CompilerAPI.java:4243-4260,:4346-4364`
//! resolution, `:1640-1644` error check).

use flex_compiler_core::{
    CompilationUnit, CompileConfig, CompileError, CompilerSlot, DependencyPreLink, Driver,
    NoPreLink, NullBenchmark, Source, SourcePath, SubCompiler, SymbolTable, mime,
};

/// Fake compiler recording `[Frame]` metadata on `Main.as` the way
/// the ASC adapter does (`frame.loader_class` context + extra
/// classes); other units define their expected class by file name.
struct FrameFake {
    loader: Option<String>,
    extras: Vec<String>,
    mxml_class: Option<String>,
}

impl SubCompiler for FrameFake {
    fn name(&self) -> &'static str {
        "frame-fake"
    }
    fn slot(&self) -> CompilerSlot {
        CompilerSlot::Asc
    }
    fn is_supported(&self, mime: &str) -> bool {
        mime == mime::AS
    }
    fn preprocess(&self, _: &Source) -> Result<(), CompileError> {
        Ok(())
    }
    fn parse1(
        &self,
        _: &Source,
        unit: &mut CompilationUnit,
        _: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        if unit.source_name == "Main.as" {
            unit.add_definition("Main".to_string());
            if let Some(loader) = &self.loader {
                unit.context.set("frame.loader_class", loader.clone());
            }
            for extra in &self.extras {
                unit.add_extra_class(extra.clone());
            }
            if let Some(main) = &self.mxml_class {
                unit.context.set("mxml.class", main.clone());
            }
        } else if unit.source_name.ends_with("Loader.as") {
            unit.add_definition("app.Loader".to_string());
        } else {
            unit.add_definition(unit.source_name.clone());
        }
        Ok(())
    }
    fn parse2(&self, _: &Source, _: &mut CompilationUnit) -> Result<(), CompileError> {
        Ok(())
    }
    fn analyze(
        &self,
        _: &Source,
        _: u8,
        _: &mut CompilationUnit,
        _: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        Ok(())
    }
    fn generate(
        &self,
        _: &Source,
        unit: &mut CompilationUnit,
        _: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        unit.bytes = Some(vec![0xAB]);
        Ok(())
    }
    fn postprocess(&self, _: &Source, _: &mut CompilationUnit) -> Result<(), CompileError> {
        Ok(())
    }
}

fn compile_with(
    fake: &FrameFake,
    pre_link: &mut dyn flex_compiler_core::PreLink,
    symbols: &mut SymbolTable,
) -> Result<flex_compiler_core::LinkInput, CompileError> {
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(CompileConfig::default(), vec![fake], &mut bench);
    driver.compile(
        vec![Source::inline("Main.as", mime::AS, "package {}")],
        symbols,
        pre_link,
    )
}

/// Unresolved loader/extra classes surface as sourceless
/// `Error: Unable to resolve ...` diagnostics (Java
/// `UnableToResolveClass("factoryClass", ...)` `:4257` /
/// `UnableToResolveNeededClass` `:4362`, checked at `:1640-1644`
/// before the loop's batch), loader line first.
#[test]
fn unresolved_frame_classes_surface_errors() {
    let fake = FrameFake {
        loader: Some("nowhere.Loader".to_string()),
        extras: vec!["nowhere.Ghost".to_string()],
        mxml_class: None,
    };
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let err = compile_with(&fake, &mut pre, &mut symbols)
        .expect_err("unresolved frame classes must fail the compile");
    let CompileError::ReportedDiagnostics { body, errors, .. } = &err else {
        panic!("expected ReportedDiagnostics, got {err}");
    };
    assert_eq!(*errors, 2);
    let loader_at = body
        .find("Error: Unable to resolve a class for factoryClass: nowhere.Loader.\n")
        .expect("loader line");
    let extra_at = body
        .find("Error: Unable to resolve needed class: nowhere.Ghost.\n")
        .expect("extra line");
    assert!(loader_at < extra_at, "loader reported first: {body:?}");
}

/// An app-defined `[Frame(factoryClass)]` that is staged nowhere is
/// pulled from the source path by PreLink (Java's `resolveMultiName`
/// `findDefinition` pull, `:3899-3914`) and compiles as a unit.
#[test]
fn frame_class_pulled_from_source_path() {
    let dir = std::env::temp_dir().join(format!("flex-driver74-frame-{}", std::process::id()));
    let pkg = dir.join("app");
    std::fs::create_dir_all(&pkg).expect("scratch package dir");
    std::fs::write(
        pkg.join("Loader.as"),
        "package app { public class Loader {} }",
    )
    .expect("loader source");
    let fake = FrameFake {
        loader: Some("app.Loader".to_string()),
        extras: Vec::new(),
        mxml_class: None,
    };
    let source_path = SourcePath::from_directories(vec![dir.to_string_lossy().into_owned()], false);
    let mut pre = DependencyPreLink::new(source_path);
    let mut symbols = SymbolTable::default();
    let link = compile_with(&fake, &mut pre, &mut symbols).expect("compile");
    let _ = std::fs::remove_dir_all(&dir);
    let pulled = link
        .units
        .iter()
        .find(|unit| unit.source_name.ends_with("Loader.as"))
        .expect("pulled loader unit staged and compiled");
    assert!(pulled.workflow.is_done(), "pulled unit done: {pulled:?}");
    assert!(pulled.bytes.is_some());
}

/// Generated-companion names for the unit's own root
/// (`_X_FlexInit` / `_X_Styles` / `_X_<factory>` loader shapes,
/// `DocumentBuilder.java:1264-1273`) never surface when the
/// generating PreLink is absent — but a same-prefix user class
/// without the dotted-factory suffix shape still does.
#[test]
fn generated_companion_names_never_surface() {
    let fake = FrameFake {
        loader: Some("_Main_mx_managers_SystemManager".to_string()),
        extras: vec![
            "_Main_FlexInit".to_string(),
            "_Main_Styles".to_string(),
            "_Main_MyThing".to_string(),
        ],
        mxml_class: Some("Main".to_string()),
    };
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let err =
        compile_with(&fake, &mut pre, &mut symbols).expect_err("user class must still surface");
    let CompileError::ReportedDiagnostics { body, errors, .. } = &err else {
        panic!("expected ReportedDiagnostics, got {err}");
    };
    assert_eq!(*errors, 1, "only the user class surfaces: {body:?}");
    assert!(
        body.contains("Unable to resolve needed class: _Main_MyThing."),
        "{body:?}"
    );
    assert!(!body.contains("FlexInit"), "{body:?}");
    assert!(!body.contains("factoryClass"), "{body:?}");
}

/// A frame class the symbol table already knows (SWC-seeded at CLI
/// staging) resolves quietly — no pull, no error.
#[test]
fn symbol_seeded_frame_class_resolves_quietly() {
    let fake = FrameFake {
        loader: Some("mx.managers.SystemManager".to_string()),
        extras: Vec::new(),
        mxml_class: None,
    };
    let mut symbols = SymbolTable::default();
    symbols.define("mx.managers.SystemManager", "framework.swc");
    let mut pre = NoPreLink;
    let link = compile_with(&fake, &mut pre, &mut symbols).expect("compile");
    assert_eq!(link.unit_count(), 1);
}
