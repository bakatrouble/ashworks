//! Per-case harvested metadata rows for the synthetic golden model.

use flex_mxml::r#gen::{ComponentInfo, PropertyInfo};

/// Per-case harvested metadata rows (kept out of `component_info` caps).
pub(super) fn apply_custom_rows(info: &mut ComponentInfo, qname: &str) {
    // `BitmapImage.source` is `Object` (`BitmapImage.as`), unlike the
    // Array-typed default; `@Embed` is allowed on Object
    // (`TextParser.java:1007-1017`).
    if qname == "spark.primitives.BitmapImage" {
        info.properties.insert(
            "source".into(),
            PropertyInfo {
                type_name: Some("Object".into()),
                writable: true,
                ..Default::default()
            },
        );
    }
    // `mx.controls.Image.source` is `Object` (`Image.as:215`), like
    // `BitmapImage.source` above; arcade symbol skins embed glyphs.
    if qname == "mx.controls.Image" {
        info.properties.insert(
            "source".into(),
            PropertyInfo {
                type_name: Some("Object".into()),
                writable: true,
                ..Default::default()
            },
        );
    }
    // LayoutDirectionTests rows: VGroup `layoutDirection` String property
    // + `direction` String style (`TextStyles.as:144`); DateChooser
    // Class-typed `textFieldClass` (`TextStyles.as:339`).
    if qname == "spark.components.VGroup" {
        info.properties.insert(
            "layoutDirection".into(),
            PropertyInfo {
                type_name: Some("String".into()),
                writable: true,
                ..Default::default()
            },
        );
        info.styles
            .insert("direction".into(), Some("String".into()));
    }
    if qname == "mx.controls.DateChooser" {
        info.styles
            .insert("textFieldClass".into(), Some("Class".into()));
    }
    // `columns` property on the DataGrid classes only
    // (`spark/components/DataGrid.as:1394` setter;
    // `mx/controls/DataGrid.as`).
    if matches!(qname, "spark.components.DataGrid" | "mx.controls.DataGrid") {
        info.properties.insert(
            "columns".into(),
            PropertyInfo {
                type_name: Some("Array".into()),
                writable: true,
                ..Default::default()
            },
        );
    }
    // `spark.primitives.supportClasses.GraphicElement.maskType`
    // setter (`GraphicElement.as:1313-1327`): String property on
    // `spark.primitives.Graphic`.
    if qname == "spark.primitives.Graphic" {
        info.properties.insert(
            "maskType".into(),
            PropertyInfo {
                type_name: Some("String".into()),
                writable: true,
                ..Default::default()
            },
        );
    }
    // `spark.views.styleTest.ADVStyleTestClass` declares its own
    // `[Style]` metadata (`ADVStyleTestClass.as:35,38,40`) that the
    // real SWC harvest sees on the compiled component view.
    if qname == "spark.views.styleTest.ADVStyleTestClass" {
        for (name, ty) in [
            ("teststyle_1_string_noinh", "String"),
            ("teststyle_2_number_noinh", "Number"),
            ("teststyle_3_uint_inh", "uint"),
        ] {
            info.styles.insert(name.into(), Some(ty.into()));
        }
    }
}

/// Interface-ancestor census rows for `GoldenModel::component_info`.
pub(super) fn apply_ancestors(info: &mut ComponentInfo, qname: &str, short: &str) {
    let imxml = qname.starts_with("fxg.views.")
        || qname.starts_with("mx.rpc.")
        || qname.starts_with("spark.primitives.")
        || qname.starts_with("spark.formatters.")
        || qname.starts_with("spark.collections.")
        || qname.starts_with("mx.collections.")
        || qname.starts_with("mx.graphics.");
    if imxml {
        info.ancestors.insert("mx.core.IMXMLObject".into());
    }
    // `mx.core.UIComponent` implements `IUIComponent`,
    // `IDeferredInstantiationUIComponent`, and `IFlexModule`
    // (`UIComponent.as:1436-1437`); layouts extend
    // `EventDispatcher`, never `UIComponent`.
    if !matches!(short, "GridColumn" | "DataGridColumn" | "Object" | "Array")
        && !qname.starts_with("spark.layouts.")
    {
        info.ancestors.insert("mx.core.IUIComponent".into());
        info.ancestors
            .insert("mx.core.IDeferredInstantiationUIComponent".into());
        info.ancestors.insert("mx.core.IFlexModule".into());
        // `UIComponent` implements `IAdvancedStyleClient`, which
        // extends `IStyleClient`, which extends
        // `ISimpleStyleClient` (`IAdvancedStyleClient.as:32`,
        // `IStyleClient.as:42`).
        info.ancestors.insert("mx.styles.ISimpleStyleClient".into());
    }
    // Halo containers implement `mx.core.IContainer`
    // (`mx.containers.Container`); the harvest supplies the
    // interface closure through the base chain.
    if qname == "mx.core.Application" || qname.starts_with("mx.containers.") {
        info.ancestors.insert("mx.core.IContainer".into());
    }
}
