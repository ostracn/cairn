use chrono::{DateTime, Datelike as _, Local, Timelike as _};
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::Globalization::{
    DATE_SHORTDATE, GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS,
};
use windows::core::PCWSTR;

fn text(buffer: &[u16], len: i32) -> Option<String> {
    let len = usize::try_from(len).ok().filter(|&n| n > 1)?;
    Some(String::from_utf16_lossy(&buffer[..len - 1]))
}

/// The date and time as the user's Windows region formats them (short date, time without seconds).
pub fn short_date_time(when: DateTime<Local>) -> String {
    let st = SYSTEMTIME {
        wYear: when.year().clamp(1601, 30827) as u16,
        wMonth: when.month() as u16,
        wDayOfWeek: 0,
        wDay: when.day() as u16,
        wHour: when.hour() as u16,
        wMinute: when.minute() as u16,
        wSecond: 0,
        wMilliseconds: 0,
    };
    let mut date = [0u16; 64];
    let mut time = [0u16; 64];
    // A null locale name means the user's own locale.
    let (d, t) = unsafe {
        (
            GetDateFormatEx(
                PCWSTR::null(),
                DATE_SHORTDATE,
                Some(&st),
                PCWSTR::null(),
                Some(&mut date),
                PCWSTR::null(),
            ),
            GetTimeFormatEx(
                PCWSTR::null(),
                TIME_NOSECONDS,
                Some(&st),
                PCWSTR::null(),
                Some(&mut time),
            ),
        )
    };
    match (text(&date, d), text(&time, t)) {
        (Some(d), Some(t)) => format!("{d} {t}"),
        _ => when.format("%Y-%m-%d %H:%M").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::short_date_time;
    use chrono::{Local, TimeZone as _};

    #[test]
    fn formats_with_the_users_region_and_never_comes_back_empty() {
        let when = Local.with_ymd_and_hms(2026, 3, 7, 14, 5, 0).unwrap();
        let shown = short_date_time(when);
        assert!(shown.contains("05"), "minutes in {shown}");
        assert!(shown.contains('7'), "day in {shown}");
        assert!(shown.contains("26"), "year in {shown}");
    }
}
