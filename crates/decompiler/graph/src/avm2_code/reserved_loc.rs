//! Reserved register-name check extracted from `avm2_code`
//! for the 400-line layout cap.

/// Reserved register-name check (Java
/// `getLocalRegNamesFromDebug` reserved set,
/// `AVM2Code.java:1796-1799`, at the shipped-default
/// `registerNameFormat` `"_loc%d_"`): true iff `name` is
/// the canonical `_loc<N>_` spelling with `0 <= N <
/// max_regs`. Suffix-parse instead of materializing the
/// set: `max_regs` is the raw body header
/// `max_locals`, so a garbage body otherwise forced one
/// `HashSet` entry per claimed local (~1e9 attempts).
/// Canonical-form comparison preserves the set semantics
/// exactly (`_loc007_` was never in the Java set).
pub(super) fn is_reserved_loc_name(name: &str, max_regs: i32) -> bool {
    let Some(digits) = name
        .strip_prefix("_loc")
        .and_then(|rest| rest.strip_suffix('_'))
    else {
        return false;
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let Ok(n) = digits.parse::<i64>() else {
        return false;
    };
    n >= 0 && n < i64::from(max_regs) && digits == n.to_string()
}
