//! Ancestry/metadata resolution replacing exact class/function-name
//! tables (FLEX-68): synthetic census rows drive emission, never the
//! class or event name. Each test pairs a renamed synthetic class with
//! census metadata that the old name-keyed branches would miss (or
//! wrongly match).

use std::sync::Arc;

use flex_mxml::r#gen::{ComponentInfo, ComponentModel, PackageClassCheck};
use flex_mxml::{GenOptions, generate, parse};

#[derive(Debug, Default)]
struct TableModel {
    /// qname → ancestry set the synthetic census reports.
    ancestors: Vec<(&'static str, Vec<&'static str>)>,
    /// qname → `(event name, type)` `[Event]` rows.
    events: Vec<(&'static str, Vec<(&'static str, &'static str)>)>,
    /// qname → `[Frame(factoryClass)]` value the census reports.
    frame_factory: Vec<(&'static str, &'static str)>,
}

impl ComponentModel for TableModel {
    fn class_exists(&self, qname: &str) -> bool {
        self.ancestors.iter().any(|(q, _)| *q == qname)
            || self.events.iter().any(|(q, _)| *q == qname)
            || qname == "spark.components.Application"
            || qname == "mx.core.Application"
    }

    fn component_info(&self, qname: &str) -> Option<ComponentInfo> {
        let mut info = ComponentInfo::default();
        let mut known = qname == "spark.components.Application" || qname == "mx.core.Application";
        if let Some((_, ancestors)) = self.ancestors.iter().find(|(q, _)| *q == qname) {
            known = true;
            info.ancestors
                .extend(ancestors.iter().map(|s| (*s).to_string()));
        }
        if let Some((_, events)) = self.events.iter().find(|(q, _)| *q == qname) {
            known = true;
            for (name, ty) in events {
                info.events.insert((*name).to_string());
                info.event_types
                    .insert((*name).to_string(), (*ty).to_string());
            }
        }
        if let Some((_, factory)) = self.frame_factory.iter().find(|(q, _)| *q == qname) {
            known = true;
            info.frame_factory_class = Some((*factory).to_string());
        }
        known.then_some(info)
    }
}

fn opts(model: TableModel, class: &str) -> GenOptions {
    let mut opts = GenOptions::new("", class);
    opts.component_model = Some(Arc::new(model));
    opts
}

/// A renamed handler class whose harvested `[Event(name="ping",
/// type="Object")]` row types the generated method — the
/// `mx.states.SetEventHandler` shape (`SetEventHandler.as:48`) with a
/// different event name, resolved from the census table
/// (`TypeTable.EventListHelper`), never from the literal name.
#[test]
fn renamed_event_resolves_from_harvested_event_table() {
    let doc = parse(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:e=\"com.example.*\">\
         <e:MyHandler ping=\"doPing(event)\"/>\
         </s:Application>",
    )
    .unwrap();
    let model = TableModel {
        events: vec![("com.example.MyHandler", vec![("ping", "Object")])],
        ..Default::default()
    };
    let mut gen_opts = opts(model, "RenamedPing");
    gen_opts = gen_opts.with_package_classes(PackageClassCheck::new(|q: &str| {
        q == "com.example.MyHandler"
    }));
    let code = generate(&doc, &gen_opts)
        .unwrap_or_else(|err| panic!("generate must succeed: {err}"))
        .code;
    assert!(
        code.contains("addEventListener(\"ping\""),
        "ping must wire as an event:\n{code}"
    );
    assert!(
        code.contains("(event:Object)"),
        "ping handler must take the harvested Object type:\n{code}"
    );
}

/// `spark.collections.*` names take the document line when the census
/// reports `IUIComponent` ancestry (`ValueInitializer.java:528-542`),
/// and a `Button` without that ancestry does not — resolution by
/// ancestry, not by package prefix.
#[test]
fn document_line_follows_iui_ancestry_not_package_prefix() {
    let doc = parse(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:ArrayList/>\
         </s:Application>",
    )
    .unwrap();
    let model = TableModel {
        ancestors: vec![(
            "spark.collections.ArrayList",
            vec![
                "mx.core.IUIComponent",
                "mx.core.IDeferredInstantiationUIComponent",
                "mx.core.IFlexModule",
            ],
        )],
        ..Default::default()
    };
    let code = generate(&doc, &opts(model, "AncestryDoc"))
        .unwrap_or_else(|err| panic!("generate must succeed: {err}"))
        .code;
    assert!(
        code.contains("if (!temp.document) temp.document = this;"),
        "census IUIComponent ancestry must take the document line:\n{code}"
    );

    let doc = parse(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:Button/>\
         </s:Application>",
    )
    .unwrap();
    let model = TableModel {
        ancestors: vec![("spark.components.Button", vec![])],
        ..Default::default()
    };
    let code = generate(&doc, &opts(model, "NoAncestryDoc"))
        .unwrap_or_else(|err| panic!("generate must succeed: {err}"))
        .code;
    assert!(
        !code.contains("if (!temp.document) temp.document = this;"),
        "no IUIComponent ancestry must not take the document line:\n{code}"
    );
}

/// Constructor trailing blanks follow the MXML version gate
/// (`MxmlDocument.getStatesDeclaration`, `MxmlDocument.java:1023-1027`):
/// a 2006 document (`mx:VBox`) closes with 4 blanks, a 2009 document
/// (`s:Application`) with 12 — never keyed on the root class name.
#[test]
fn constructor_blanks_follow_document_version_not_root_name() {
    let count_blanks = |code: &str| -> usize {
        let lines: Vec<&str> = code.lines().collect();
        let at = lines
            .iter()
            .position(|line| line.trim() == "// events")
            .expect("events section present");
        lines[at + 1..]
            .iter()
            .take_while(|line| line.trim().is_empty())
            .count()
    };

    let doc = parse("<mx:VBox xmlns:mx=\"http://www.adobe.com/2006/mxml\"/>").unwrap();
    let code = generate(&doc, &GenOptions::new("", "Boxes2006"))
        .unwrap_or_else(|err| panic!("generate must succeed: {err}"))
        .code;
    assert_eq!(
        count_blanks(&code),
        4,
        "2006 root must close with 4 blanks:\n{code}"
    );

    let doc = parse("<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\"/>").unwrap();
    let code = generate(&doc, &GenOptions::new("", "App2009"))
        .unwrap_or_else(|err| panic!("generate must succeed: {err}"))
        .code;
    assert_eq!(
        count_blanks(&code),
        12,
        "2009 root must close with 12 blanks:\n{code}"
    );
}

/// `[SWF]` percent width joins the metadata when the census reports
/// Application ancestry (`StandardDefs.isApplication`,
/// `StandardDefs.java:709-714`), even for a root tag whose own name is
/// not an Application class.
#[test]
fn swf_percent_follows_application_ancestry() {
    let doc =
        parse("<mx:VBox xmlns:mx=\"http://www.adobe.com/2006/mxml\" width=\"100%\"/>").unwrap();
    let model = TableModel {
        ancestors: vec![(
            "mx.containers.VBox",
            vec!["spark.components.Application", "mx.core.IUIComponent"],
        )],
        ..Default::default()
    };
    let code = generate(&doc, &opts(model, "SwfAncestry"))
        .unwrap_or_else(|err| panic!("generate must succeed: {err}"))
        .code;
    assert!(
        code.contains("widthPercent='100%'"),
        "Application ancestry must route percent width to [SWF]:\n{code}"
    );
}

/// `[Frame]` companions follow the harvested
/// `[Frame(factoryClass=…)]` value (`TypeTable.getLoaderClass`),
/// sanitized into the loader class name — a renamed factory on an
/// Application root wins, and an Application root whose census row
/// carries no factory metadata emits neither companion.
#[test]
fn frame_companions_follow_harvested_factory_class() {
    let doc = parse(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\"/>",
    )
    .unwrap();
    let model = TableModel {
        frame_factory: vec![(
            "spark.components.Application",
            "com.example.BootManager",
        )],
        ..Default::default()
    };
    let code = generate(&doc, &opts(model, "Framed"))
        .unwrap_or_else(|err| panic!("generate must succeed: {err}"))
        .code;
    assert!(
        code.contains("[Frame(factoryClass=\"_Framed_com_example_BootManager\")]"),
        "companions must name the harvested factory class:\n{code}"
    );

    let code = generate(&doc, &opts(TableModel::default(), "Unframed"))
        .unwrap_or_else(|err| panic!("generate must succeed: {err}"))
        .code;
    assert!(
        !code.contains("[Frame(factoryClass="),
        "no factory metadata must emit no factory companion:\n{code}"
    );
}

/// A `<mx:request>` default child assigns the `request` property
/// (the node kind names the property) with no census row for the
/// owning service — the branch keys on the node kind, not on the
/// `mx.rpc.http.mxml.HTTPService` class name. (The parser only
/// produces `Request` nodes under `HTTPService` tags, mirroring the
/// reference's HTTPService node handler.)
#[test]
fn request_child_assigns_by_node_kind_not_owner_name() {
    let doc = parse(
        "<mx:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:mx=\"library://ns.adobe.com/flex/mx\">\
         <fx:Declarations>\
         <mx:HTTPService id=\"svc\" url=\"http://example.com/data\">\
         <mx:request><q>1</q></mx:request>\
         </mx:HTTPService>\
         </fx:Declarations>\
         </mx:Application>",
    )
    .unwrap();
    // No census row for the service at all: the `request` assignment
    // follows the `Request` node kind alone.
    let gen_opts = opts(TableModel::default(), "ReqKind");
    let code = generate(&doc, &gen_opts)
        .unwrap_or_else(|err| panic!("generate must succeed: {err}"))
        .code;
    assert!(
        code.contains(".request ="),
        "request child must assign the request property:\n{code}"
    );
}
