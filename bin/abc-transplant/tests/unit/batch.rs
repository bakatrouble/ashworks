// SPDX-License-Identifier: LGPL-3.0-or-later

use crate::common::{body, idx_class, idx_method, idx_mn, idx_ns, idx_string, method};
use abc_transplant::axis::Remap;
use abc_transplant::cast;
use abc_transplant::delete::Valve;
use abc_transplant::delete::{delete_scripts_inner, fresh_classes, scripts_defining};
use abc_transplant::merge::{
    MergeReport, merge_bodies, merge_pool, merge_tables, reorganize_classes,
    transplant_replace_batch,
};
use abc_transplant::render_symbolic_abc;
use std::collections::{HashMap, HashSet};
use swf::avm2::types::{
    AbcFile, Class, ConstantPool, Instance, Multiname, Namespace, Script, Trait, TraitKind,
};

fn tclass(name: u32, ci: u32) -> Trait {
    Trait {
        name: idx_mn(name),
        kind: TraitKind::Class {
            slot_id: 1,
            class: idx_class(ci),
        },
        metadata: vec![],
        is_final: false,
        is_override: false,
    }
}

fn two_class_app() -> AbcFile {
    AbcFile {
        major_version: 46,
        minor_version: 16,
        constant_pool: ConstantPool {
            ints: vec![],
            uints: vec![],
            doubles: vec![],
            strings: vec![
                b"pkg".to_vec(),
                b"Foo".to_vec(),
                b"Bar".to_vec(),
                b"init".to_vec(),
            ],
            namespaces: vec![Namespace::Package(idx_string(1))],
            namespace_sets: vec![],
            multinames: vec![
                Multiname::QName {
                    namespace: idx_ns(1),
                    name: idx_string(2),
                },
                Multiname::QName {
                    namespace: idx_ns(1),
                    name: idx_string(3),
                },
            ],
        },
        methods: vec![method(4), method(4), method(4), method(4)],
        metadata: vec![],
        instances: vec![
            Instance {
                name: idx_mn(1),
                super_name: idx_mn(0),
                is_sealed: true,
                is_final: false,
                is_interface: false,
                protected_namespace: None,
                interfaces: vec![],
                init_method: idx_method(1),
                traits: vec![],
            },
            Instance {
                name: idx_mn(2),
                super_name: idx_mn(0),
                is_sealed: true,
                is_final: false,
                is_interface: false,
                protected_namespace: None,
                interfaces: vec![],
                init_method: idx_method(3),
                traits: vec![],
            },
        ],
        classes: vec![
            Class {
                init_method: idx_method(1),
                traits: vec![],
            },
            Class {
                init_method: idx_method(3),
                traits: vec![],
            },
        ],
        scripts: vec![
            Script {
                init_method: idx_method(0),
                traits: vec![tclass(1, 0)],
            },
            Script {
                init_method: idx_method(2),
                traits: vec![tclass(2, 1)],
            },
        ],
        method_bodies: vec![
            body(0, vec![0x58, 0x00]),
            body(1, vec![]),
            body(2, vec![0x58, 0x01]),
            body(3, vec![]),
        ],
    }
}

fn fresh_foo() -> AbcFile {
    AbcFile {
        major_version: 46,
        minor_version: 16,
        constant_pool: ConstantPool {
            ints: vec![],
            uints: vec![],
            doubles: vec![],
            strings: vec![
                b"pkg".to_vec(),
                b"Foo".to_vec(),
                b"freshFoo".to_vec(),
                b"init".to_vec(),
            ],
            namespaces: vec![Namespace::Package(idx_string(1))],
            namespace_sets: vec![],
            multinames: vec![Multiname::QName {
                namespace: idx_ns(1),
                name: idx_string(2),
            }],
        },
        methods: vec![method(4), method(4)],
        metadata: vec![],
        instances: vec![Instance {
            name: idx_mn(1),
            super_name: idx_mn(0),
            is_sealed: true,
            is_final: false,
            is_interface: false,
            protected_namespace: None,
            interfaces: vec![],
            init_method: idx_method(1),
            traits: vec![],
        }],
        classes: vec![Class {
            init_method: idx_method(1),
            traits: vec![],
        }],
        scripts: vec![Script {
            init_method: idx_method(0),
            traits: vec![tclass(1, 0)],
        }],
        method_bodies: vec![body(0, vec![0x58, 0x00, 0x2c, 0x03]), body(1, vec![])],
    }
}

fn fresh_bar() -> AbcFile {
    AbcFile {
        major_version: 46,
        minor_version: 16,
        constant_pool: ConstantPool {
            ints: vec![],
            uints: vec![],
            doubles: vec![],
            strings: vec![
                b"pkg".to_vec(),
                b"Bar".to_vec(),
                b"freshBar".to_vec(),
                b"init".to_vec(),
            ],
            namespaces: vec![Namespace::Package(idx_string(1))],
            namespace_sets: vec![],
            multinames: vec![Multiname::QName {
                namespace: idx_ns(1),
                name: idx_string(2),
            }],
        },
        methods: vec![method(4), method(4)],
        metadata: vec![],
        instances: vec![Instance {
            name: idx_mn(1),
            super_name: idx_mn(0),
            is_sealed: true,
            is_final: false,
            is_interface: false,
            protected_namespace: None,
            interfaces: vec![],
            init_method: idx_method(1),
            traits: vec![],
        }],
        classes: vec![Class {
            init_method: idx_method(1),
            traits: vec![],
        }],
        scripts: vec![Script {
            init_method: idx_method(0),
            traits: vec![tclass(1, 0)],
        }],
        method_bodies: vec![body(0, vec![0x58, 0x00, 0x2c, 0x03]), body(1, vec![])],
    }
}

// Old per-file path, kept here as the reference implementation.
// Production code has no sequential fallback; this copy exists only for tests.
#[allow(
    clippy::too_many_lines,
    reason = "reference copy of the pre-batch per-file transplant"
)]
fn reference_transplant_replace(app: &mut AbcFile, fresh: &AbcFile) -> Result<MergeReport, Valve> {
    if (app.major_version, app.minor_version) != (fresh.major_version, fresh.minor_version) {
        return Err(Valve::VersionMismatch {
            app: (app.major_version, app.minor_version),
            fresh: (fresh.major_version, fresh.minor_version),
        });
    }
    let wanted = fresh_classes(fresh);
    let targets = scripts_defining(app, &wanted);
    let old_script = targets.iter().copied().min();
    let mut old_class: Option<u32> = None;
    for &si in &targets {
        for t in &app.scripts[si].traits {
            if let TraitKind::Class { class, .. } = &t.kind {
                old_class = Some(old_class.map_or(class.as_u30(), |m| m.min(class.as_u30())));
            }
        }
    }
    let removed_scripts = targets.len();
    let mut work = app.clone();
    let rep = if targets.is_empty() {
        abc_transplant::delete::TransplantReport::default()
    } else {
        delete_scripts_inner(&mut work, &targets)?
    };
    let mut maps = abc_transplant::merge::MergeMaps::default();
    merge_pool(&mut work, fresh, &mut maps)?;
    let (added_scripts, added_classes) = merge_tables(&mut work, fresh, &mut maps)?;
    let added_methods = maps.methods.len();
    merge_bodies(&mut work, fresh, &maps)?;
    let added_bodies = fresh.method_bodies.len();
    if let Some(old) = old_script {
        let take: HashSet<usize> = added_scripts.iter().copied().collect();
        let mut moved = Vec::with_capacity(added_scripts.len());
        let mut kept = Vec::with_capacity(work.scripts.len());
        for (idx, s) in work.scripts.drain(..).enumerate() {
            if take.contains(&idx) {
                moved.push(s);
            } else {
                kept.push(s);
            }
        }
        work.scripts = kept;
        for (i, s) in moved.into_iter().enumerate() {
            work.scripts.insert(old + i, s);
        }
    }
    if let Some(old_c) = old_class {
        let mut added_sorted: Vec<u32> = added_classes.iter().map(|&c| cast::to_u32(c)).collect();
        added_sorted.sort_unstable();
        let total = cast::to_u32(work.classes.len());
        let mut remap: HashMap<u32, u32> = HashMap::new();
        let mut used: HashSet<u32> = HashSet::new();
        for (i, &c) in added_sorted.iter().enumerate() {
            let v = old_c + cast::to_u32(i);
            remap.insert(c, v);
            used.insert(v);
        }
        let mut start = old_c;
        for i in old_c..total {
            if remap.contains_key(&i) {
                continue;
            }
            while !used.insert(start) {
                start += 1;
            }
            remap.insert(i, start);
            start += 1;
        }
        reorganize_classes(&mut work, &Remap::permutation(&remap))?;
    }
    abc_transplant::verify::verify_abc(&work, app)?;
    let rep = MergeReport {
        removed_scripts,
        removed_classes: rep.removed_classes,
        removed_methods: rep.removed_methods,
        added_scripts: added_scripts.len(),
        added_classes: added_classes.len(),
        added_methods,
        added_bodies,
    };
    *app = work;
    Ok(rep)
}

#[test]
fn batch_two_matches_sequential_dump() {
    let mut batched = two_class_app();
    let mut sequential = two_class_app();
    let foo = fresh_foo();
    let bar = fresh_bar();
    let batch_reps = transplant_replace_batch(&mut batched, &[&foo, &bar]).expect("batch");
    let ref_foo = reference_transplant_replace(&mut sequential, &foo).expect("ref foo");
    let ref_bar = reference_transplant_replace(&mut sequential, &bar).expect("ref bar");
    assert_eq!(
        render_symbolic_abc(&batched),
        render_symbolic_abc(&sequential)
    );
    assert_eq!(batch_reps.len(), 2);
    for (b, r) in batch_reps.iter().zip([ref_foo, ref_bar]) {
        assert_eq!(b.added_scripts, r.added_scripts);
        assert_eq!(b.added_classes, r.added_classes);
        assert_eq!(b.added_methods, r.added_methods);
        assert_eq!(b.added_bodies, r.added_bodies);
    }
}

#[test]
fn batch_script_and_class_order_match_reference() {
    let mut batched = two_class_app();
    let mut sequential = two_class_app();
    let foo = fresh_foo();
    let bar = fresh_bar();
    transplant_replace_batch(&mut batched, &[&foo, &bar]).expect("batch");
    reference_transplant_replace(&mut sequential, &foo).expect("ref foo");
    reference_transplant_replace(&mut sequential, &bar).expect("ref bar");
    // render_symbolic_abc is symbolic (pool/method-order stable) but lists scripts and
    // classes in table order, so these sections pin the orders exactly.
    let order_lines = |dump: &str, prefix: &str| -> Vec<String> {
        dump.lines()
            .filter(|l| l.starts_with(prefix))
            .map(str::to_string)
            .collect()
    };
    let b_dump = render_symbolic_abc(&batched);
    let s_dump = render_symbolic_abc(&sequential);
    assert_eq!(
        order_lines(&b_dump, "script#"),
        order_lines(&s_dump, "script#")
    );
    assert_eq!(
        order_lines(&b_dump, "class#"),
        order_lines(&s_dump, "class#")
    );
}
