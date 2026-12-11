//! Time helpers of the "Người chơi" page: relative "x phút trước" times, match durations and
//! "dd/mm" dates for the LP chart axis (all UTC, no time-zone database needed).

/// "34:03" for 2043 s; empty when unknown (0).
pub(crate) fn format_duration(seconds: u32) -> String {
    if seconds == 0 { String::new() } else { format!("{}:{:02}", seconds / 60, seconds % 60) }
}

/// (year, month, day) of an epoch-ms timestamp in UTC (Howard Hinnant's civil-from-days).
fn civil_date(timestamp_ms: u64) -> (i64, i64, i64) {
    let z = (timestamp_ms / 86_400_000) as i64 + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

/// "10/12/2026 08:34 UTC" (used in copied match summaries); "Không rõ" when unknown (0).
pub(crate) fn format_date_time_utc(timestamp_ms: u64) -> String {
    if timestamp_ms == 0 {
        return "Không rõ".to_string();
    }
    let (year, month, day) = civil_date(timestamp_ms);
    let secs = timestamp_ms / 1000 % 86_400;
    format!("{day:02}/{month:02}/{year} {:02}:{:02} UTC", secs / 3600, secs / 60 % 60)
}

/// "07/12" for the chart's date axis; empty when the time is unknown (0).
pub(crate) fn format_day_month(timestamp_ms: u64) -> String {
    if timestamp_ms == 0 {
        return String::new();
    }
    let (_, month, day) = civil_date(timestamp_ms);
    format!("{day:02}/{month:02}")
}

/// "5 phút trước" / "3 giờ trước" / "2 ngày trước" (older than 30 days → "dd/mm/yyyy" in UTC).
pub(crate) fn format_ago(timestamp_ms: u64, now_ms: u64) -> String {
    if timestamp_ms == 0 {
        return "Không rõ thời gian".to_string();
    }
    let secs = now_ms.saturating_sub(timestamp_ms) / 1000;
    match secs {
        0..=59 => "Vừa xong".to_string(),
        60..=3599 => format!("{} phút trước", secs / 60),
        3600..=86_399 => format!("{} giờ trước", secs / 3600),
        86_400..=2_591_999 => format!("{} ngày trước", secs / 86_400),
        _ => {
            let (year, month, day) = civil_date(timestamp_ms);
            format!("{day:02}/{month:02}/{year}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_durations() {
        // 2026-12-10T08:34:11Z
        let ts = 1_796_891_651_000;
        assert_eq!(format_day_month(ts), "10/12");
        assert_eq!(format_day_month(0), "");
        assert_eq!(format_date_time_utc(ts), "10/12/2026 08:34 UTC");
        assert_eq!(format_date_time_utc(0), "Không rõ");
        assert_eq!(format_duration(2043), "34:03");
        assert_eq!(format_duration(0), "");
        assert_eq!(format_ago(ts, ts + 7_200_000), "2 giờ trước");
        assert_eq!(format_ago(ts, ts + 40 * 86_400_000), "10/12/2026");
    }
}
