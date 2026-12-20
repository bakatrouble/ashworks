//! Same-name static and instance members emit distinct
//! traits (Java ASC class/instance builders): a static
//! var and an instance var (and static/instance methods)
//! with one name each produce separate class/instance
//! trait entries with their own types and defaults.

use ash_as3::adapters::AscAdapter;
use ash_driver::{Driver, NullBenchmark};
use ash_resolve::{CompileConfig, NoPreLink, Source, SubCompiler, SymbolTable, mime};

fn compile_bytes(source: &str) -> Vec<u8> {
    let asc = AscAdapter::new();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let root = Source::inline("Probe.as", mime::AS, source);
    let link = driver
        .compile(vec![root], &mut symbols, &mut pre)
        .expect("compile");
    link.units[0].generated.bytes().expect("ABC bytes").to_vec()
}

fn pool_text(abc: &ash_abc_core::structured::Abc, idx: u32) -> String {
    abc.pool
        .strings
        .get(idx as usize)
        .map_or_else(String::new, |b| String::from_utf8_lossy(b).into_owned())
}

fn multiname_name(abc: &ash_abc_core::structured::Abc, mn: u32) -> String {
    match abc.pool.multinames.get(mn as usize) {
        Some(
            ash_abc_core::Multiname::QName { name, .. }
            | ash_abc_core::Multiname::QNameA { name, .. },
        ) => pool_text(abc, *name),
        _ => String::new(),
    }
}

#[test]
fn static_and_instance_same_name_emit_distinct_traits() {
    let bytes = compile_bytes(
        "package {\n\
         public class Probe {\n\
         public static var shared:uint = 0;\n\
         public var shared:int = 1;\n\
         public static function sf():int { return 1; }\n\
         public function sf():int { return 2; }\n\
         public function Probe() { shared = 10; Probe.shared = 20; }\n\
         }\n\
         }\n",
    );
    let abc = ash_abc_core::structured::decode_abc(&bytes).expect("structured decode");
    let inst = &abc.instances[0].traits;
    let stat = &abc.classes[0].traits;
    let has = |traits: &[ash_abc_core::structured::Trait], name: &str, tag: u8| {
        traits
            .iter()
            .any(|t| t.tag() == tag && multiname_name(&abc, t.name) == name)
    };
    // Slot tag 0: instance shared + static shared.
    assert!(has(inst, "shared", 0), "instance slot trait: {inst:?}");
    assert!(has(stat, "shared", 0), "static slot trait: {stat:?}");
    // Method tag 1: instance sf + static sf.
    assert!(has(inst, "sf", 1), "instance method trait: {inst:?}");
    assert!(has(stat, "sf", 1), "static method trait: {stat:?}");
    // Distinct slot ids per trait set.
    let slot_of = |traits: &[ash_abc_core::structured::Trait], name: &str| {
        traits
            .iter()
            .find(|t| multiname_name(&abc, t.name) == name)
            .map(|t| t.slot_or_disp)
    };
    assert_ne!(
        slot_of(inst, "shared"),
        slot_of(stat, "shared"),
        "instance and static slots are distinct trait sets"
    );
}
