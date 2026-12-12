//! Bare `Vector` scope-set ordering (`__AS3__.vec` appended last,
//! per the reference `-optimize=false` pool order).

use super::emitter_helpers::{emit_src, ruffle_abc};

/// `(kind, uri)` parts of every namespace set in a Ruffle pool.
fn ns_set_parts(pool: &swf::avm2::types::ConstantPool) -> Vec<Vec<(String, String)>> {
    use swf::avm2::types::Namespace;
    let str_at = |raw: u32| -> Option<String> {
        let at = usize::try_from(raw.checked_sub(1)?).ok()?;
        Some(String::from_utf8_lossy(pool.strings.get(at)?).into_owned())
    };
    let part = |raw: u32| -> Option<(String, String)> {
        let at = usize::try_from(raw.checked_sub(1)?).ok()?;
        let (kind, uri_raw) = match pool.namespaces.get(at)? {
            Namespace::Namespace(s) => ("Namespace", s.0),
            Namespace::Package(s) => ("Package", s.0),
            Namespace::PackageInternal(s) => ("PackageInternal", s.0),
            Namespace::Protected(s) => ("Protected", s.0),
            Namespace::Explicit(s) => ("Explicit", s.0),
            Namespace::StaticProtected(s) => ("StaticProtected", s.0),
            Namespace::Private(s) => ("Private", s.0),
        };
        Some((kind.to_string(), str_at(uri_raw)?))
    };
    pool.namespace_sets
        .iter()
        .map(|set| set.iter().filter_map(|idx| part(idx.0)).collect::<Vec<_>>())
        .collect()
}

#[test]
fn vector_scope_set_appends_vec_last() {
    // Bare `Vector.<T>` construction searches the scope set with
    // `Package("__AS3__.vec")` appended last (reference
    // `-optimize=false` pool order).
    let (bytes, _stats) = emit_src(
        r"package {
            public class T {
                public var out:Object;
                public function run():void {
                    var a:Vector.<int> = new Vector.<int>();
                    out = a;
                }
            }
        }",
    );
    let file = ruffle_abc(&bytes);
    let sets = ns_set_parts(&file.constant_pool);
    let vec_sets: Vec<_> = sets
        .iter()
        .filter(|s| {
            s.iter()
                .any(|p| p == &("Package".to_string(), "__AS3__.vec".to_string()))
        })
        .collect();
    assert!(!vec_sets.is_empty(), "a Vector scope set exists: {sets:?}");
    for set in &vec_sets {
        assert_eq!(
            set.last(),
            Some(&("Package".to_string(), "__AS3__.vec".to_string())),
            "vec namespace last in {set:?}"
        );
    }
}
