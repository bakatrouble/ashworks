//! FLEX-74 slice 8: `ClasspathOverlap` collection/display
//! (`SourcePath.java:290-340,601-622`, template
//! `compiler_en.properties:432`, display site
//! `CompilerAPI.java:1449-1452`).

use std::path::{Path, PathBuf};

use flex_compiler_core::{
    ClasspathOverlap, CompileConfig, CompileError, CompilerSlot, DependencyPreLink, Driver,
    NoPreLink, NullBenchmark, Source, SourcePath, SubCompiler, SymbolTable, mime,
};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("driver74-overlap-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

fn canon(path: &Path) -> String {
    std::fs::canonicalize(path)
        .expect("canonical")
        .to_string_lossy()
        .into_owned()
}

fn strings(paths: &[PathBuf]) -> Vec<String> {
    paths
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect()
}

fn expected_line(cpath: &Path, directory: &Path) -> String {
    format!(
        "Warning: Source path entry, '{}', is a subdirectory of source path entry, '{}'.",
        canon(cpath),
        canon(directory)
    )
}

/// Nested entry after its ancestor: one warning with the new
/// entry as `cpath`, the accepted ancestor as `directory`
/// (`SourcePath.java:300-319`).
#[test]
fn nested_entry_warns_with_exact_text() {
    let base = scratch("nested");
    let sub = base.join("sub");
    std::fs::create_dir(&sub).unwrap();
    let path = SourcePath::from_directories(strings(&[base.clone(), sub.clone()]), false);
    assert_eq!(
        path.warnings,
        vec![ClasspathOverlap {
            cpath: canon(&sub),
            directory: canon(&base),
        }]
    );
    assert_eq!(path.display_warnings(), vec![expected_line(&sub, &base)]);
    let _ = std::fs::remove_dir_all(&base);
}

/// Disjoint siblings (equal parents, no prefix relation) and an
/// exact-duplicate entry produce no warning
/// (`FileUtil.java:528-530`): duplicates are not overlaps.
#[test]
fn disjoint_and_duplicate_entries_do_not_warn() {
    let base = scratch("disjoint");
    let left = base.join("left");
    let right = base.join("right");
    std::fs::create_dir(&left).unwrap();
    std::fs::create_dir(&right).unwrap();
    let path = SourcePath::from_directories(strings(&[left.clone(), right.clone()]), false);
    assert!(path.warnings.is_empty(), "{:?}", path.warnings);
    let dup = SourcePath::from_directories(strings(&[left.clone(), left.clone()]), false);
    assert!(dup.warnings.is_empty(), "{:?}", dup.warnings);
    let _ = std::fs::remove_dir_all(&base);
}

/// Ancestor added after its descendant warns in the same field
/// shape (template text is literal): `cpath` is the new entry
/// even though it is the ancestor (`:315`, properties `:432`).
#[test]
fn ancestor_after_descendant_warns() {
    let base = scratch("reverse");
    let sub = base.join("sub");
    std::fs::create_dir(&sub).unwrap();
    let path = SourcePath::from_directories(strings(&[sub.clone(), base.clone()]), false);
    assert_eq!(
        path.warnings,
        vec![ClasspathOverlap {
            cpath: canon(&base),
            directory: canon(&sub),
        }]
    );
    let _ = std::fs::remove_dir_all(&base);
}

/// Application parent covered by a declared ancestor entry
/// (`addApplicationParentToSourcePath`, `SourcePath.java:277-288`;
/// ef68bbc2 staging rule ported at rebase): Java appends the
/// parent only when `isSubdirectoryOf(parent, classPath) == -1`
/// (`:283`), so a covered parent never joins `directories` (the
/// covering declared root relativizes packages instead), and
/// later batches warn against the declared root, not the parent.
#[test]
fn covered_application_parent_does_not_warn() {
    let base = scratch("covered-parent");
    let skins = base.join("skins");
    std::fs::create_dir(&skins).unwrap();
    let mut path = SourcePath::from_directories_and_parent(
        skins.to_string_lossy().into_owned(),
        vec![base.to_string_lossy().into_owned()],
        false,
    );
    assert!(path.warnings.is_empty(), "{:?}", path.warnings);
    assert_eq!(path.directories, vec![base.to_string_lossy().into_owned()]);
    path.add_directories(vec![skins.to_string_lossy().into_owned()]);
    assert_eq!(
        path.warnings,
        vec![ClasspathOverlap {
            cpath: canon(&skins),
            directory: canon(&base),
        }]
    );
    let _ = std::fs::remove_dir_all(&base);
}

/// Uncovered application parent joins unchecked and FIRST
/// (`SourcePath.java:277-288` then `:290-323`): the declared
/// descendant warns against the parent, never the reverse, and
/// the parent heads resolution order.
#[test]
fn uncovered_application_parent_joins_unchecked() {
    let base = scratch("uncovered-parent");
    let skins = base.join("skins");
    std::fs::create_dir(&skins).unwrap();
    let path = SourcePath::from_directories_and_parent(
        base.to_string_lossy().into_owned(),
        vec![skins.to_string_lossy().into_owned()],
        false,
    );
    assert_eq!(
        path.warnings,
        vec![ClasspathOverlap {
            cpath: canon(&skins),
            directory: canon(&base),
        }]
    );
    assert_eq!(path.directories[0], base.to_string_lossy().into_owned());
    let _ = std::fs::remove_dir_all(&base);
}

/// `checkValidPackageName` gate (`:325-340`): a remainder segment
/// that is not a valid identifier (`123bad`) or is a reserved
/// word (`class`) suppresses the warning.
#[test]
fn invalid_or_reserved_remainder_suppresses_warning() {
    let base = scratch("invalid");
    for seg in ["123bad", "class"] {
        let sub = base.join(seg);
        std::fs::create_dir(&sub).unwrap();
        let path = SourcePath::from_directories(strings(&[base.clone(), sub]), false);
        assert!(path.warnings.is_empty(), "{seg}: {:?}", path.warnings);
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// `allowSourcePathOverlap=true` collects nothing (`:300`);
/// nonexistent entries never participate (`f.isDirectory()`,
/// `:297`).
#[test]
fn allow_overlap_and_missing_dirs_collect_nothing() {
    let base = scratch("allow");
    let sub = base.join("sub");
    std::fs::create_dir(&sub).unwrap();
    let allowed = SourcePath::from_directories(strings(&[base.clone(), sub.clone()]), true);
    assert!(allowed.warnings.is_empty());
    let missing = base.join("missing").join("deep");
    let path = SourcePath::from_directories(strings(&[base.clone(), missing]), false);
    assert!(path.warnings.is_empty(), "{:?}", path.warnings);
    let _ = std::fs::remove_dir_all(&base);
}

/// The `badPaths` latch caps one warning per `addPathElements`
/// call (`:292,300,316`); a later call may warn again.
#[test]
fn one_warning_per_add_call() {
    let base = scratch("latch");
    let sub1 = base.join("sub1");
    let sub2 = base.join("sub2");
    std::fs::create_dir(&sub1).unwrap();
    std::fs::create_dir(&sub2).unwrap();
    let mut path =
        SourcePath::from_directories(strings(&[base.clone(), sub1.clone(), sub2.clone()]), false);
    assert_eq!(path.warnings.len(), 1, "{:?}", path.warnings);
    assert_eq!(path.warnings[0].cpath, canon(&sub1));
    path.add_directories(strings(std::slice::from_ref(&sub2)));
    assert_eq!(path.warnings.len(), 2, "{:?}", path.warnings);
    assert_eq!(path.warnings[1].cpath, canon(&sub2));
    assert_eq!(path.warnings[1].directory, canon(&base));
    let _ = std::fs::remove_dir_all(&base);
}

macro_rules! ok_stages {
    () => {
        fn preprocess(&self, _source: &Source) -> Result<(), CompileError> {
            Ok(())
        }
        fn parse1(
            &self,
            _source: &Source,
            _unit: &mut flex_compiler_core::CompilationUnit,
            _symbols: &mut SymbolTable,
        ) -> Result<(), CompileError> {
            Ok(())
        }
        fn parse2(
            &self,
            _source: &Source,
            _unit: &mut flex_compiler_core::CompilationUnit,
        ) -> Result<(), CompileError> {
            Ok(())
        }
        fn analyze(
            &self,
            _source: &Source,
            _pass: u8,
            _unit: &mut flex_compiler_core::CompilationUnit,
            _symbols: &mut SymbolTable,
        ) -> Result<(), CompileError> {
            Ok(())
        }
        fn postprocess(
            &self,
            _source: &Source,
            _unit: &mut flex_compiler_core::CompilationUnit,
        ) -> Result<(), CompileError> {
            Ok(())
        }
    };
}

struct OkFake;

impl SubCompiler for OkFake {
    fn name(&self) -> &'static str {
        "overlap-ok"
    }
    fn slot(&self) -> CompilerSlot {
        CompilerSlot::Asc
    }
    fn is_supported(&self, mime: &str) -> bool {
        mime == mime::AS
    }
    ok_stages!();
    fn generate(
        &self,
        _source: &Source,
        unit: &mut flex_compiler_core::CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        unit.generated.set_bytes(vec![0xAB]);
        Ok(())
    }
}

struct FailFake;

impl SubCompiler for FailFake {
    fn name(&self) -> &'static str {
        "overlap-fail"
    }
    fn slot(&self) -> CompilerSlot {
        CompilerSlot::Asc
    }
    fn is_supported(&self, mime: &str) -> bool {
        mime == mime::AS
    }
    fn preprocess(&self, _source: &Source) -> Result<(), CompileError> {
        Err(CompileError::ForcedStop)
    }
    fn parse1(
        &self,
        _source: &Source,
        _unit: &mut flex_compiler_core::CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        Ok(())
    }
    fn parse2(
        &self,
        _source: &Source,
        _unit: &mut flex_compiler_core::CompilationUnit,
    ) -> Result<(), CompileError> {
        Ok(())
    }
    fn analyze(
        &self,
        _source: &Source,
        _pass: u8,
        _unit: &mut flex_compiler_core::CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        Ok(())
    }
    fn generate(
        &self,
        _source: &Source,
        _unit: &mut flex_compiler_core::CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        Ok(())
    }
    fn postprocess(
        &self,
        _source: &Source,
        _unit: &mut flex_compiler_core::CompilationUnit,
    ) -> Result<(), CompileError> {
        Ok(())
    }
}

/// Driver display position (`CompilerAPI.java:1449-1452`):
/// warnings land on the driver before the batch, so they are
/// present after a failed compile too; `NoPreLink` surfaces none.
#[test]
fn driver_surfaces_overlap_warnings_before_batch() {
    let base = scratch("driver");
    let sub = base.join("sub");
    std::fs::create_dir(&sub).unwrap();
    let expected = expected_line(&sub, &base);

    let fake = OkFake;
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(CompileConfig::default(), vec![&fake], &mut bench);
    let mut symbols = SymbolTable::default();
    let mut pre = DependencyPreLink::new(SourcePath::from_directories(
        strings(&[base.clone(), sub.clone()]),
        false,
    ));
    driver
        .compile(
            vec![Source::inline("Main.as", mime::AS, "package {}")],
            &mut symbols,
            &mut pre,
        )
        .expect("compile");
    assert_eq!(driver.warnings, vec![expected.clone()]);

    let fail = FailFake;
    let mut bench2 = NullBenchmark;
    let mut driver2 = Driver::new(CompileConfig::default(), vec![&fail], &mut bench2);
    let mut symbols2 = SymbolTable::default();
    let mut pre2 = DependencyPreLink::new(SourcePath::from_directories(
        strings(&[base.clone(), sub]),
        false,
    ));
    assert!(
        driver2
            .compile(
                vec![Source::inline("Main.as", mime::AS, "package {}")],
                &mut symbols2,
                &mut pre2,
            )
            .is_err()
    );
    assert_eq!(driver2.warnings, vec![expected]);

    let mut bench3 = NullBenchmark;
    let mut driver3 = Driver::new(CompileConfig::default(), vec![&fake], &mut bench3);
    let mut symbols3 = SymbolTable::default();
    let mut pre3 = NoPreLink;
    driver3
        .compile(
            vec![Source::inline("Main.as", mime::AS, "package {}")],
            &mut symbols3,
            &mut pre3,
        )
        .expect("compile");
    assert!(driver3.warnings.is_empty());
    let _ = std::fs::remove_dir_all(&base);
}
