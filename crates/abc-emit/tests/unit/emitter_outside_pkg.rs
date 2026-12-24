//! Outside-`package` class resolution in single-package files:
//! file-internal definitions after the package block absorb into
//! that package's script at emission, so same-file type
//! references must resolve to the same package namespace as the
//! emitted class trait (a mismatched parameter class fails
//! lookup at runtime when the trait type is resolved).

use super::emitter_fixtures::{emit_src, ruffle_abc};
use swf::avm2::types::{AbcFile, Index, Multiname, Namespace, TraitKind};

fn qname_ns_uri(abc: &AbcFile, multiname: &Multiname) -> String {
    let Multiname::QName { namespace: ns, .. } = multiname else {
        panic!("expected QName: {multiname:?}");
    };
    let uri_idx = match &abc.constant_pool.namespaces[(ns.0 - 1) as usize] {
        Namespace::Namespace(i)
        | Namespace::Package(i)
        | Namespace::PackageInternal(i)
        | Namespace::Protected(i)
        | Namespace::Explicit(i)
        | Namespace::StaticProtected(i)
        | Namespace::Private(i) => i,
    };
    String::from_utf8_lossy(&abc.constant_pool.strings[(uri_idx.0 - 1) as usize]).into_owned()
}

fn multiname_local(abc: &AbcFile, index: Index<Multiname>) -> String {
    match &abc.constant_pool.multinames[(index.0 - 1) as usize] {
        Multiname::QName { name, .. } => {
            String::from_utf8_lossy(&abc.constant_pool.strings[(name.0 - 1) as usize]).into_owned()
        }
        other => panic!("expected QName: {other:?}"),
    }
}

#[test]
fn outside_package_class_resolves_under_unit_package() {
    let (bytes, _) = emit_src(
        r"package foo {
            public class A {
                private var _items: Vector.<B>;
                public function make():Object {
                    this._items = new Vector.<B>();
                    return new B();
                }
            }
        }
        class B {
        }",
    );
    let abc = ruffle_abc(&bytes);
    let b_instance = abc
        .instances
        .iter()
        .find(|inst| multiname_local(&abc, inst.name) == "B")
        .expect("B instance");
    let b_class = &abc.constant_pool.multinames[(b_instance.name.0 - 1) as usize];
    assert_eq!(qname_ns_uri(&abc, b_class), "foo");
    let a_instance = abc
        .instances
        .iter()
        .find(|inst| multiname_local(&abc, inst.name) == "A")
        .expect("A instance");
    let items_trait = a_instance
        .traits
        .iter()
        .find(|t| multiname_local(&abc, t.name) == "_items")
        .expect("_items trait");
    let TraitKind::Slot { type_name, .. } = items_trait.kind else {
        panic!("_items must be a slot: {:?}", items_trait.kind);
    };
    let Multiname::TypeName { parameters, .. } =
        &abc.constant_pool.multinames[(type_name.0 - 1) as usize]
    else {
        panic!("_items type must be Vector.<B>");
    };
    let param = &abc.constant_pool.multinames[(parameters[0].0 - 1) as usize];
    assert_eq!(qname_ns_uri(&abc, param), "foo");
}
