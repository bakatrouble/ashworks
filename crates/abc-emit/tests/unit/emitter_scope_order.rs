//! Static-protected scope-set segment order (probe-pinned on the
//! generated SystemManager unit of the debug build).

use super::emitter_fixtures::ruffle_abc;
use ash_abc_emit::Emitter;
use swf::avm2::types::Index;

fn emit_debug(src: &str) -> Vec<u8> {
    let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    em.finish()
}

/// All ns-set entries as `(kind_name, uri)` strings.
fn ns_set_entries(bytes: &[u8]) -> Vec<Vec<(String, String)>> {
    use swf::avm2::types::Namespace;
    let file = ruffle_abc(bytes);
    let pool = &file.constant_pool;
    let uri_of = |i: &Index<String>| -> String {
        let idx = i.0;
        if idx == 0 {
            "<null>".to_string()
        } else {
            String::from_utf8_lossy(&pool.strings[idx as usize - 1]).to_string()
        }
    };
    let describe = |ns: &Namespace| -> (String, String) {
        match ns {
            Namespace::Namespace(i) => ("Namespace".into(), uri_of(i)),
            Namespace::Package(i) => ("Package".into(), uri_of(i)),
            Namespace::PackageInternal(i) => ("PackageInternal".into(), uri_of(i)),
            Namespace::Protected(i) => ("Protected".into(), uri_of(i)),
            Namespace::Explicit(i) => ("Explicit".into(), uri_of(i)),
            Namespace::StaticProtected(i) => ("StaticProtected".into(), uri_of(i)),
            Namespace::Private(i) => ("Private".into(), uri_of(i)),
        }
    };
    pool.namespace_sets
        .iter()
        .filter(|set| !set.is_empty())
        .map(|set| {
            set.iter()
                .map(|i| describe(&pool.namespaces[i.0 as usize - 1]))
                .collect()
        })
        .collect()
}

/// The static-protected segment (self + ancestors) interns in
/// hierarchy order — self, direct base, then outward — not URI
/// sorted. Probe-pinned on the generated SystemManager unit of the
/// debug build (ref pool: mx.managers:SystemManager before the
/// flash.display chain).
#[test]
fn static_protected_segment_interns_hierarchy_order() {
    let bytes = emit_debug(
        "package {\n\
public class Base {\npublic var fld:String;\npublic function Base() {}\n}\n\
public class Mid extends Base {\npublic function Mid() {}\n}\n\
public class Main extends Mid {\n\
public function f():String {\n\
var g = function():String { return this.fld; };\n\
return g();\n\
}\n\
public function Main() {}\n}\n}\n",
    );
    let sets = ns_set_entries(&bytes);
    let segment = sets
        .iter()
        .find_map(|set| {
            let uris: Vec<String> = set
                .iter()
                .filter(|(kind, _)| kind == "StaticProtected")
                .map(|(_, uri)| uri.clone())
                .collect();
            (!uris.is_empty()).then_some(uris)
        })
        .expect("scope set with static-protected segment");
    assert_eq!(
        segment,
        ["Main".to_string(), "Mid".to_string(), "Base".to_string()],
        "self, direct base, grandbase: {sets:?}"
    );
}
