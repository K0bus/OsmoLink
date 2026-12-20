//! Mise en forme des dates, durées et tailles pour l'interface.

use chrono::{DateTime, Datelike, Local, TimeZone};

fn local(ms: i64) -> Option<DateTime<Local>> {
    Local.timestamp_millis_opt(ms).single()
}

/// Heure si aujourd'hui, « hier », jour de la semaine, sinon date courte.
pub fn when(ms: i64) -> String {
    let Some(t) = local(ms) else {
        return String::new();
    };
    let now = Local::now();
    let days = (now.date_naive() - t.date_naive()).num_days();
    match days {
        0 => t.format("%H:%M").to_string(),
        1 => crate::tr("Yesterday"),
        2..=6 => weekday(t.weekday().num_days_from_monday()),
        _ if t.year() == now.year() => t.format("%d/%m").to_string(),
        _ => t.format("%d/%m/%Y").to_string(),
    }
}

/// Heure seule (bulles de conversation).
pub fn time(ms: i64) -> String {
    local(ms)
        .map(|t| t.format("%H:%M").to_string())
        .unwrap_or_default()
}

/// Séparateur de jour dans une conversation.
pub fn day(ms: i64) -> String {
    let Some(t) = local(ms) else {
        return String::new();
    };
    let days = (Local::now().date_naive() - t.date_naive()).num_days();
    match days {
        0 => crate::tr("Today"),
        1 => crate::tr("Yesterday"),
        _ => t.format("%d/%m/%Y").to_string(),
    }
}

pub fn same_day(a: i64, b: i64) -> bool {
    match (local(a), local(b)) {
        (Some(x), Some(y)) => x.date_naive() == y.date_naive(),
        _ => false,
    }
}

fn weekday(n: u32) -> String {
    let names = [
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
        "Sunday",
    ];
    crate::tr(names[n as usize % 7])
}

/// `1:05` ou `1:02:03`.
pub fn clock(ms: i64) -> String {
    let s = (ms.max(0) / 1000) as u64;
    let (h, m, s) = (s / 3600, (s / 60) % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// `3 min 12 s`.
pub fn duration(secs: u32) -> String {
    if secs == 0 {
        return String::new();
    }
    let (m, s) = (secs / 60, secs % 60);
    if m == 0 {
        format!("{s} s")
    } else {
        format!("{m} min {s:02} s")
    }
}

pub fn bytes(n: u64) -> String {
    const UNITS: [&str; 5] = ["o", "Ko", "Mo", "Go", "To"];
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{n} o")
    } else {
        format!("{v:.1} {}", UNITS[i])
    }
}

/// Première lettre en majuscule, pour les avatars.
pub fn initial(s: &str) -> String {
    s.chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "#".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        assert_eq!(clock(65_000), "1:05");
        assert_eq!(clock(3_723_000), "1:02:03");
        assert_eq!(duration(192), "3 min 12 s");
        assert_eq!(bytes(1536), "1.5 Ko");
        assert_eq!(initial("+33 6"), "3");
        assert_eq!(initial("élise"), "É");
    }
}
