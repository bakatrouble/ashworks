//! In-memory provider tests: `ProgramBuilder` over
//! the shared `flex-source` seam with no filesystem staging —
//! the same trait AS3 semantics consumes via
//! `asc-semantics` — produces the identical program the
//! filesystem provider builds from the same texts.

use flex_as2::ProgramBuilder;
use flex_source::{FileSystemSourceProvider, InMemorySourceProvider};

const MAIN_SRC: &str = "var g = new Greeter();\ng.greet();\n";
const GREETER_SRC: &str = "class Greeter {\n    function greet():Void { trace(\"hi\"); }\n}\n";

#[test]
fn in_memory_provider_builds_script_and_class() {
    let provider = InMemorySourceProvider::new()
        .with_source("main.as", MAIN_SRC)
        .with_source("Greeter.as", GREETER_SRC);
    let mut builder = ProgramBuilder::new(provider);
    builder.add_script("main.as");
    builder.add_class("Greeter");
    let program = builder.build().expect("in-memory program must build");
    let debug = format!("{program:#?}");
    assert!(debug.contains("Greeter"), "class missing: {debug}");
    assert!(debug.contains("greet"), "method missing: {debug}");
}

#[test]
fn in_memory_program_matches_filesystem_program() {
    // Filesystem oracle: same texts staged in a temp dir.
    let dir = std::env::temp_dir().join(format!(
        "flex-as2-provider-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .subsec_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.as"), MAIN_SRC).unwrap();
    std::fs::write(dir.join("Greeter.as"), GREETER_SRC).unwrap();
    let mut fs_builder = ProgramBuilder::new(FileSystemSourceProvider::with_root(dir.clone()));
    fs_builder.add_script("main.as");
    fs_builder.add_class("Greeter");
    let fs_program = fs_builder.build().expect("filesystem program must build");

    let provider = InMemorySourceProvider::new()
        .with_source("main.as", MAIN_SRC)
        .with_source("Greeter.as", GREETER_SRC);
    let mut mem_builder = ProgramBuilder::new(provider);
    mem_builder.add_script("main.as");
    mem_builder.add_class("Greeter");
    let mem_program = mem_builder.build().expect("in-memory program must build");

    assert_eq!(
        format!("{mem_program:#?}"),
        format!("{fs_program:#?}"),
        "in-memory and filesystem providers must build identical programs"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn in_memory_missing_script_is_loud_error() {
    let provider = InMemorySourceProvider::new().with_source("main.as", MAIN_SRC);
    let mut builder = ProgramBuilder::new(provider);
    builder.add_script("missing.as");
    let err = builder.build().expect_err("missing script must fail");
    assert!(
        err.diagnostics().iter().any(|d| {
            d.file.as_deref() == Some("missing.as")
                || d.message.contains("missing.as")
                || d.message.contains("File not found")
        }),
        "expected a load diagnostic naming missing.as, got: {:?}",
        err.diagnostics()
    );
}
