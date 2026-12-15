//! DOS date/time <-> epoch-millis conversion with the reference's
//! timezone semantics — the flex zip layer
//! (`flex2.compiler.swc.zip.ZipFile.fromDosTime`,
//! `ZipOutputStream.toDosTime`) converts through a default-zone
//! `Calendar`, i.e. the system local zone, and `fromDosTime` leaves
//! the millisecond field at the wall-clock value (the catalog
//! `<file mod>` stamps inherit that jitter; see the digest export
//! notes). Safe-Rust TZif reader (the workspace forbids `unsafe`);
//! POSIX `TZ` strings without DST rules reduce to a fixed offset.

use std::sync::OnceLock;

/// Zone rule source: explicit UTC offsets plus transition table.
struct Zone {
    /// `(transition epoch, ttinfo index)` ascending.
    transitions: Vec<(i64, usize)>,
    /// UTC offsets (seconds east) per ttinfo.
    offsets: Vec<i32>,
}

static ZONE: OnceLock<Zone> = OnceLock::new();

fn zone() -> &'static Zone {
    ZONE.get_or_init(load_zone)
}

fn load_zone() -> Zone {
    if let Ok(tz) = std::env::var("TZ")
        && let Some(z) = zone_from_tz_env(&tz)
    {
        return z;
    }
    if let Ok(bytes) = std::fs::read("/etc/localtime")
        && let Some(z) = parse_tzif(&bytes)
    {
        return z;
    }
    Zone {
        transitions: Vec::new(),
        offsets: vec![0],
    }
}

/// Resolve a `TZ` value the way the JDK does for the common shapes:
/// zoneinfo name/path via TZif, or a POSIX fixed-offset string
/// (`EST5`, `UTC+3` — sign inverted per POSIX). Named zones with
/// DST rules are read from the zoneinfo database, whose files
/// carry the transitions plus a POSIX footer for the future.
fn zone_from_tz_env(tz: &str) -> Option<Zone> {
    let name = tz.strip_prefix(':').unwrap_or(tz);
    if !name.is_empty() {
        let candidates = [
            name.to_string(),
            format!("/usr/share/zoneinfo/{name}"),
            format!("/usr/share/lib/zoneinfo/{name}"),
        ];
        for path in &candidates {
            if let Ok(bytes) = std::fs::read(path)
                && let Some(z) = parse_tzif(&bytes)
            {
                return Some(z);
            }
        }
    }
    parse_posix_fixed_offset(name)
}

/// `NAME[-+]hh[:mm[:ss]]` with no DST rule: fixed offset. The sign
/// follows POSIX (positive = west of Greenwich), so it is negated.
fn parse_posix_fixed_offset(tz: &str) -> Option<Zone> {
    let split = tz.find(|c: char| c == '+' || c == '-' || c.is_ascii_digit())?;
    let rest = &tz[split..];
    if rest.contains(',') {
        return None; // DST rule present: not a fixed offset
    }
    let (sign, rest) = match rest.strip_prefix('-') {
        Some(r) => (1i64, r),
        None => (-1i64, rest.strip_prefix('+').unwrap_or(rest)),
    };
    let mut parts = rest.split(':');
    let hours: i64 = parts.next()?.parse().ok()?;
    let minutes: i64 = parts.next().map_or(Some(0), |p| p.parse().ok())?;
    let seconds: i64 = parts.next().map_or(Some(0), |p| p.parse().ok())?;
    if parts.next().is_some() {
        return None;
    }
    let offset = sign * (hours * 3600 + minutes * 60 + seconds);
    Some(Zone {
        transitions: Vec::new(),
        offsets: vec![i32::try_from(offset).ok()?],
    })
}

fn be32(bytes: &[u8], at: usize) -> Option<u32> {
    bytes
        .get(at..at + 4)
        .map(|s| u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
}

fn be64(bytes: &[u8], at: usize) -> Option<i64> {
    bytes
        .get(at..at + 8)
        .map(|s| i64::from_be_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]))
}

/// Header counts (`timecnt`, `typecnt`, `charcnt`) at a header
/// starting at `at`.
fn tzif_counts(bytes: &[u8], at: usize) -> Option<(usize, usize, usize)> {
    Some((
        usize::try_from(be32(bytes, at + 32)?).ok()?,
        usize::try_from(be32(bytes, at + 36)?).ok()?,
        usize::try_from(be32(bytes, at + 40)?).ok()?,
    ))
}

/// Locate the data header: v2+ files carry a 64-bit second header
/// after the v1 block (`timecnt*4 + timecnt + typecnt*6 + charcnt
/// + leapcnt*8 + isstdcnt + isutcnt` bytes past the first header).
fn tzif_data_header(bytes: &[u8]) -> Option<(usize, bool)> {
    let (timecnt, typecnt, charcnt) = tzif_counts(bytes, 0)?;
    let leapcnt = usize::try_from(be32(bytes, 28)?).ok()?;
    let isstdcnt = usize::try_from(be32(bytes, 24)?).ok()?;
    let isutcnt = usize::try_from(be32(bytes, 20)?).ok()?;
    let v1_len = timecnt * 4 + timecnt + typecnt * 6 + charcnt + leapcnt * 8 + isstdcnt + isutcnt;
    let version = *bytes.get(4)?;
    if matches!(version, b'2' | b'3' | b'4') {
        let at = 44 + v1_len;
        if bytes.get(at..at + 4)? == b"TZif" {
            return Some((at, true));
        }
    }
    Some((0, false))
}

/// Parse a TZif file (v1 header block, or v2+ where the second
/// header carries 64-bit transitions). Returns `None` on any
/// structural fault so the caller falls back to UTC.
fn parse_tzif(bytes: &[u8]) -> Option<Zone> {
    if bytes.get(0..4)? != b"TZif" {
        return None;
    }
    let (hdr, wide) = tzif_data_header(bytes)?;
    let (timecnt, typecnt, _) = tzif_counts(bytes, hdr)?;

    let mut at = hdr + 44;
    let tsz = if wide { 8 } else { 4 };
    let mut times = Vec::with_capacity(timecnt);
    for _ in 0..timecnt {
        let t = if wide {
            be64(bytes, at)?
        } else {
            i64::from(i32::try_from(be32(bytes, at)?).ok()?)
        };
        times.push(t);
        at += tsz;
    }
    let mut transitions = Vec::with_capacity(timecnt);
    for t in times {
        let idx = *bytes.get(at)? as usize;
        transitions.push((t, idx));
        at += 1;
    }
    let mut offsets = Vec::with_capacity(typecnt);
    for _ in 0..typecnt {
        offsets.push(i32::try_from(be32(bytes, at)?).ok()?);
        at += 6; // offset(4) + isdst(1) + abbrind(1)
    }
    if offsets.is_empty() {
        return None;
    }
    Some(Zone {
        transitions,
        offsets,
    })
}

/// UTC offset (seconds east of Greenwich) in effect at epoch
/// second `epoch` in the process local zone.
#[must_use]
pub fn offset_at(epoch: i64) -> i32 {
    let z = zone();
    if z.transitions.is_empty() {
        return z.offsets[0];
    }
    match z.transitions.binary_search_by(|(t, _)| t.cmp(&epoch)) {
        Ok(_) | Err(_) => {
            // Last transition at or before `epoch`; before the first
            // one, TZif readers use the first standard-time type —
            // approximated by the first transition's type here (DOS
            // dates in SWCs are >= 1980, inside the table).
            let idx = z.transitions.partition_point(|(t, _)| *t <= epoch);
            if idx == 0 {
                z.offsets[z.transitions[0].1]
            } else {
                z.offsets[z.transitions[idx - 1].1]
            }
        }
    }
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

/// Current epoch milliseconds (`new Date().getTime()`).
#[must_use]
pub fn now_epoch_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// Current wall-clock millisecond-of-second, for the `Calendar`
/// millisecond-field quirk in `fromDosTime`.
#[must_use]
pub fn now_millis_part() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::from(d.subsec_millis()))
}

/// `ZipFile.fromDosTime` semantics: unpack the DOS fields into the
/// local zone (lenient calendar arithmetic, like `Calendar.set`),
/// keeping `ms_part` as the millisecond field the way a fresh
/// `Calendar.getInstance()` leaves it.
#[must_use]
pub fn dos_to_epoch_millis(dos: u32, ms_part: i64) -> i64 {
    let year = i64::from((dos >> 25) & 0x7f) + 1980;
    let month = i64::from((dos >> 21) & 0xf);
    let day = i64::from((dos >> 16) & 0x1f);
    let hour = i64::from((dos >> 11) & 0x1f);
    let minute = i64::from((dos >> 5) & 0x3f);
    let second = i64::from(dos & 0x1f) * 2;
    // Calendar leniency: normalize month into year, overflow days
    // and time-of-day arithmetically.
    let total_months = year * 12 + (month - 1);
    let norm_year = total_months.div_euclid(12);
    let norm_month = total_months.rem_euclid(12) + 1;
    let days = days_from_civil(norm_year, norm_month, 1) + (day - 1);
    let civil_as_utc = days * 86_400 + hour * 3600 + minute * 60 + second;
    // Interpret as local wall time: guess the offset, refine once
    // (DST gaps/ambiguity resolve to the post-transition side on
    // the second pass, matching Calendar's lenient shift).
    let guess = i64::from(offset_at(civil_as_utc));
    let mut epoch = civil_as_utc - guess;
    let refined = i64::from(offset_at(epoch));
    if refined != guess {
        epoch = civil_as_utc - refined;
    }
    epoch * 1000 + ms_part
}

/// `ZipOutputStream.toDosTime` semantics: local-zone fields of the
/// instant packed into DOS bits; years before 1980 yield the
/// reference's `DOS_TIME_MIN` constant (`0x2100`,
/// `ZipOutputStream.java:760`).
#[must_use]
pub fn epoch_millis_to_dos(epoch_ms: i64) -> u32 {
    let epoch_sec = epoch_ms.div_euclid(1000);
    let local = epoch_sec + i64::from(offset_at(epoch_sec));
    let days = local.div_euclid(86_400);
    let secs = local.rem_euclid(86_400);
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
