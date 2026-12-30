use probemap::HashMap;

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
const WEEK: i64 = 7 * DAY;
const DAYS_0000_03_01_TO_1970: i64 = 719_468;
const DAYS_PER_ERA: i64 = 146_097;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Date {
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub minute: i64,
}

pub struct Clock {
    weeks: HashMap<i64, Option<i64>>,
}

impl Clock {
    pub fn new() -> Self {
        Self {
            weeks: HashMap::new(),
        }
    }

    pub fn local(
        &mut self,
        seconds: i64,
    ) -> Date {
        let offset = self.offset(seconds);
        civil(seconds.saturating_add(offset))
    }

    fn offset(
        &mut self,
        seconds: i64,
    ) -> i64 {
        let week = seconds.div_euclid(WEEK);
        let whole_week = match self.weeks.get(&week) {
            Some(&known) => known,
            None => {
                let start = week.saturating_mul(WEEK);
                let offset = ask_offset(start);
                let same = offset == ask_offset(start.saturating_add(WEEK));
                let whole_week = same.then_some(offset);
                self.weeks.insert(week, whole_week);
                whole_week
            }
        };
        whole_week.unwrap_or_else(|| ask_offset(seconds))
    }
}

fn ask_offset(seconds: i64) -> i64 {
    let mut tm = unsafe { std::mem::zeroed::<libc::tm>() };
    unsafe { libc::localtime_r(&raw const seconds, &raw mut tm) };
    tm.tm_gmtoff
}

fn civil(seconds: i64) -> Date {
    let days = seconds.div_euclid(DAY) + DAYS_0000_03_01_TO_1970;
    let in_day = seconds.rem_euclid(DAY);
    let era = days.div_euclid(DAYS_PER_ERA);
    let day_of_era = days.rem_euclid(DAYS_PER_ERA);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let from_march = (5 * day_of_year + 2) / 153;
    let month = if from_march < 10 {
        from_march + 3
    } else {
        from_march - 9
    };
    Date {
        year: year_of_era + era * 400 + i64::from(month <= 2),
        month,
        day: day_of_year - (153 * from_march + 2) / 5 + 1,
        hour: in_day / HOUR,
        minute: in_day % HOUR / MINUTE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn from_libc(seconds: i64) -> Date {
        let mut tm = unsafe { std::mem::zeroed::<libc::tm>() };
        unsafe { libc::localtime_r(&raw const seconds, &raw mut tm) };
        Date {
            year: i64::from(tm.tm_year) + 1900,
            month: i64::from(tm.tm_mon) + 1,
            day: i64::from(tm.tm_mday),
            hour: i64::from(tm.tm_hour),
            minute: i64::from(tm.tm_min),
        }
    }

    #[test]
    fn matches_libc_from_1900_to_2200() {
        let mut clock = Clock::new();
        for seconds in (-2_208_988_800..7_258_118_400).step_by(100_003) {
            assert_eq!(clock.local(seconds), from_libc(seconds), "{seconds}");
        }
    }

    #[test]
    fn leap_days_and_far_times() {
        let date = |year, month, day| Date {
            year,
            month,
            day,
            hour: 0,
            minute: 0,
        };
        assert_eq!(civil(951_782_400), date(2000, 2, 29));
        assert_eq!(civil(4_107_542_400), date(2100, 3, 1));
        assert_eq!(civil(-DAY), date(1969, 12, 31));
        Clock::new().local(i64::MAX);
        Clock::new().local(i64::MIN);
    }
}
