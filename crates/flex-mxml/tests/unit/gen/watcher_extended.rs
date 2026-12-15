//! Extended watcher slice: literal sources, class-static leaves,
//! and written `FunctionReturnWatcher`s (Java
//! `DataBindingFirstPassEvaluator` + `WatcherSetupUtil.vm`).
//! Synthetic model only; shapes mirror the currency/number
//! formatter corpus cases (static const leaf, literal leaf, style
//! method) without naming them.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::sync::Arc;

use flex_mxml::r#gen::{ComponentInfo, ComponentModel, PropertyInfo};
use flex_mxml::{GenOptions, generate, parse};

/// Root class carries a style method; `mx.formatters.Fmt` carries
/// a static const leaf and a writable static bindable leaf;
/// `spark.components.Label` a plain text property.
#[derive(Debug)]
struct ExtendedModel;

impl ComponentModel for ExtendedModel {
    fn class_exists(&self, q: &str) -> bool {
        matches!(
            q,
            "spark.components.Group"
                | "spark.components.Label"
                | "mx.formatters.CurrencyFormatter"
                | "flash.globalization.NationalDigitsType"
        )
    }

    fn component_info(&self, q: &str) -> Option<ComponentInfo> {
        let mut info = ComponentInfo::default();
        match q {
            "spark.components.Group" => {
                info.methods.insert("getStyle".into());
                info.style_methods.insert("getStyle".into());
                info.properties.insert(
                    "label".into(),
                    PropertyInfo {
                        type_name: Some("Object".into()),
                        writable: true,
                        bindable: true,
                        bindable_events: vec![("propertyChange".to_string(), true)],
                        ..Default::default()
                    },
                );
            }
            "mx.formatters.CurrencyFormatter" => {
                info.properties.insert(
                    "digitsType".into(),
                    PropertyInfo {
                        type_name: Some("String".into()),
                        writable: true,
                        bindable: true,
                        bindable_events: vec![("change".to_string(), true)],
                        ..Default::default()
                    },
                );
            }
            "flash.globalization.NationalDigitsType" => {
                info.properties.insert(
                    "CHAM".into(),
                    PropertyInfo {
                        type_name: Some("String".into()),
                        writable: false,
                        bindable: true,
                        bindable_events: vec![("propertyChange".to_string(), true)],
                        is_const: true,
                        is_static: true,
                        ..Default::default()
                    },
                );
            }
            "spark.components.Label" => {
                info.properties.insert(
                    "text".into(),
                    PropertyInfo {
                        type_name: Some("String".into()),
                        writable: true,
                        ..Default::default()
                    },
                );
            }
            _ => return None,
        }
        Some(info)
    }
}

fn chains(doc_text: &str) -> Option<Vec<(usize, Vec<String>)>> {
    let doc = parse(doc_text).unwrap();
    let mut opts = GenOptions::new("", "WatcherExt");
    opts.component_model = Some(Arc::new(ExtendedModel));
    generate(&doc, &opts).unwrap().watcher_chains
}

#[test]
fn literal_and_static_const_sources_consume_one_suppressed_id() {
    // Binding 0 (`NationalDigitsType.CHAM`, imported class static
    // const) creates a suppressed root watcher id 0 and writes
    // nothing; binding 1 (`fmt.digitsType`) takes ids 1/2; binding
    // 2 (literal `1`) creates nothing.
    let got = chains(
        "<s:Group xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:Script><![CDATA[import flash.globalization.NationalDigitsType;]]></fx:Script>\
         <fx:Declarations><mx:CurrencyFormatter id=\"fmt\" xmlns:mx=\"library://ns.adobe.com/flex/mx\"/></fx:Declarations>\
         <s:Label id=\"other\" text=\"{NationalDigitsType.CHAM}\"/>\
         <s:Label id=\"other2\" text=\"{fmt.digitsType}\"/>\
         <s:Label id=\"other3\" text=\"{1}\"/>\
         </s:Group>",
    );
    let got = got.expect("chains eligible");
    assert!(
        got.contains(&(
            0,
            vec![
                "~suppressed~flash\u{1}globalization\u{1}NationalDigitsType\u{1}CHAM:0".to_string()
            ]
        )),
        "binding 0 must be the suppressed class.member root at id 0: {got:?}"
    );
    assert!(
        got.iter().all(|(bid, _)| *bid != 2),
        "literal binding 2 writes no chain: {got:?}"
    );
    assert!(
        got.contains(&(
            1,
            vec![
                "fmt@propertyChange:1".to_string(),
                "digitsType@change:2".to_string()
            ]
        )),
        "binding 1 chains keep ids 1/2 after the suppressed root: {got:?}"
    );
}

#[test]
fn style_method_call_is_a_written_function_return_watcher() {
    // `{getStyle('locale')}` on a root whose class declares
    // `[Bindable(style="true")] getStyle`: the FR watcher writes
    // itself with the style suffix (`FunctionReturnWatcher.java:43-46`,
    // `WatcherSetupUtil.vm:119-121`).
    let got = chains(
        "<s:Group xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:Label id=\"getLocale\" text=\"{getStyle('locale')}\"/>\
         </s:Group>",
    );
    let got = got.expect("chains eligible");
    assert_eq!(
        got,
        vec![(0, vec!["~getStyle~-~s~\"locale\":0".to_string()])],
        "style FR chain: {got:?}"
    );
}
