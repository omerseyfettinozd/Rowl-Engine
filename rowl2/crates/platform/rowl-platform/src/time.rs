use jiff::Timestamp;
use jiff::tz::TimeZone;

/// A UTC time such as `2026-11-29T18:04:11Z` as the clock on the wall showed it, such as
/// `2026-11-29 21:04`. `None` for a text that is no time.
pub fn local_time(utc: &str) -> Option<String> {
    Some(show(utc.parse().ok()?, TimeZone::system()))
}

fn show(time: Timestamp, zone: TimeZone) -> String {
    time.to_zoned_datetime(zone)
        .strftime("%Y-%m-%d %H:%M")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_those_of_the_place() {
        let at = |hours| TimeZone::fixed(jiff::tz::offset(hours));
        let time: Timestamp = "2026-12-31T22:04:59Z".parse().unwrap();
        assert_eq!(show(time, at(0)), "2026-12-31 22:04");
        assert_eq!(show(time, at(3)), "2027-01-01 01:04");
        assert_eq!(local_time("2026-12-31T22:04:59Z").unwrap().len(), 16);
        for no_time in ["", "yesterday", "2026-13-01T00:00:00Z"] {
            assert_eq!(local_time(no_time), None);
        }
    }
}
