//! DeepSeek peak pricing, defined in Beijing time (UTC+8, no daylight saving):
//! 09:00–12:00 and 14:00–18:00 from Monday to Friday. The same hours in UTC are
//! 01:00–04:00 and 06:00–10:00. Weekends are off-peak all day.
use std::time::{Duration, SystemTime};

const BEIJING: i64 = 8 * 3600;
const DAY: i64 = 24 * 3600;
/// Peak windows as hours of the Beijing day, in display order.
const WINDOWS: [(i64, i64); 2] = [(9, 12), (14, 18)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Phase {
    pub peak: bool,
    /// The next instant the price changes: the current peak's end, or the next peak's start.
    pub changes_at: SystemTime,
}

impl Phase {
    /// The phase at `now`, with the next transition after it.
    pub(crate) fn at(now: SystemTime) -> Self {
        let unix = now.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs();
        let beijing = i64::try_from(unix).unwrap_or(i64::MAX).saturating_add(BEIJING);
        let day = beijing.div_euclid(DAY);
        let time = beijing.rem_euclid(DAY);
        if is_weekday(day) {
            for (start, end) in WINDOWS {
                if time >= start * 3600 && time < end * 3600 {
                    return Self { peak: true, changes_at: instant(day, end * 3600) };
                }
            }
        }
        for offset in 0..=7 {
            let day = day + offset;
            if !is_weekday(day) {
                continue;
            }
            for (start, _) in WINDOWS {
                let start = start * 3600;
                if offset > 0 || start > time {
                    return Self { peak: false, changes_at: instant(day, start) };
                }
            }
        }
        unreachable!("every week has a weekday peak window")
    }
}

/// Days since the epoch, 0 = Sunday.
fn weekday(day: i64) -> i64 {
    (day + 4).rem_euclid(7)
}

fn is_weekday(day: i64) -> bool {
    matches!(weekday(day), 1..=5)
}

fn instant(beijing_day: i64, time: i64) -> SystemTime {
    let seconds = beijing_day * DAY + time - BEIJING;
    if seconds >= 0 {
        SystemTime::UNIX_EPOCH + Duration::from_secs(seconds as u64)
    } else {
        SystemTime::UNIX_EPOCH - Duration::from_secs(seconds.unsigned_abs())
    }
}
