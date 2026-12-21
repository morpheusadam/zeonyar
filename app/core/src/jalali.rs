//! Gregorian to Jalali (Solar Hijri) conversion and Persian digits.

/// Gregorian date to Jalali `(year, month, day)`.
#[must_use]
pub fn to_jalali(gy: i32, gm: u32, gd: u32) -> (i32, u32, u32) {
    const G: [i32; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let gy2 = if gm > 2 { gy + 1 } else { gy };
    let mut days = 355_666 + 365 * gy + (gy2 + 3) / 4 - (gy2 + 99) / 100
        + (gy2 + 399) / 400
        + i32::try_from(gd).unwrap_or(1)
        + G[(gm - 1) as usize];
    let mut jy = -1595 + 33 * (days / 12053);
    days %= 12053;
    jy += 4 * (days / 1461);
    days %= 1461;
    if days > 365 {
        jy += (days - 1) / 365;
        days = (days - 1) % 365;
    }
    let (jm, jd) = if days < 186 {
        (1 + days / 31, 1 + days % 31)
    } else {
        (7 + (days - 186) / 30, 1 + (days - 186) % 30)
    };
    (
        jy,
        u32::try_from(jm).unwrap_or(1),
        u32::try_from(jd).unwrap_or(1),
    )
}

/// Replace ASCII digits with Persian digits.
#[must_use]
pub fn persian_digits(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_digit() {
                char::from_u32('۰' as u32 + (c as u32 - '0' as u32)).unwrap_or(c)
            } else {
                c
            }
        })
        .collect()
}

pub const MONTHS_FA: [&str; 12] = [
    "فروردین",
    "اردیبهشت",
    "خرداد",
    "تیر",
    "مرداد",
    "شهریور",
    "مهر",
    "آبان",
    "آذر",
    "دی",
    "بهمن",
    "اسفند",
];

/// "۲۴ آذر ۱۴۰۵" for a Gregorian date.
#[must_use]
pub fn format_fa(gy: i32, gm: u32, gd: u32) -> String {
    let (y, m, d) = to_jalali(gy, gm, gd);
    persian_digits(&format!("{d} {} {y}", MONTHS_FA[(m - 1) as usize]))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_dates() {
        assert_eq!(to_jalali(2024, 3, 20), (1403, 1, 1));
        assert_eq!(to_jalali(2026, 12, 15), (1405, 9, 24));
        assert_eq!(to_jalali(2000, 1, 1), (1378, 10, 11));
    }
    #[test]
    fn formats() {
        assert_eq!(persian_digits("12:30"), "۱۲:۳۰");
        assert_eq!(format_fa(2026, 12, 15), "۲۴ آذر ۱۴۰۵");
    }
}
