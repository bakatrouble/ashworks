//! Bindable metadata retention at unit level (`[Bindable(event="…")]`
//! user-managed members and class-level): retained verbatim in the
//! unit ABC; PostLink strips in the optimized SWF.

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
    let root = Source::inline("T.as", mime::AS, source);
    let link = driver
        .compile(vec![root], &mut symbols, &mut pre)
        .expect("compile");
    link.units[0].generated.bytes().expect("ABC bytes").to_vec()
}

fn meta_table(bytes: &[u8]) -> Vec<(String, Vec<String>, Vec<String>)> {
    let abc = ash_abc_core::structured::decode_abc(bytes).expect("structured decode");
    let text = |idx: u32| {
        abc.pool
            .strings
            .get(idx as usize)
            .map_or_else(String::new, |b| String::from_utf8_lossy(b).into_owned())
    };
    abc.metadata
        .iter()
        .map(|e| {
            (
                text(e.name),
                e.keys.iter().map(|&k| text(k)).collect(),
                e.values.iter().map(|&v| text(v)).collect(),
            )
        })
        .collect()
}

fn meta_names_for(bytes: &[u8], trait_name: &str) -> Vec<String> {
    let abc = ash_abc_core::structured::decode_abc(bytes).expect("structured decode");
    let text = |idx: u32| {
        abc.pool
            .strings
            .get(idx as usize)
            .map_or_else(String::new, |b| String::from_utf8_lossy(b).into_owned())
    };
    let name_of = |mn: u32| match abc.pool.multinames.get(mn as usize) {
        Some(
            ash_abc_core::Multiname::QName { name, .. }
            | ash_abc_core::Multiname::QNameA { name, .. },
        ) => text(*name),
        _ => String::new(),
    };
    let mut found = Vec::new();
    for traits in [
        &abc.instances[0].traits,
        &abc.classes[0].traits,
        &abc.scripts[0].traits,
    ] {
        for t in traits {
            if name_of(t.name) == trait_name
                && let Some(list) = &t.metadata
            {
                found.extend(list.iter().map(|&i| text(abc.metadata[i as usize].name)));
            }
        }
    }
    found
}

fn trait_names_for_class(bytes: &[u8], class_name: &str) -> Vec<String> {
    let abc = ash_abc_core::structured::decode_abc(bytes).expect("structured decode");
    let text = |idx: u32| {
        abc.pool
            .strings
            .get(idx as usize)
            .map_or_else(String::new, |b| String::from_utf8_lossy(b).into_owned())
    };
    let name_of = |mn: u32| match abc.pool.multinames.get(mn as usize) {
        Some(
            ash_abc_core::Multiname::QName { name, .. }
            | ash_abc_core::Multiname::QNameA { name, .. },
        ) => text(*name),
        _ => String::new(),
    };
    for inst in &abc.instances {
        if name_of(inst.name) == class_name {
            return inst.traits.iter().map(|t| name_of(t.name)).collect();
        }
    }
    panic!("class {class_name} not in ABC");
}

/// Java `BindableSecondPassEvaluator.evaluate` (lines 216-219):
/// forwarders are generated only when the bindable class does not
/// already implement `IEventDispatcher` — here through an
/// in-program intermediate superclass (`Base`) whose own superclass
/// is the external `mx.core.Application` (an `EventDispatcher`
/// descendant). Skips without `FLEX_HOME` (external superclass map).
#[test]
fn bindable_subclass_of_inprogram_application_base_gets_no_forwarders() {
    if std::env::var("FLEX_HOME").unwrap_or_default().is_empty() {
        eprintln!("SKIP bindable in-program base: no FLEX_HOME");
        return;
    }
    let bytes = compile_bytes(
        "package { \
           public class Base extends mx.core.Application { public function Base() {} } \
           [Bindable] public class Doc extends Base { \
             public var title:String; public function Doc() {} } \
         }",
    );
    let names = trait_names_for_class(&bytes, "Doc");
    assert!(
        names.iter().any(|n| n == "title"),
        "bindable wrapper traits present: {names:?}"
    );
    for fwd in [
        "_bindingEventDispatcher",
        "addEventListener",
        "dispatchEvent",
        "hasEventListener",
        "removeEventListener",
        "willTrigger",
    ] {
        assert!(
            !names.iter().any(|n| n == fwd),
            "no forwarder trait {fwd}: {names:?}"
        );
    }
}

/// Same gate through a library interface's bases: `mx.core.
/// IPropertyChangeNotifier extends IEventDispatcher` (framework
/// source), so a direct implementor already implements
/// `IEventDispatcher` (`Info.implementsInterface` recurses through
/// interface bases, Info.java:323-330) and gets no forwarders —
/// no superclass link to `EventDispatcher` involved. Skips without
/// `FLEX_HOME` (library interface map).
#[test]
fn bindable_implementor_of_library_iedispatcher_subinterface_gets_no_forwarders() {
    if std::env::var("FLEX_HOME").unwrap_or_default().is_empty() {
        eprintln!("SKIP bindable library subinterface: no FLEX_HOME");
        return;
    }
    let bytes = compile_bytes(
        "package { \
           [Bindable] public class Doc implements mx.core.IPropertyChangeNotifier { \
             public var title:String; public function Doc() {} } \
         }",
    );
    let names = trait_names_for_class(&bytes, "Doc");
    assert!(
        names.iter().any(|n| n == "title"),
        "bindable wrapper traits present: {names:?}"
    );
    for fwd in [
        "_bindingEventDispatcher",
        "addEventListener",
        "dispatchEvent",
        "hasEventListener",
        "removeEventListener",
        "willTrigger",
    ] {
        assert!(
            !names.iter().any(|n| n == fwd),
            "no forwarder trait {fwd}: {names:?}"
        );
    }
}

#[test]
fn user_managed_bindable_event_is_retained_at_unit_level() {
    // Reference probe (mxmlc 4.16.1, as3-y-bindable2-00 BE2 shape):
    // `[Bindable(event="change")]` on a var IS retained in the unit
    // ABC (one deduped metadata info on the trait); only the
    // optimized SWF strips it at PostLink. Bare `[Bindable]` stays
    // consumed (synthesized propertyChange form instead).
    let bytes = compile_bytes(
        "package { public class T { [Bindable(event=\"change\")] public var title:String; public function T() {} } }",
    );
    let table = meta_table(&bytes);
    assert_eq!(table.len(), 1, "one retained entry: {table:?}");
    assert_eq!(table[0].0, "Bindable");
    assert_eq!(table[0].1, vec!["event".to_string()]);
    assert_eq!(table[0].2, vec!["change".to_string()]);
    assert_eq!(
        meta_names_for(&bytes, "title"),
        vec!["Bindable".to_string()]
    );
}

/// Wrapped-var metadata shaping (mu-as-deprecated): the var's
/// `[Inspectable]` patches onto the generated getter beside the
/// synthesized `[Bindable]`, leaving the backing slot bare.
#[test]
fn wrapped_var_metadata_moves_to_generated_getter() {
    let bytes = compile_bytes(
        "package { [Bindable] public class T { [Inspectable(defaultValue=\"x\")] public var name:String; public function T() {} } }",
    );
    let mut on_getter = meta_names_for(&bytes, "name");
    on_getter.sort();
    assert_eq!(
        on_getter,
        vec!["Bindable".to_string(), "Inspectable".to_string()],
        "getter carries both synthesized Bindable and moved Inspectable"
    );
    // No other trait (in particular not the backing slot) carries
    // Inspectable.
    let abc = ash_abc_core::structured::decode_abc(&bytes).expect("structured decode");
    let text = |idx: u32| {
        abc.pool
            .strings
            .get(idx as usize)
            .map_or_else(String::new, |b| String::from_utf8_lossy(b).into_owned())
    };
    let name_of = |mn: u32| match abc.pool.multinames.get(mn as usize) {
        Some(
            ash_abc_core::Multiname::QName { name, .. }
            | ash_abc_core::Multiname::QNameA { name, .. },
        ) => text(*name),
        _ => String::new(),
    };
    for traits in [&abc.instances[0].traits, &abc.classes[0].traits] {
        for t in traits {
            let metas: Vec<String> = match &t.metadata {
                Some(list) => list
                    .iter()
                    .map(|&i| text(abc.metadata[i as usize].name))
                    .collect(),
                None => Vec::new(),
            };
            if metas.iter().any(|m| m == "Inspectable") {
                assert_eq!(name_of(t.name), "name", "Inspectable only on getter");
                assert_eq!(t.tag(), 2, "Inspectable on the getter trait (tag 2)");
            }
        }
    }
}

#[test]
fn class_level_bindable_event_is_retained_on_script_trait() {
    // Class-level `[Bindable(event="change")]` (CB probe shape):
    // retained on the script/class trait (kind 0x44), members carry
    // no Bindable, and no accessors are generated for the var.
    let bytes = compile_bytes(
        "package { [Bindable(event=\"change\")] public class T { public var title:String; public function T() {} } }",
    );
    let table = meta_table(&bytes);
    assert_eq!(table.len(), 1, "one retained entry: {table:?}");
    assert_eq!(table[0].0, "Bindable");
    assert_eq!(table[0].2, vec!["change".to_string()]);
    assert_eq!(meta_names_for(&bytes, "T"), vec!["Bindable".to_string()]);
    assert!(meta_names_for(&bytes, "title").is_empty());
    // No generated accessors: the var stays a plain slot trait.
    let abc = ash_abc_core::structured::decode_abc(&bytes).expect("structured decode");
    let name_of = |mn: u32| match abc.pool.multinames.get(mn as usize) {
        Some(
            ash_abc_core::Multiname::QName { name, .. }
            | ash_abc_core::Multiname::QNameA { name, .. },
        ) => String::from_utf8_lossy(
            abc.pool
                .strings
                .get(*name as usize)
                .map_or(&[][..], Vec::as_slice),
        )
        .into_owned(),
        _ => String::new(),
    };
    let tags: Vec<u8> = abc.instances[0]
        .traits
        .iter()
        .filter(|t| name_of(t.name) == "title")
        .map(ash_abc_core::structured::Trait::tag)
        .collect();
    assert_eq!(tags, vec![0], "plain var slot only: {tags:?}");
}
