//! Manifest lookup families ported from the binary SDK manifests
//! (`frameworks/spark-manifest.xml`, `frameworks/mx-manifest.xml`):
//! the `spark.components.*` / `mx.controls.*` catch-alls would
//! mis-resolve these locals to nonexistent classes.

use flex_mxml::{Tag, resolve_tag_class};

const SPARK: &str = "library://ns.adobe.com/flex/spark";
const MX: &str = "library://ns.adobe.com/flex/mx";
const HALO: &str = "library://ns.adobe.com/flex/halo";
const MXML_2006: &str = "http://www.adobe.com/2006/mxml";

fn tag(namespace: &str, prefix: &str, local: &str) -> Tag {
    Tag {
        prefix: prefix.to_string(),
        local: local.to_string(),
        namespace: namespace.to_string(),
        line: 1,
        col: 0,
        end_line: 1,
    }
}

fn resolved(namespace: &str, prefix: &str, local: &str) -> Option<String> {
    resolve_tag_class(&tag(namespace, prefix, local), None)
}

#[test]
fn spark_manifest_family_classes_resolve_outside_components() {
    // `spark-manifest.xml:48,74,78,87,128,133,143,172,182-185,191`.
    for (local, class) in [
        ("Bounce", "spark.effects.easing.Bounce"),
        ("Elastic", "spark.effects.easing.Elastic"),
        ("CurrencyValidator", "spark.validators.CurrencyValidator"),
        ("NumberValidator", "spark.validators.NumberValidator"),
        ("DateTimeFormatter", "spark.formatters.DateTimeFormatter"),
        ("MatchingCollator", "spark.globalization.MatchingCollator"),
        ("SortingCollator", "spark.globalization.SortingCollator"),
        ("StringTools", "spark.globalization.StringTools"),
        ("MotionPath", "spark.effects.animation.MotionPath"),
        (
            "SimpleMotionPath",
            "spark.effects.animation.SimpleMotionPath",
        ),
        ("Sort", "spark.collections.Sort"),
        ("SortField", "spark.collections.SortField"),
    ] {
        assert_eq!(
            resolved(SPARK, "s", local).as_deref(),
            Some(class),
            "s:{local}"
        );
    }
}

#[test]
fn mx_manifest_family_classes_resolve_outside_controls() {
    // `mx-manifest.xml:40-43,82,86,100-101,126-127,146-149,231-263,281,305-311`.
    for (local, class) in [
        ("BitmapFill", "mx.graphics.BitmapFill"),
        ("BitmapFillMode", "mx.graphics.BitmapFillMode"),
        ("BitmapScaleMode", "mx.graphics.BitmapScaleMode"),
        (
            "BitmapSmoothingQuality",
            "mx.graphics.BitmapSmoothingQuality",
        ),
        ("GradientEntry", "mx.graphics.GradientEntry"),
        ("LinearGradient", "mx.graphics.LinearGradient"),
        ("LinearGradientStroke", "mx.graphics.LinearGradientStroke"),
        ("RadialGradient", "mx.graphics.RadialGradient"),
        ("RadialGradientStroke", "mx.graphics.RadialGradientStroke"),
        ("SolidColor", "mx.graphics.SolidColor"),
        ("SolidColorStroke", "mx.graphics.SolidColorStroke"),
        ("FormItem", "mx.containers.FormItem"),
        ("Sort", "mx.collections.Sort"),
        ("SortField", "mx.collections.SortField"),
        (
            "AdvancedDataGridColumn",
            "mx.controls.advancedDataGridClasses.AdvancedDataGridColumn",
        ),
        ("BarChart", "mx.charts.BarChart"),
        ("ColumnChart", "mx.charts.ColumnChart"),
        ("PieChart", "mx.charts.PieChart"),
        ("CategoryAxis", "mx.charts.CategoryAxis"),
        ("BarSeries", "mx.charts.series.BarSeries"),
        ("ColumnSeries", "mx.charts.series.ColumnSeries"),
        ("PieSeries", "mx.charts.series.PieSeries"),
        ("OLAPCube", "mx.olap.OLAPCube"),
        ("OLAPDimension", "mx.olap.OLAPDimension"),
        ("OLAPHierarchy", "mx.olap.OLAPHierarchy"),
        ("OLAPLevel", "mx.olap.OLAPLevel"),
        ("OLAPMeasure", "mx.olap.OLAPMeasure"),
        ("OLAPAttribute", "mx.olap.OLAPAttribute"),
    ] {
        assert_eq!(
            resolved(MX, "mx", local).as_deref(),
            Some(class),
            "mx:{local}"
        );
    }
}

#[test]
fn mx_repeater_resolves_to_core_in_every_mx_namespace() {
    // `mx-manifest.xml:135` maps `Repeater` to `mx.core.Repeater`
    // (not the `mx.controls` catch-all) in the library, halo, and
    // MXML 2006 namespaces alike.
    for namespace in [MX, HALO, MXML_2006] {
        assert_eq!(
            resolved(namespace, "mx", "Repeater").as_deref(),
            Some("mx.core.Repeater"),
            "{namespace}:Repeater"
        );
    }
}
