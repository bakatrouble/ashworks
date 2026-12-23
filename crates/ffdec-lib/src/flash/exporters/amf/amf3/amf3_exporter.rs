// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.exporters.amf.amf3.Amf3Exporter`
//! (entry points and object-graph population; the recursive
//! renderer lives in `render`).
//!
//! Deviations:
//! - Reference counting keys heap values by `Rc` identity
//!   (Java `HashMap` over default-`equals` types) — same
//!   outcome for heap graphs.
//! - `indent(level)` hardcodes two spaces per level in Java
//!   (the `indentStr` parameter is threaded but unused);
//!   preserved as-is.

use std::collections::HashMap;
use std::hash::BuildHasher;

use crate::flash::amf::amf3::Amf3Value;
use crate::flash::amf::amf3::list_map::ListMap;
use crate::flash::ecma::number_to_string;

use super::render;
use crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string as string_avm2_item_escape_action_script_string;
use crate::numconv::{count_f64_i64, wrap_i32};

/// Populates all object instances and their references and
/// generates aliases (Java `populateObjects`).
pub fn populate_objects<S1: BuildHasher, S2: BuildHasher>(
    value: &Amf3Value,
    reference_count: &mut HashMap<usize, i32, S1>,
    object_list: &mut Vec<Amf3Value>,
    object_alias: &mut HashMap<usize, String, S2>,
) {
    // Java early-returns for String/Long/Double/Boolean/BasicType.
    let Some(key) = value.identity_key() else {
        return;
    };
    let prev_ref = reference_count.get(&key).copied().unwrap_or(0);
    reference_count.insert(key, prev_ref + 1);
    if prev_ref == 0 {
        if value.has_sub_values() {
            for sub in value.get_sub_values() {
                populate_objects(&sub, reference_count, object_list, object_alias);
            }
        }
        object_list.push(value.clone());
        let alias = format!("obj{}", object_list.len());
        object_alias.insert(key, alias);
    }
}

/// Converts an AMF value to human-readable form with
/// two-space indent and CRLF newlines (Java `amfToString(Object)`).
#[must_use]
pub fn amf_to_string(value: &Amf3Value) -> String {
    amf_to_string_with(value, "  ", "\r\n")
}

/// Converts an AMF value to human-readable form (Java
/// `amfToString(Object, String, String)`).
#[must_use]
pub fn amf_to_string_with(value: &Amf3Value, indent_str: &str, new_line: &str) -> String {
    let mut ref_count: HashMap<usize, i32> = HashMap::new();
    let mut object_list: Vec<Amf3Value> = Vec::new();
    let mut object_alias: HashMap<usize, String> = HashMap::new();
    populate_objects(value, &mut ref_count, &mut object_list, &mut object_alias);
    render::render_value(
        indent_str,
        new_line,
        &mut Vec::new(),
        0,
        value,
        &ref_count,
        &object_alias,
    )
}

/// Renders a member map (Java `amfMapToString`).
#[must_use]
pub fn amf_map_to_string(
    map: &ListMap<String, Amf3Value>,
    indent_str: &str,
    new_line: &str,
    level: i32,
) -> String {
    let mut ref_count: HashMap<usize, i32> = HashMap::new();
    let mut object_list: Vec<Amf3Value> = Vec::new();
    let mut object_alias: HashMap<usize, String> = HashMap::new();
    for value in map.values_cloned() {
        populate_objects(&value, &mut ref_count, &mut object_list, &mut object_alias);
    }
    let mut processed: Vec<Amf3Value> = Vec::new();
    let mut ret = String::new();
    ret.push('{');
    ret.push_str(new_line);
    let mut first = true;
    for (key, value) in map.entry_set() {
        if !first {
            ret.push_str(", ");
            ret.push_str(new_line);
        }
        first = false;
        ret.push_str(&indent(level + 1));
        ret.push('"');
        ret.push_str(&escape_action_script_string(&key));
        ret.push_str("\": ");
        ret.push_str(&render::render_value(
            indent_str,
            new_line,
            &mut processed,
            level + 1,
            value,
            &ref_count,
            &object_alias,
        ));
    }
    ret.push_str(new_line);
    ret.push_str(&indent(level));
    ret.push('}');
    ret
}

/// Two spaces per level (Java `indent`).
#[must_use]
pub fn indent(level: i32) -> String {
    let mut ret = String::new();
    for _ in 0..level {
        ret.push_str("  ");
    }
    ret
}

/// Escapes a string for quoted output (Java
/// `Helper.escapeActionScriptString`).
#[must_use]
pub fn escape_action_script_string(value: &str) -> String {
    string_avm2_item_escape_action_script_string(value)
}

/// Lowercase hex, two digits per byte (Java
/// `Helper.byteArrayToHex(byte[])`, `Helper.java:1198-1205`).
#[must_use]
pub fn byte_array_to_hex(data: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut ret = String::with_capacity(data.len() * 2);
    for byte in data {
        let _ = write!(ret, "{byte:02x}");
    }
    ret
}

/// ECMA string conversion for number/boolean leaves (Java
/// `EcmaScript.toString(Object)`, `EcmaScript.java:585-611`:
/// int-representable doubles print as ints).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::float_cmp,
    reason = "EcmaScript toString compares (int) cast equality exactly"
)]
pub fn ecma_number_to_string(value: &Amf3Value) -> String {
    match value {
        Amf3Value::Int(int_value) => {
            let dn = count_f64_i64(*int_value);
            if dn == f64::from(wrap_i32(*int_value))
                && i64::from(wrap_i32(*int_value)) == *int_value
            {
                format!("{}", *int_value as i32)
            } else {
                number_to_string(dn)
            }
        }
        Amf3Value::Double(double_value) => {
            let dn = *double_value;
            if dn.is_finite()
                && dn == dn.trunc()
                && dn >= f64::from(i32::MIN)
                && dn <= f64::from(i32::MAX)
            {
                format!("{}", dn as i32)
            } else {
                number_to_string(dn)
            }
        }
        Amf3Value::Bool(boolean) => boolean.to_string(),
        _ => unreachable!("ecma_number_to_string only called for number/boolean leaves"),
    }
}

/// Formats epoch milliseconds as `yyyy-MM-dd HH:mm:ss.SSS`
/// (Java `SimpleDateFormat` pattern in the exporter).
///
/// Deviation: Java formats in the JVM default time zone; the
/// port formats in UTC (no time-zone database available in
/// `ffdec-lib`).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "cast truncates toward zero by design"
)]
pub fn format_date_millis(epoch_millis: f64) -> String {
    let millis = epoch_millis as i64;
    let days = millis.div_euclid(86_400_000);
    let day_millis = millis.rem_euclid(86_400_000);
    let (hour, minute, second, milli) = (
        day_millis / 3_600_000,
        (day_millis / 60_000) % 60,
        (day_millis / 1_000) % 60,
        day_millis % 1_000,
    );
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}.{milli:03}")
}

fn civil_from_days(days_since_epoch: i64) -> (i64, i64, i64) {
    // Howard Hinnant's civil-from-days algorithm.
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    };
    (if month <= 2 { year + 1 } else { year }, month, day)
}
