//! Small helpers shared across the app: time formatting, ids, byte/text utilities.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Local, TimeZone};

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// Current UNIX time in seconds.
pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Monotonic-enough unique id with a readable prefix (`c-3f9a1c2b4d5e`).
pub fn new_id(prefix: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{:x}{:03x}", nanos, n & 0xfff)
}

fn local(ts: i64) -> DateTime<Local> {
    Local
        .timestamp_opt(ts, 0)
        .single()
        .unwrap_or_else(|| Local.timestamp_opt(0, 0).unwrap())
}

/// `14:07` in the user's local time zone.
pub fn time_of_day(ts: i64) -> String {
    local(ts).format("%H:%M").to_string()
}

/// Day bucket label used by the conversation sidebar.
pub fn day_label(ts: i64) -> String {
    let then = local(ts).date_naive();
    let today = Local::now().date_naive();
    let days = (today - then).num_days();
    match days {
        0 => "Today".to_string(),
        1 => "Yesterday".to_string(),
        2..=6 => then.format("%A").to_string(),
        _ if then.year() == today.year() => then.format("%-d %b").to_string(),
        _ => then.format("%-d %b %Y").to_string(),
    }
}

/// Compact relative label: `just now`, `4m`, `6h`, `3d`, or a date.
pub fn relative_time(ts: i64) -> String {
    let secs = (now_unix() - ts).max(0);
    match secs {
        s if s < 45 => "just now".to_string(),
        s if s < 3_600 => format!("{}m", s / 60),
        s if s < 86_400 => format!("{}h", s / 3_600),
        s if s < 604_800 => format!("{}d", s / 86_400),
        _ => local(ts).format("%-d %b").to_string(),
    }
}

/// Full timestamp for message tooltips.
pub fn full_timestamp(ts: i64) -> String {
    local(ts).format("%-d %b %Y, %H:%M").to_string()
}

use chrono::Datelike;

/// Truncate on a character boundary, appending an ellipsis when shorter than input.
pub fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// First non-empty line of a text, collapsed to a single line.
pub fn first_line(s: &str, max_chars: usize) -> String {
    let line = s
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    truncate_chars(&line, max_chars)
}

pub fn human_bytes(n: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = n as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{n} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_prefixed() {
        let a = new_id("m");
        let b = new_id("m");
        assert!(a.starts_with("m-"));
        assert_ne!(a, b);
    }

    #[test]
    fn truncation_respects_char_boundaries() {
        assert_eq!(truncate_chars("hello", 10), "hello");
        assert_eq!(truncate_chars("hello world", 8), "hello w…");
        assert_eq!(truncate_chars("héllo wörld", 5), "héll…");
    }

    #[test]
    fn first_line_collapses_whitespace() {
        assert_eq!(first_line("\n\n  Hello   there \nsecond", 40), "Hello there");
        assert_eq!(first_line("", 10), "");
    }

    #[test]
    fn byte_sizes_are_human_readable() {
        assert_eq!(human_bytes(512), "512 B");
        assert_eq!(human_bytes(2048), "2.0 KB");
        assert_eq!(human_bytes(5 * 1024 * 1024), "5.0 MB");
    }

    #[test]
    fn relative_labels_are_sane() {
        assert_eq!(relative_time(now_unix()), "just now");
        assert_eq!(relative_time(now_unix() - 600), "10m");
        assert_eq!(relative_time(now_unix() - 7_200), "2h");
        assert_eq!(relative_time(now_unix() - 3 * 86_400), "3d");
    }

    #[test]
    fn day_labels_have_today_and_yesterday() {
        assert_eq!(day_label(now_unix()), "Today");
        assert_eq!(day_label(now_unix() - 86_400), "Yesterday");
    }
}
