//! Flat-TOML -> `flex.toml` conversion tests (FLEX-162): covered
//! subset end to end. The metadata comes from real `defs` groups
//! plus dummy derive groups mirroring the `mxmlc` shapes (alias
//! pairs as separate fields), proving the conversion is
//! metadata-driven. Forward pins/warnings/errors live in
//! `convert_values`; reverse + round-trips in `convert_roundtrip`.

use flex_config::convert::flat_to_project;
use flex_config::defs::{Diagnostics, InvocationTokens, OutputFile, TargetPlayer};
use flex_config::group::{FieldMeta, FlexConfigGroup};
use flex_config_derive::FlexConfig;

#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct InvocationDummy {
    #[flex(compat = "version")]
    pub version: bool,
    #[flex(compat = "help", value_name = "keyword", num_args = "0..")]
    pub help: Vec<String>,
    #[flex(compat = "load-config", value_name = "filename", list)]
    pub load_config: Vec<String>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct PathsDummy {
    #[flex(compat = "source-path", canonical = "compiler.source-path", list)]
    pub source_path: Vec<String>,
    #[flex(compat = "locale", canonical = "compiler.locale", list)]
    pub locale: Vec<String>,
    #[flex(compat = "theme", canonical = "compiler.theme", list)]
    pub theme: Vec<String>,
    #[flex(
        compat = "namespace",
        canonical = "compiler.namespaces.namespace",
        list
    )]
    pub namespace: Vec<String>,
    #[flex(compat = "compiler.library-path", list)]
    pub compiler_library_path: Vec<String>,
    #[flex(
        short = 'l',
        gnu = "l",
        canonical = "compiler.library-path",
        toml = "l",
        list
    )]
    pub l_alias: Vec<String>,
    #[flex(compat = "compiler.external-library-path", list)]
    pub compiler_external_library_path: Vec<String>,
    #[flex(compat = "compiler.source-path", list)]
    pub compiler_source_path: Vec<String>,
    #[flex(compat = "compiler.services")]
    pub compiler_services: Vec<String>,
    #[flex(compat = "compiler.namespaces.namespace", list)]
    pub compiler_namespaces_namespace: Vec<String>,
    #[flex(compat = "compiler.locale", list)]
    pub compiler_locale: Vec<String>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct CompilerDummy {
    #[flex(compat = "debug", canonical = "compiler.debug")]
    pub debug: Option<bool>,
    #[flex(compat = "compiler.debug")]
    pub compiler_debug: Option<bool>,
    #[flex(compat = "optimize", canonical = "compiler.optimize")]
    pub optimize: Option<bool>,
    #[flex(compat = "compiler.optimize")]
    pub compiler_optimize: Option<bool>,
    #[flex(compat = "as3", canonical = "compiler.as3")]
    pub as3: Option<bool>,
    #[flex(compat = "swf-version")]
    pub swf_version: Option<String>,
    #[flex(compat = "warnings")]
    pub warnings: Option<bool>,
    #[flex(compat = "use-network")]
    pub use_network: Option<bool>,
    #[flex(compat = "default-size", value_names = ["width", "height"], num_args = "1..=2")]
    pub default_size: Option<Vec<String>>,
    #[flex(compat = "default-background-color")]
    pub default_background_color: Option<String>,
    #[flex(compat = "default-frame-rate")]
    pub default_frame_rate: Option<String>,
    #[flex(compat = "default-script-limits", value_names = ["d", "t"], num_args = "1..=2")]
    pub default_script_limits: Option<Vec<String>>,
    #[flex(
        compat = "jobs",
        short = 'j',
        num_args = "0..=1",
        default_missing = "auto"
    )]
    pub jobs: Option<String>,
    #[flex(compat = "compiler.define")]
    pub compiler_define: Vec<String>,
    #[flex(compat = "define", canonical = "compiler.define")]
    pub define: Vec<String>,
    #[flex(compat = "compiler.keep-as3-metadata", list, union)]
    pub compiler_keep_as3_metadata: Vec<String>,
    #[flex(compat = "compiler.omit-trace-statements")]
    pub compiler_omit_trace_statements: Option<bool>,
    #[flex(
        compat = "omit-trace-statements",
        canonical = "compiler.omit-trace-statements"
    )]
    pub omit_trace_statements: Option<bool>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct SwcDummy {
    #[flex(compat = "compiler.include-libraries", gnu = "include-libraries")]
    pub compiler_include_libraries: Vec<String>,
    #[flex(compat = "externs")]
    pub externs: Vec<String>,
    #[flex(compat = "includes", list)]
    pub includes: Vec<String>,
    #[flex(compat = "runtime-shared-library-path", list)]
    pub runtime_shared_library_path: Vec<String>,
    #[flex(compat = "runtime-shared-libraries")]
    pub runtime_shared_libraries: Vec<String>,
    #[flex(compat = "static-link-runtime-shared-libraries")]
    pub static_link_rsl: Option<bool>,
    #[flex(compat = "frames.frame")]
    pub frames_frame: Vec<String>,
}

/// Real shared-defs metadata plus the dummies, in `mxmlc` group
/// order (invocation, tokens, output, diagnostics, paths,
/// compiler, swc/rsl).
pub(crate) fn meta() -> Vec<FieldMeta> {
    let mut out = Vec::new();
    out.extend_from_slice(InvocationDummy::field_meta());
    out.extend_from_slice(InvocationTokens::field_meta());
    out.extend_from_slice(OutputFile::field_meta());
    out.extend_from_slice(TargetPlayer::field_meta());
    out.extend_from_slice(Diagnostics::field_meta());
    out.extend_from_slice(PathsDummy::field_meta());
    out.extend_from_slice(CompilerDummy::field_meta());
    out.extend_from_slice(SwcDummy::field_meta());
    out
}

pub(crate) fn doc(text: &str) -> toml::Value {
    toml::from_str(text).unwrap_or_else(|e| panic!("test TOML parses: {e}"))
}

/// Table lookup that panics naming the missing key.
pub(crate) fn get<'a>(value: &'a toml::Value, key: &str) -> &'a toml::Value {
    match value.as_table().and_then(|table| table.get(key)) {
        Some(found) => found,
        None => panic!("missing key {key} in {value:?}"),
    }
}

pub(crate) fn s(text: &str) -> toml::Value {
    toml::Value::String(text.to_string())
}

pub(crate) fn arr(items: &[&str]) -> toml::Value {
    toml::Value::Array(items.iter().map(|item| s(item)).collect())
}

pub(crate) fn b(flag: bool) -> toml::Value {
    toml::Value::Boolean(flag)
}

pub(crate) fn convert(text: &str) -> flex_config::convert::ConvertedDocument {
    flat_to_project(&doc(text), &meta()).unwrap_or_else(|e| panic!("conversion succeeds: {e}"))
}

#[test]
fn rich_flat_to_project() {
    let converted = convert(
        r#"
        flexlib = "/opt/fx"
        output = "out.swf"
        "file-spec" = ["Main.mxml"]
        target-player = "27.0"
        swf-version = "17"
        load-config = ["extra-config.xml"]
        source-path = ["src"]
        "compiler.source-path" = ["lib-src"]
        locale = ["en_US"]
        theme = ["theme.css"]
        "compiler.library-path" = ["libs"]
        "compiler.external-library-path" = ["ext"]
        "compiler.include-libraries" = ["must.swc"]
        debug = true
        "compiler.debug" = true
        warnings = false
        use-network = true
        "compiler.define" = ["CONFIG::debug,false"]
        "compiler.keep-as3-metadata" = ["Bindable"]
        static-link-runtime-shared-libraries = false
        "#,
    );
    assert!(
        converted.warnings.is_empty(),
        "warnings: {:?}",
        converted.warnings
    );
    let expected = doc(r#"
        [project]
        flexlib = "/opt/fx"
        [compiler]
        target-player = "27.0"
        swf-version = 17
        load-config = ["extra-config.xml"]
        source-path = ["src", "lib-src"]
        locale = ["en_US"]
        theme = ["theme.css"]
        library-path = ["libs"]
        external-library-path = ["ext"]
        include-libraries = ["must.swc"]
        debug = true
        warnings = false
        use-network = true
        defines = ["CONFIG::debug,false"]
        keep-as3-metadata = ["Bindable"]
        static-link-runtime-shared-libraries = false
        [[target]]
        main = "Main.mxml"
        output = "out.swf"
        "#);
    assert_eq!(converted.value, expected);
}
