//! Manifest lookup families outside the component packages.
//!
//! Split from `manifest.rs` for the layout line cap (same precedent as
//! `event_attrs.rs`). Every entry is a `(namespace, id) -> class` row
//! from the binary SDK manifests (`frameworks/spark-manifest.xml` /
//! `frameworks/mx-manifest.xml`), the tables Java's `ManifestParser`
//! loads for `CompilerAPI.getNameMappings`; the catch-alls in
//! `manifest.rs` (`spark.components.*` / `mx.controls.*`) would
//! mis-resolve these locals to nonexistent classes.

/// Spark-namespace families: formatters/validators, globalization,
/// easing/animation and collections-sort classes
/// (`spark-manifest.xml:48,74,78,87,128,133,143,172,182-185,191`).
pub(crate) fn spark_family_class(local: &str) -> Option<String> {
    Some(match local {
        "DateTimeFormatter" => format!("spark.formatters.{local}"),
        "CurrencyValidator" | "NumberValidator" => format!("spark.validators.{local}"),
        "MatchingCollator" | "SortingCollator" | "StringTools" => {
            format!("spark.globalization.{local}")
        }
        "Bounce" | "Elastic" => format!("spark.effects.easing.{local}"),
        "MotionPath" | "SimpleMotionPath" => format!("spark.effects.animation.{local}"),
        "Sort" | "SortField" => format!("spark.collections.{local}"),
        _ => return None,
    })
}

/// Mx-namespace families: collections-sort, advanced-grid columns,
/// charts/series/axes, OLAP and graphics classes
/// (`mx-manifest.xml:40-43,86,100-101,126-127,146-149,231-263,281,305-311`).
pub(crate) fn mx_family_class(local: &str) -> Option<String> {
    Some(match local {
        "BitmapFill"
        | "BitmapFillMode"
        | "BitmapScaleMode"
        | "BitmapSmoothingQuality"
        | "GradientEntry"
        | "LinearGradient"
        | "LinearGradientStroke"
        | "RadialGradient"
        | "RadialGradientStroke"
        | "SolidColor"
        | "SolidColorStroke" => {
            format!("mx.graphics.{local}")
        }
        "Sort" | "SortField" => format!("mx.collections.{local}"),
        "AdvancedDataGridColumn" => {
            "mx.controls.advancedDataGridClasses.AdvancedDataGridColumn".to_string()
        }
        "BarChart" | "ColumnChart" | "PieChart" | "CategoryAxis" => {
            format!("mx.charts.{local}")
        }
        "BarSeries" | "ColumnSeries" | "PieSeries" => format!("mx.charts.series.{local}"),
        "OLAPCube" | "OLAPDimension" | "OLAPHierarchy" | "OLAPLevel" | "OLAPMeasure"
        | "OLAPAttribute" => format!("mx.olap.{local}"),
        _ => return None,
    })
}
