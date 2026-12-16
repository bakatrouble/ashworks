//! SWC/RSL group (defined once via `#[derive(FlexConfig)]`).

use flex_config_derive::FlexConfig;

/// SWC inclusion and runtime-shared-library flags.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct SwcRsl {
    /// SWCs to force-load at link (`-compiler.include-libraries`, alias
    /// `-include-libraries`); unreadable entries fail at config commit.
    #[flex(
        compat = "compiler.include-libraries",
        gnu = "include-libraries",
        value_name = "library"
    )]
    pub compiler_include_libraries: Vec<String>,

    /// Extern class list (Java `-externs=…`, comma-separated, repeatable).
    #[flex(compat = "externs", value_name = "classname")]
    pub externs: Vec<String>,

    /// Forced-include class list (Java `-includes=…`), comma-separated, repeatable.
    #[flex(compat = "includes", value_name = "classname", list)]
    pub includes: Vec<String>,

    /// Only pull inheritance dependencies (Java
    /// `-include-inheritance-dependencies-only`, default false).
    #[flex(compat = "include-inheritance-dependencies-only", value_name = "bool")]
    pub include_inheritance_dependencies_only: Option<bool>,

    /// Bundles to include (Java `-include-resource-bundles=…`).
    #[flex(compat = "include-resource-bundles", value_name = "bundle", list)]
    pub include_resource_bundles: Vec<String>,

    /// Write the resource-bundle list here (Java `-resource-bundle-list`).
    #[flex(compat = "resource-bundle-list", value_name = "filename")]
    pub resource_bundle_list: Option<String>,

    /// Print benchmark timings (Java `-benchmark`, default false).
    #[flex(compat = "benchmark", value_name = "bool")]
    pub benchmark: Option<bool>,

    /// Compiler-detail benchmark level (Java
    /// `-benchmark-compiler-details`, default 0; >0 coarse phase
    /// lines, >4 per-source lines). Raw int text, parsed/clamped by
    /// `flex_compiler_core::benchmark_details_value`.
    #[flex(compat = "benchmark-compiler-details", value_name = "int")]
    pub benchmark_compiler_details: Option<String>,

    /// Extra SWC → RSL URL bindings (repeatable `swc,rsl-url[,failover]`;
    /// Java `-runtime-shared-library-path`).
    #[flex(
        compat = "runtime-shared-library-path",
        value_name = "swc,rsl-url",
        list
    )]
    pub runtime_shared_library_path: Vec<String>,

    /// Runtime-shared-library URLs without an associated SWC (Java
    /// `-runtime-shared-libraries=…`, comma-separated).
    #[flex(compat = "runtime-shared-libraries", value_name = "rsl-url,...")]
    pub runtime_shared_libraries: Vec<String>,

    /// Statically link RSL SWCs (Java
    /// `-static-link-runtime-shared-libraries`, default true).
    #[flex(compat = "static-link-runtime-shared-libraries", value_name = "bool")]
    pub static_link_rsl: Option<bool>,

    /// Extra movie frames (Java `-frames.frame [label] [classname] [...]`).
    #[flex(compat = "frames.frame", value_name = "label,classname...")]
    pub frames_frame: Vec<String>,

    /// RSL application domain (`-rsl-domain=swc,domain,…`). Accepted and
    /// recorded; the static-link default makes it a no-op (as today).
    #[flex(
        compat = "rsl-domain",
        canonical = "runtime-shared-library-settings.application-domain",
        value_name = "swc,domain"
    )]
    pub rsl_domain: Vec<String>,
}
