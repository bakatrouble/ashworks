//! Synthetic check of the string-literal-qualifier rule
//! (`"uri"::name`): the multiname is a plain-`Namespace(uri)` QName
//! (`ActionBlockEmitter.addNamespace` default branch,
//! `ActionBlockEmitter.java:583-605`, for a `NamespaceValue` whose
//! package flag was never set — the shape
//! `AbstractSyntaxTreeUtil.generateResolvedIdentifier` builds at
//! `AbstractSyntaxTreeUtil.java:922-937`), while an imported bare
//! identifier keeps the `PackageNamespace` kind. `new "uri"::C()`
//! must emit `findpropstrict` + `constructprop` on that QName.

use super::emitter_helpers::{emit_src, qname_parts, ruffle_abc};
use swf::avm2::types::Op;

fn construct_qname(src: &str) -> (String, String, String) {
    let (bytes, _) = emit_src(src);
    let abc = ruffle_abc(&bytes);
    let pool = &abc.constant_pool;
    for body in &abc.method_bodies {
        let mut reader = swf::avm2::read::Reader::new(&body.code);
        while let Ok(op) = reader.read_op() {
            if let Op::ConstructProp { index, .. } = op {
                return qname_parts(pool, index).expect("constructprop QName");
            }
        }
    }
    panic!("no constructprop emitted");
}

#[test]
fn literal_qualifier_new_uses_plain_namespace_qname() {
    let got = construct_qname(
        r#"package {
            public class C {
                public function make():* {
                    return new "mx.styles"::CSSStyleDeclaration(null, null);
                }
            }
        }"#,
    );
    assert_eq!(
        got,
        (
            "Namespace".to_string(),
            "mx.styles".to_string(),
            "CSSStyleDeclaration".to_string()
        ),
        "string-qualified constructor must resolve as QName(Namespace(uri):name)"
    );
}

#[test]
fn imported_bare_new_keeps_package_qname() {
    let got = construct_qname(
        r"package {
            import mx.styles.CSSStyleDeclaration;
            public class C {
                public function make():* {
                    return new CSSStyleDeclaration(null, null);
                }
            }
        }",
    );
    assert_eq!(
        got,
        (
            "Package".to_string(),
            "mx.styles".to_string(),
            "CSSStyleDeclaration".to_string()
        ),
        "imported bare constructor keeps PackageNamespace(kind)"
    );
}
