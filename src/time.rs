//! Times as text, in UTC.

/// Milliseconds since 1970 as in `2026-12-30T09:15:00.250Z`.
pub(crate) fn format(ms: u64) -> String {
    let (days, rest) = ((ms / 86_400_000) as i64, ms % 86_400_000);
    // The calendar repeats every 400 years. Years start in March here, so that a leap day
    // comes last.
    let z = days + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + (month <= 2) as i64;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let (h, m, s) = (rest / 3_600_000, rest / 60_000 % 60, rest / 1000 % 60);
    format!("{year:04}-{month:02}-{day:02}T{h:02}:{m:02}:{s:02}.{:03}Z", ms % 1000)
}

/// Reads `2026-12-30`, which is the start of that day, `2026-12-30T09:15:00Z`, optionally with
/// a fraction of up to three digits, or milliseconds since 1970.
pub(crate) fn parse(text: &str) -> Option<u64> {
    let number = |s: &str, len: usize| {
        (s.len() == len && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse::<i64>().ok())?
    };
    if !text.contains('-') {
        return number(text, text.len()).and_then(|n| u64::try_from(n).ok());
    }
    let (date, time) = text.split_once(['T', 't', ' ']).unwrap_or((text, "00:00:00Z"));
    let mut parts = date.split('-');
    let (y, m, d) =
        (number(parts.next()?, 4)?, number(parts.next()?, 2)?, number(parts.next()?, 2)?);
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let days = match m {
        2 => 28 + leap as i64,
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return None,
    };
    if parts.next().is_some() || !(1..=days).contains(&d) || y < 1970 {
        return None;
    }
    let time = time.strip_suffix(['Z', 'z'])?;
    let (clock, fraction) = time.split_once('.').unwrap_or((time, "0"));
    let mut parts = clock.split(':');
    let (h, min, s) =
        (number(parts.next()?, 2)?, number(parts.next()?, 2)?, number(parts.next()?, 2)?);
    if parts.next().is_some() || h > 23 || min > 59 || s > 59 || !(1..=3).contains(&fraction.len())
    {
        return None;
    }
    let ms = number(&format!("{fraction:0<3}"), 3)?;
    let y = if m <= 2 { y - 1 } else { y };
    let (era, yoe) = (y / 400, y % 400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let day = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    u64::try_from((((day * 24 + h) * 60 + min) * 60 + s) * 1000 + ms).ok()
}

/// Reads a length of time such as `90d`, `12h`, `30m` or `45s`, in milliseconds.
pub(crate) fn duration(text: &str) -> Option<u64> {
    let unit = match text.bytes().last()? {
        b'd' => 86_400_000,
        b'h' => 3_600_000,
        b'm' => 60_000,
        b's' => 1000,
        _ => return None,
    };
    let digits = &text[..text.len() - 1];
    (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| digits.parse::<u64>().ok()?.checked_mul(unit))?
}

pub(crate) fn now() -> u64 {
    std::time::UNIX_EPOCH.elapsed().map_or(0, |t| t.as_millis() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_times() {
        for (text, ms) in [
            ("1970-01-01T00:00:00.000Z", 0),
            ("2000-02-29T12:00:00.000Z", 951_825_600_000),
            ("2024-12-31T23:59:59.999Z", 1_735_689_599_999),
            ("2026-12-30T09:15:00.250Z", 1_798_622_100_250),
        ] {
            assert_eq!((format(ms).as_str(), parse(text)), (text, Some(ms)));
        }
        assert_eq!(parse("2026-12-30"), parse("2026-12-30T00:00:00Z"));
        assert_eq!(parse("2026-12-30 09:15:00.25Z"), Some(1_798_622_100_250));
        assert_eq!(parse("1798622100250"), Some(1_798_622_100_250));
        for day in 0..60_000 {
            assert_eq!(parse(&format(day * 86_400_000 + 1)), Some(day * 86_400_000 + 1));
        }
        for bad in [
            "",
            "2026",
            "2025-02-29",
            "2026-13-01",
            "2026-1-1",
            "2026-12-30T25:00:00Z",
            "2026-12-30T09:15:00",
            "x-y-z",
        ] {
            assert!(bad == "2026" || parse(bad).is_none(), "{bad}");
        }
        assert_eq!(
            (duration("90d"), duration("5"), duration("d")),
            (Some(7_776_000_000), None, None)
        );
    }
}
