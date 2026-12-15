//! Slice-1 `jobs` plumbing (FLEX-1): `CompileConfig` defaults to the
//! serial baseline and `SwcLibpath` propagates the count into its
//! SWC cache without changing default-construction behavior.

use flex_compiler_core::{CompileConfig, SwcLibpath};

#[test]
fn compile_config_defaults_to_serial_jobs() {
    assert_eq!(CompileConfig::default().jobs, 1);
    let config = CompileConfig {
        jobs: 4,
        ..CompileConfig::default()
    };
    assert_eq!(config.jobs, 4);
}

#[test]
fn swc_libpath_jobs_default_and_propagation() {
    let mut libpath = SwcLibpath::default();
    assert_eq!(libpath.jobs(), 1);
    libpath.set_jobs(0);
    assert_eq!(libpath.jobs(), 1, "zero normalizes to the serial baseline");
    libpath.set_jobs(4);
    assert_eq!(libpath.jobs(), 4);
    assert_eq!(
        SwcLibpath::default().with_jobs(3).jobs(),
        3,
        "builder form carries the count"
    );
}
