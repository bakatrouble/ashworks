//! DOS date/time <-> epoch-millis conversion and the reproducible
//! build epoch (`SOURCE_DATE_EPOCH`, reproducible-builds audit
//! FLEX-8).
//!
//! Conversion is UTC: DOS stamps in archives this port writes are
//! derived from the reproducible epoch, and stamps read back from
//! input archives are interpreted as UTC, so the same input yields
//! the same output bytes on any machine and in any local zone
//! (the reference converts through the default-zone `Calendar`;
//! the zone then leaks into `<file mod>` values and ZIP DOS times —
//! a non-behavioral volatile the comparator masks).

/// The reproducible-build epoch in milliseconds: `$SOURCE_DATE_EPOCH`
/// (seconds since the epoch, per the reproducible-builds convention)
/// when set and parseable as a non-negative integer, else `0`.
/// Every wall-clock stamp this port writes (SWF `ProductInfo`
/// compilation date, `Metadata` `<dc:date>`, SWC catalog `mod`
/// attributes, ZIP DOS times) derives from this value so identical
/// inputs produce byte-identical outputs in any run, cwd, machine,
/// local zone, or thread count.
#[must_use]
pub fn repro_epoch_millis() -> i64 {
    let secs = std::env::var("SOURCE_DATE_EPOCH")
        .ok()
        .and_then(|raw| raw.trim().parse::<i64>().ok())
        .filter(|secs| *secs >= 0)
        .unwrap_or(0);
    secs.saturating_mul(1000)
}

/// `DateFormat.getDateInstance(MEDIUM, US)` rendering (`Dec 16, 2026`)
/// of the UTC civil date at `epoch_ms`: std-only days-to-civil.
#[must_use]
pub fn medium_date(epoch_ms: i64) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let days = epoch_ms.div_euclid(86_400_000);
    let (year, month, day) = civil_from_days(days);
    let month = usize::try_from(month - 1).unwrap_or(0).min(11);
    format!("{} {}, {}", MONTHS[month], day, year)
}

/// `zip::DateTime` (naive UTC fields) for `epoch_ms`, clamped to the
/// DOS range (1980-01-01 ..= 2107-12-31; the reproducible epoch `0`
/// lands on the 1980 floor).
#[must_use]
pub fn zip_date_time(epoch_ms: i64) -> zip::DateTime {
    let secs = epoch_ms.div_euclid(1000);
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let clamp = |v: i64, lo: i64, hi: i64| v.clamp(lo, hi);
    zip::DateTime::from_date_and_time(
        u16::try_from(clamp(year, 1980, 2107)).unwrap_or(1980),
        u8::try_from(clamp(month, 1, 12)).unwrap_or(1),
        u8::try_from(clamp(day, 1, 31)).unwrap_or(1),
        u8::try_from(tod / 3600).unwrap_or(0),
        u8::try_from((tod % 3600) / 60).unwrap_or(0),
        u8::try_from(tod % 60).unwrap_or(0),
    )
    .unwrap_or_default()
}

/// Days from civil date (Howard Hinnant's algorithm), with the
/// month already normalized to 1..=12 by the caller.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Inverse of [`days_from_civil`].
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// DOS stamp -> epoch millis, fields interpreted as UTC (see the
/// module doc: no local-zone conversion, no wall-clock millisecond
/// field). Lenient calendar arithmetic, like `Calendar.set`:
/// month overflow and day overflow normalize arithmetically.
#[must_use]
pub fn dos_to_epoch_millis(dos: u32) -> i64 {
    let year = i64::from((dos >> 25) & 0x7f) + 1980;
    let month = i64::from((dos >> 21) & 0xf);
    let day = i64::from((dos >> 16) & 0x1f);
    let hour = i64::from((dos >> 11) & 0x1f);
    let minute = i64::from((dos >> 5) & 0x3f);
    let second = i64::from(dos & 0x1f) * 2;
    let total_months = year * 12 + (month - 1);
    let norm_year = total_months.div_euclid(12);
    let norm_month = total_months.rem_euclid(12) + 1;
    let days = days_from_civil(norm_year, norm_month, 1) + (day - 1);
    (days * 86_400 + hour * 3600 + minute * 60 + second) * 1000
}

/// Epoch millis -> DOS stamp bits (UTC fields); years before 1980
/// yield the reference's `DOS_TIME_MIN` constant (`0x2100`,
/// `ZipOutputStream.java:760`).
#[must_use]
pub fn epoch_millis_to_dos(epoch_ms: i64) -> u32 {
    let epoch_sec = epoch_ms.div_euclid(1000);
    let days = epoch_sec.div_euclid(86_400);
    let secs = epoch_sec.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    if year < 1980 {
        return 0x2100;
    }
    let hour = secs / 3600;
    let minute = (secs % 3600) / 60;
    let second = secs % 60;
    let field = |v: i64| u32::try_from(v).unwrap_or(0);
    ((field(year - 1980) & 0x7f) << 25)
        | (field(month) << 21)
        | (field(day) << 16)
        | (field(hour) << 11)
        | (field(minute) << 5)
        | (field(second) >> 1)
}
