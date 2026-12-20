//! Generated-unit import shaping (`strip_system_manager_function_imports`):
//! the generated `mx.managers.SystemManager` loader subclass resolves
//! bare imported-function calls to `Package("")`, matching the
//! reference frame-1 ABC (v08 `create` callsite evidence).

use ash_as3::adapters::AscAdapter;
use ash_driver::{Driver, NullBenchmark};
use ash_resolve::{CompileConfig, GeneratedKind, NoPreLink, Source, SubCompiler, SymbolTable};

const CODE: &str = "package { \
    import flash.utils.getDefinitionByName; \
    public class _Main_mx_managers_SystemManager { \
        public function create():Object { \
            return Class(getDefinitionByName(\"x\")); \
        } \
    } \
}";

fn compile_root(source: Source) -> Vec<u8> {
    let asc = AscAdapter::new();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let link = driver
        .compile(vec![source], &mut symbols, &mut pre)
        .expect("compile");
    link.units[0].generated.bytes().expect("ABC bytes").to_vec()
}

fn get_definition_by_name_ns_uris(bytes: &[u8]) -> Vec<String> {
    let file = ash_abc_core::UnifiedAbc::decode(bytes).expect("decode");
    let pool = &file.pool;
    let string_at = |i: u32| match pool.strings.get(i as usize) {
        Some(b) => String::from_utf8_lossy(b).into_owned(),
        None => String::new(),
    };
    let mut uris = Vec::new();
    for mn in &pool.multinames {
        if let ash_abc_core::Multiname::QName { ns, name } = mn
            && string_at(*name) == "getDefinitionByName"
        {
            let uri = if *ns > 0 && (*ns as usize) < pool.namespaces.len() {
                string_at(pool.namespaces[*ns as usize].1)
            } else {
                String::new()
            };
            uris.push(uri);
        }
    }
    uris
}

#[test]
fn system_manager_generated_unit_falls_back_to_public_package() {
    let bytes = compile_root(Source::generated_with_kind(
        "_Main_mx_managers_SystemManager.as",
        CODE,
        GeneratedKind::SystemManagerLoader,
    ));
    assert_eq!(get_definition_by_name_ns_uris(&bytes), vec![String::new()]);
}

#[test]
fn system_manager_name_alone_does_not_strip_imports() {
    // Fail-before shape: a unit merely named like the loader (kind
    // says otherwise) keeps its declaring-package resolution; the
    // strip keys on the creation-site kind, not the source name.
    let bytes = compile_root(Source::generated(
        "_Main_mx_managers_SystemManager.as",
        CODE,
    ));
    assert_eq!(
        get_definition_by_name_ns_uris(&bytes),
        vec!["flash.utils".to_string()]
    );
}

#[test]
fn ordinary_unit_keeps_declaring_package_resolution() {
    let bytes = compile_root(Source::inline("Other.as", ash_resolve::mime::AS, CODE));
    assert_eq!(
        get_definition_by_name_ns_uris(&bytes),
        vec!["flash.utils".to_string()]
    );
}
