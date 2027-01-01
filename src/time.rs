//! Dates from the host's clock. SolidCraft gives plugins UTC only, so the Central European rules
//! (CET, and CEST from the last Sunday of March to the last Sunday of October, 01:00 UTC) are here.

/// `2027-01-01 20:31` in Central European time.
pub fn stamp(unix_s: u64) -> String {
    let utc = unix_s as i64;
    let (year, ..) = date(utc.div_euclid(86_400));
    let summer = last_sunday(year, 3) * 86_400 + 3_600..last_sunday(year, 10) * 86_400 + 3_600;
    let local = utc + if summer.contains(&utc) { 7_200 } else { 3_600 };
    let (y, m, d) = date(local.div_euclid(86_400));
    let minutes = local.rem_euclid(86_400) / 60;
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", minutes / 60, minutes % 60)
}

/// Days since 1970-01-01 as year, month, day (Howard Hinnant's `civil_from_days`).
fn date(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, doy - (153 * mp + 2) / 5 + 1)
}

fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

/// March and October both have 31 days. 1970-01-01 was a Thursday.
fn last_sunday(year: i64, month: i64) -> i64 {
    let last = days(year, month, 31);
    last - (last + 4).rem_euclid(7)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn winter_is_one_hour_ahead_of_utc() {
        assert_eq!(stamp(1_798_831_800), "2027-01-01 20:30");
    }

    #[test]
    fn summer_time_starts_and_ends_at_one_utc() {
        assert_eq!(stamp(1_806_195_599), "2027-03-28 01:59");
        assert_eq!(stamp(1_806_195_600), "2027-03-28 03:00");
        assert_eq!(stamp(1_824_944_399), "2027-10-31 02:59");
        assert_eq!(stamp(1_824_944_400), "2027-10-31 02:00");
    }

    #[test]
    fn leap_day() {
        assert_eq!(stamp(1_835_438_400), "2028-02-29 13:00");
    }
}
