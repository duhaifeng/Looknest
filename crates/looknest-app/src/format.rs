use crate::i18n;
use chrono::{DateTime, Datelike, Local, Timelike};
use std::time::SystemTime;

/// 和 Finder 一样按 1000 进位。
pub fn format_size(size: u64, is_dir: bool) -> String {
    if is_dir {
        return "--".to_string();
    }
    let bytes = size as f64;
    if size < 1_000 {
        i18n::bytes(size)
    } else if size < 1_000_000 {
        format!("{:.0} KB", bytes / 1e3)
    } else if size < 1_000_000_000 {
        format!("{:.1} MB", bytes / 1e6)
    } else {
        format!("{:.2} GB", bytes / 1e9)
    }
}

pub fn format_modified(modified: Option<SystemTime>) -> String {
    let Some(modified) = modified else {
        return "--".to_string();
    };
    let time: DateTime<Local> = modified.into();
    let today = Local::now().date_naive();
    let date = time.date_naive();
    let clock = format!("{:02}:{:02}", time.hour(), time.minute());
    if date == today {
        i18n::today(&clock)
    } else if Some(date) == today.pred_opt() {
        i18n::yesterday(&clock)
    } else {
        i18n::date_time(date.year(), date.month(), date.day(), &clock)
    }
}
