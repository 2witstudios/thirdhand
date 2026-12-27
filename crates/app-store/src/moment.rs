//! Dates with a time zone, as the brief and Apple write them.

/// This moment, in seconds since 1970.
pub fn now() -> u64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    since.unwrap_or_default().as_secs()
}

/// The day, as `2027-01-10`, of a moment in seconds since 1970, in Greenwich.
pub fn day(seconds: u64) -> String {
    // The days count from March of the year 0, so that a leap day comes last.
    let days = seconds / 86_400 + 719_468;
    let era = days / 146_097;
    let of_era = days % 146_097;
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let date = of_year - (153 * month + 2) / 5 + 1;
    let (month, year) = if month < 10 { (month + 3, year) } else { (month - 9, year + 1) };
    format!("{:04}-{month:02}-{date:02}", era * 400 + year)
}

/// A moment in seconds since 1970, as `2027-01-10T09:00:00Z`.
pub fn said(seconds: u64) -> String {
    let time = seconds % 86_400;
    format!("{}T{:02}:{:02}:{:02}Z", day(seconds), time / 3600, time / 60 % 60, time % 60)
}

/// Whether it falls on a full hour, there or in Greenwich.
pub fn full_hour(date: &str) -> bool {
    date.get(14..16) == Some("00") || moment(date).is_some_and(|m| m % 3600 == 0)
}

/// Seconds since 1970 of a date with a time zone, since Apple gives the same moment back in its own zone.
pub fn moment(text: &str) -> Option<i64> {
    let number = |from: usize, to: usize| text.get(from..to)?.parse::<i64>().ok();
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let time = number(11, 13)? * 3600
        + number(14, 16)? * 60
        + if text.get(16..17) == Some(":") { number(17, 19)? } else { 0 };
    let zone = &text[16..][text[16..].find(['Z', 'z', '+', '-'])?..];
    let ahead = match zone.get(1..3) {
        Some(hours) => {
            let minutes: i64 = zone.get(zone.len() - 2..)?.parse().ok()?;
            let seconds = hours.parse::<i64>().ok()? * 3600 + minutes * 60;
            if zone.starts_with('-') { -seconds } else { seconds }
        }
        None => 0,
    };
    // Days since 1970, counting years from March so that a leap day comes last.
    let (y, m) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + day - 719_469;
    Some(days * 86_400 + time - ahead)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_moment_in_several_zones() {
        assert_eq!(moment("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(moment("2024-02-29T12:00:00Z"), Some(1_709_208_000));
        let same = moment("2027-01-10T09:00:00Z");
        assert_eq!(moment("2027-01-10T01:00:00-08:00"), same);
        assert_eq!(moment("2027-01-10T14:30:00+05:30"), same);
        assert_eq!(moment("2027-01-10T09:00:00.000+0000"), same);
        assert_eq!(moment("2027-01-10T14:30+05:30"), same);
        for text in ["1970-01-01", "2024-02-29", "2024-03-01", "2026-12-31", "2100-02-28"] {
            let seconds = moment(&format!("{text}T23:59:59Z")).unwrap();
            assert_eq!(day(u64::try_from(seconds).unwrap()), text);
            assert_eq!(said(u64::try_from(seconds).unwrap()), format!("{text}T23:59:59Z"));
        }
        for text in ["2027-01-10", "2027-01-10T09:00:00", "09:00:00", ""] {
            assert_eq!(moment(text), None, "{text}");
        }
    }
}
