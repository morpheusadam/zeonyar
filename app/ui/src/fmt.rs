//! Display formatting that follows the Settings (Jalali dates, Persian digits) and the shop
//! currency. Thin wrapper over `wpyar_core::locale`.
use wpyar_core::i18n::Lang;
use wpyar_core::locale;

fn flags(l: Lang) -> (bool, bool) {
    let s = crate::settings::current();
    let fa = l == Lang::Fa;
    (s.jalali && fa, s.persian_digits && fa)
}

/// Date only, in the user's calendar.
pub fn date(l: Lang, d: &str) -> String {
    let (j, p) = flags(l);
    locale::fmt_date(d, j, p)
}

/// Digits only (counts, ids).
pub fn num(l: Lang, s: &str) -> String {
    let (_, p) = flags(l);
    if p {
        wpyar_core::jalali::persian_digits(s)
    } else {
        s.to_owned()
    }
}

thread_local! {
    static SITE_CURRENCY: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

/// Remember the shop currency of the active site (from any answer that carries it), so totals
/// that arrive without a currency still get the right unit.
pub fn set_site_currency(code: &str) {
    if !code.trim().is_empty() {
        SITE_CURRENCY.with(|c| *c.borrow_mut() = code.trim().to_owned());
    }
}

/// The remembered shop currency (empty until one is seen).
pub fn site_currency() -> String {
    SITE_CURRENCY.with(|c| c.borrow().clone())
}

/// An amount with the shop currency; an empty currency falls back to the site currency.
pub fn money_f(l: Lang, v: f64, currency: &str) -> String {
    let (_, p) = flags(l);
    let cur = if currency.trim().is_empty() {
        site_currency()
    } else {
        set_site_currency(currency);
        currency.to_owned()
    };
    locale::fmt_money(v, &cur, l == Lang::Fa, p)
}

/// An amount in an explicit currency that is NOT remembered as the shop currency (project
/// invoices carry their own currency).
pub fn money_as(l: Lang, v: f64, currency: &str) -> String {
    let (_, p) = flags(l);
    locale::fmt_money(v, currency, l == Lang::Fa, p)
}

/// An amount given as text (`"128.50"`) with the shop currency; unparsable text is kept.
pub fn money(l: Lang, amount: &str, currency: &str) -> String {
    match amount.trim().parse::<f64>() {
        Ok(v) => money_f(l, v, currency),
        Err(_) => format!("{} {currency}", num(l, amount)).trim().to_owned(),
    }
}
