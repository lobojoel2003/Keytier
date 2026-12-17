//! Minimal UTC timestamp helpers (RFC 3339), with no platform clock
//! dependency so the crate also runs in WebAssembly. Callers pass `now`.

/// Format seconds since the Unix epoch as `YYYY-MM-DDTHH:MM:SSZ`.
pub fn rfc3339(unix_seconds: i64) -> String {
    let days = unix_seconds.div_euclid(86_400);
    let secs = unix_seconds.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", secs / 3600, (secs % 3600) / 60, secs % 60)
}

/// The date part (`YYYY-MM-DD`) of an RFC 3339 timestamp.
pub fn date_part(ts: &str) -> &str {
    ts.get(..10).unwrap_or(ts)
}

/// Howard Hinnant's days-to-civil algorithm.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_known_instants() {
        assert_eq!(rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(rfc3339(1_797_465_600), "2026-12-17T00:00:00Z");
        assert_eq!(rfc3339(1_797_465_600 + 3661), "2026-12-17T01:01:01Z");
    }

    #[test]
    fn date_part_cuts() {
        assert_eq!(date_part("2026-12-17T01:01:01Z"), "2026-12-17");
        assert_eq!(date_part("short"), "short");
    }
}
