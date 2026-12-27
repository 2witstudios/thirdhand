//! Dates with a time zone, as the brief and Apple write them.

/// Whether it falls on a full hour, there or in Greenwich.
pub(crate) fn full_hour(date: &str) -> bool {
    date.get(14..16) == Some("00") || moment(date).is_some_and(|m| m % 3600 == 0)
}

/// Seconds since 1970 of a date with a time zone, since Apple gives the same moment back in its own zone.
pub(crate) fn moment(text: &str) -> Option<i64> {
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
        for text in ["2027-01-10", "2027-01-10T09:00:00", "09:00:00", ""] {
            assert_eq!(moment(text), None, "{text}");
        }
    }
}
