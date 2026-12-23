//! Script-trait metadata mint order: the reference
//! `ActionBlockEmitter.FinishProgram` (`ActionBlockEmitter.java:2837`,
//! called at `CodeGenerator.java:4070` after the `$init`
//! `FinishMethod`) emits script traits — and mints their metadata
//! strings — only after the whole `$init` body, including every
//! class-publish dance. Metadata therefore interns after strings
//! minted by later items' class builds, not at its definition site.

use super::emitter_fixtures::emit_src;
use super::emitter_metadata::{find_trait, pool_str};
use ash_abc_core::structured::{Abc, decode_abc};

fn decoded(src: &str) -> Abc {
    let (bytes, _stats) = emit_src(src);
    decode_abc(&bytes).expect("structured decode")
}

/// First pool index of `needle` (raw string index space).
fn string_pos(abc: &Abc, needle: &str) -> usize {
    abc.pool
        .strings
        .iter()
        .position(|b| String::from_utf8_lossy(b) == needle)
        .unwrap_or_else(|| panic!("{needle:?} not in pool: {:?}", abc.pool.strings))
}

#[test]
fn class_script_metadata_mints_after_later_class_bodies() {
    let src = r#"package {
[Frame(extraClass="Xy")]
public class Aaa { public function Aaa() {} }
public class Bbb { public function Bbb() {} }
}"#;
    let abc = decoded(src);
    // `Bbb`'s name string mints inside its class build, which runs
    // after `Aaa`'s `$init` publish dance; `Aaa`'s `[Frame]` metadata
    // strings mint at program finish, after both.
    let bbb = string_pos(&abc, "Bbb");
    for needle in ["Frame", "extraClass", "Xy"] {
        let pos = string_pos(&abc, needle);
        assert!(
            pos > bbb,
            "{needle} (pool {pos}) must mint after Bbb (pool {bbb})"
        );
    }
    // Symbolic attachment survives the deferral.
    let t = find_trait(&abc, &abc.scripts[0].traits, "Aaa");
    let list = t.metadata.as_ref().expect("script trait carries metadata");
    assert_eq!(list.len(), 1);
    let entry = &abc.metadata[list[0] as usize];
    assert_eq!(pool_str(&abc, entry.name), "Frame");
    assert_eq!(pool_str(&abc, entry.keys[0]), "extraClass");
    assert_eq!(pool_str(&abc, entry.values[0]), "Xy");
}

#[test]
fn script_var_metadata_mints_after_later_class_bodies() {
    let src = r"package {
[Marker]
public var vvv:int;
public class Bbb { public function Bbb() {} }
}";
    let abc = decoded(src);
    let bbb = string_pos(&abc, "Bbb");
    let marker = string_pos(&abc, "Marker");
    assert!(
        marker > bbb,
        "Marker (pool {marker}) must mint after Bbb (pool {bbb})"
    );
    let t = find_trait(&abc, &abc.scripts[0].traits, "vvv");
    let list = t.metadata.as_ref().expect("script var carries metadata");
    assert_eq!(list.len(), 1);
    assert_eq!(
        pool_str(&abc, abc.metadata[list[0] as usize].name),
        "Marker"
    );
}
