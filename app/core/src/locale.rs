//! Locale formatting: Jalali or Gregorian dates, Persian or Latin digits, money with the shop's
//! currency. Pure functions, host-tested.
use crate::jalali::{format_fa, persian_digits, to_jalali};

/// Parse the leading `YYYY-MM-DD` of a WordPress date (`2026-12-19 10:20:30` or with a `T`).
#[must_use]
pub fn parse_ymd(date: &str) -> Option<(i32, u32, u32)> {
    let d = date.get(..10)?;
    let mut it = d.split('-');
    let y: i32 = it.next()?.parse().ok()?;
    let m: u32 = it.next()?.parse().ok()?;
    let day: u32 = it.next()?.parse().ok()?;
    ((1..=12).contains(&m) && (1..=31).contains(&day) && y > 1000).then_some((y, m, day))
}

fn digits(s: &str, fa_digits: bool) -> String {
    if fa_digits {
        persian_digits(s)
    } else {
        s.to_owned()
    }
}

/// Date only. `jalali` -> "24 Azar 1405" style (Persian month names) when `fa`, else numeric
/// `1405/09/24`; Gregorian -> `2026-12-19`. Unparsable input is returned as given.
#[must_use]
pub fn fmt_date(date: &str, jalali: bool, fa_digits: bool) -> String {
    let Some((y, m, d)) = parse_ymd(date) else {
        return digits(date.get(..10).unwrap_or(date), fa_digits);
    };
    if jalali {
        let s = format_fa(y, m, d);
        if fa_digits {
            s
        } else {
            let (jy, jm, jd) = to_jalali(y, m, d);
            format!("{jy}/{jm:02}/{jd:02}")
        }
    } else {
        digits(&format!("{y:04}-{m:02}-{d:02}"), fa_digits)
    }
}

/// Date + `HH:MM` when the input has a time part.
#[must_use]
pub fn fmt_datetime(date: &str, jalali: bool, fa_digits: bool) -> String {
    let day = fmt_date(date, jalali, fa_digits);
    match date.get(11..16) {
        Some(t) if t.as_bytes().get(2) == Some(&b':') => {
            format!("{day} {}", digits(t, fa_digits))
        }
        _ => day,
    }
}

/// Group an amount with thousands separators; at most 2 decimals, trailing zeros dropped.
#[must_use]
pub fn group(amount: f64, sep: &str) -> String {
    let neg = amount < 0.0;
    let cents = (amount.abs() * 100.0).round();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let cents = cents as u64;
    let (whole, frac) = (cents / 100, cents % 100);
    let w = whole.to_string();
    let mut out = String::new();
    for (i, c) in w.chars().enumerate() {
        if i > 0 && (w.len() - i) % 3 == 0 {
            out.push_str(sep);
        }
        out.push(c);
    }
    if frac > 0 {
        let f = format!("{frac:02}");
        out.push('.');
        out.push_str(f.trim_end_matches('0'));
    }
    if neg && cents > 0 {
        out.insert(0, '-');
    }
    out
}

/// A bare number for display: thousands separator and decimal mark follow the digit style
/// (`1٬284٫۵` with Persian digits, `1,284.5` otherwise). The one number formatter of the app.
#[must_use]
pub fn fmt_amount(amount: f64, fa_digits: bool) -> String {
    let sep = if fa_digits { "\u{066C}" } else { "," };
    digits(&group(amount, sep), fa_digits).replace('.', if fa_digits { "\u{066B}" } else { "." })
}
/// Money with the shop currency: Iranian currencies as a trailing word (`1٬250٬000 تومان`),
/// others with the symbol before (`£12.50`) or the code after when the symbol is unknown.
#[must_use]
pub fn fmt_money(amount: f64, currency: &str, fa: bool, fa_digits: bool) -> String {
    let n = fmt_amount(amount, fa_digits);
    let cur = currency.trim().to_uppercase();
    match cur.as_str() {
        "IRT" => format!(
            "{n} {}",
            if fa {
                "\u{062A}\u{0648}\u{0645}\u{0627}\u{0646}"
            } else {
                "Toman"
            }
        ),
        "IRR" => format!(
            "{n} {}",
            if fa {
                "\u{0631}\u{06CC}\u{0627}\u{0644}"
            } else {
                "Rial"
            }
        ),
        "IRHT" => format!(
            "{n} {}",
            if fa {
                "\u{0647}\u{0632}\u{0627}\u{0631} \u{062A}\u{0648}\u{0645}\u{0627}\u{0646}"
            } else {
                "thousand Toman"
            }
        ),
        "GBP" => format!("\u{00A3}{n}"),
        "USD" => format!("${n}"),
        "EUR" => format!("\u{20AC}{n}"),
        "" => n,
        c => format!("{n} {c}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wp_dates() {
        assert_eq!(parse_ymd("2026-12-19 10:20:30"), Some((2026, 12, 19)));
        assert_eq!(parse_ymd("2026-12-19T10:20:30"), Some((2026, 12, 19)));
        assert_eq!(parse_ymd("nope"), None);
        assert_eq!(parse_ymd("2026-13-01"), None);
    }

    #[test]
    fn dates_in_all_modes() {
        assert_eq!(
            fmt_date("2026-12-15 08:00:00", true, true),
            "\u{06F2}\u{06F4} \u{0622}\u{0630}\u{0631} \u{06F1}\u{06F4}\u{06F0}\u{06F5}"
        );
        assert_eq!(fmt_date("2026-12-15", true, false), "1405/09/24");
        assert_eq!(fmt_date("2026-12-15", false, false), "2026-12-15");
        assert_eq!(
            fmt_date("2026-12-15", false, true),
            "\u{06F2}\u{06F0}\u{06F2}\u{06F6}-\u{06F1}\u{06F2}-\u{06F1}\u{06F5}"
        );
        assert_eq!(fmt_date("bad", false, false), "bad");
    }

    #[test]
    fn datetime_adds_time() {
        assert_eq!(
            fmt_datetime("2026-12-15 08:05:00", false, false),
            "2026-12-15 08:05"
        );
        assert_eq!(fmt_datetime("2026-12-15", false, false), "2026-12-15");
    }

    #[test]
    fn groups_numbers() {
        assert_eq!(group(1_250_000.0, ","), "1,250,000");
        assert_eq!(group(12.5, ","), "12.5");
        assert_eq!(group(999.0, ","), "999");
        assert_eq!(group(0.0, ","), "0");
        assert_eq!(group(-1234.5, ","), "-1,234.5");
    }

    #[test]
    fn amount_uses_persian_marks_only_with_persian_digits() {
        assert_eq!(fmt_amount(1284.5, false), "1,284.5");
        assert_eq!(
            fmt_amount(1284.5, true),
            "\u{06F1}\u{066C}\u{06F2}\u{06F8}\u{06F4}\u{066B}\u{06F5}"
        );
        assert_eq!(fmt_amount(0.0, true), "\u{06F0}");
    }

    #[test]
    fn money_per_currency() {
        assert_eq!(fmt_money(1_250_000.0, "IRT", true, true), "\u{06F1}\u{066C}\u{06F2}\u{06F5}\u{06F0}\u{066C}\u{06F0}\u{06F0}\u{06F0} \u{062A}\u{0648}\u{0645}\u{0627}\u{0646}");
        assert_eq!(fmt_money(5000.0, "IRR", false, false), "5,000 Rial");
        assert_eq!(fmt_money(12.5, "GBP", false, false), "\u{00A3}12.5");
        assert_eq!(fmt_money(3.0, "USD", false, false), "$3");
        assert_eq!(fmt_money(7.0, "CAD", false, false), "7 CAD");
        assert_eq!(fmt_money(7.0, "", false, false), "7");
    }
}
