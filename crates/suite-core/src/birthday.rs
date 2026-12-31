//! Logic and picker-tick audio synthesis for **Is It My Birthday?**.

use std::f32::consts::PI;

pub const TICK_SAMPLE_RATE: u32 = 22_050;

pub fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

/// Days shown in the iOS 3.x `UIDatePicker` month wheel (February always offers 29).
pub fn days_in_month(month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => 29,
        _ => 31,
    }
}

fn days_in_month_for_year(month: u8, year: i32) -> u8 {
    match month {
        2 if is_leap_year(year) => 29,
        2 => 28,
        m => days_in_month(m),
    }
}

fn ordinal_day(month: u8, day: u8, year: i32) -> u16 {
    let m_clamped = month.clamp(1, 12);
    let mut sum: u16 = 0;
    for m in 1..m_clamped {
        sum += u16::from(days_in_month_for_year(m, year));
    }
    let max_d = days_in_month_for_year(m_clamped, year);
    sum + u16::from(day.clamp(1, max_d))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BirthdayCheck {
    pub is_birthday: bool,
    pub days_until: u16,
    pub headline: String,
    pub detail: String,
}

/// Compare selected birth month/day against today's local date.
///
/// For Feb 29 birthdays in non-leap years, counts Feb 28 as the celebrated calendar boundary
/// when computing `days_until` (while strictly matching Feb 29 on leap years).
pub fn check_birthday(
    birth_month: u8,
    birth_day: u8,
    today_month: u8,
    today_day: u8,
    today_year: i32,
    name: Option<&str>,
) -> BirthdayCheck {
    let b_month = birth_month.clamp(1, 12);
    let b_day = birth_day.clamp(1, days_in_month(b_month));
    let t_month = today_month.clamp(1, 12);
    let t_day = today_day.clamp(1, days_in_month_for_year(t_month, today_year));

    let clean_name = name.map(str::trim).filter(|s| !s.is_empty());
    let is_birthday = b_month == t_month && b_day == t_day;

    let today_ord = ordinal_day(t_month, t_day, today_year);
    let effective_b_day_this_year = b_day.min(days_in_month_for_year(b_month, today_year));
    let target_ord_this_year = ordinal_day(b_month, effective_b_day_this_year, today_year);

    let days_until = if is_birthday {
        0
    } else if target_ord_this_year > today_ord {
        target_ord_this_year - today_ord
    } else {
        let days_this_year: u16 = if is_leap_year(today_year) { 366 } else { 365 };
        let next_year = today_year + 1;
        let next_day = b_day.min(days_in_month_for_year(b_month, next_year));
        (days_this_year - today_ord) + ordinal_day(b_month, next_day, next_year)
    };

    let headline = match (is_birthday, clean_name) {
        (true, Some(n)) => format!("{n}, today is your birthday!"),
        (true, None) => "Today is your birthday!".to_string(),
        (false, Some(n)) => format!("{n}, today is not your birthday."),
        (false, None) => "Today is not your birthday.".to_string(),
    };

    let detail = if is_birthday {
        "Happy Birthday.".to_string()
    } else if days_until == 1 {
        "1 day remaining.".to_string()
    } else {
        format!("{days_until} days remaining.")
    };

    BirthdayCheck { is_birthday, days_until, headline, detail }
}

/// Synthesize a crisp ~6 ms classic iOS 3.x `UIDatePicker` wheel detent tick click.
pub fn synthesize_picker_tick_pcm() -> Vec<f32> {
    let sr = TICK_SAMPLE_RATE as f32;
    let len = (0.008 * sr) as usize;
    let mut out = vec![0.0_f32; len];
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f32 / sr;
        let env = (-t * 680.0).exp();
        let body = (2.0 * PI * 1450.0 * t).sin() * 0.65;
        let snap = (2.0 * PI * 3200.0 * t).sin() * (-t * 1400.0).exp() * 0.35;
        *s = (body + snap) * env * 0.55;
    }
    out
}
